#!/usr/bin/env python3
"""From the lamp's name to its light, call by call: which message of the chain was the first that didn't come, or came late.

    python3 -B calls.py [--rows FILE] LIST_FOLDER...      (a list played to a lamp: bus.jsonl and cases.jsonl)
    python3 -B calls.py [--scene FILE.scene] REC.jsonl    (a recording of the virtual lamp)

The calls are those of `chain.py`, flow 4. A light is in time when the ring is drawn in what was asked for the call at most half a second
after the name was told (`name/heard` comes about as it ends; with none, 0.6 s after the voice began). `--rows` writes one line of JSON a
call: times in ms, scores, codes and ids. It never writes a word anybody said."""
import argparse
import collections
import json
import os
import sys

for at in (os.path.dirname(os.path.abspath(__file__)), os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "brain-v3-acceptance")):
    if os.path.exists(os.path.join(at, "chain.py")):
        sys.path.insert(0, at)
        break
import chain

S = 1_000_000


def trace(bus, case):
    a, z = case["from"], case["until"]
    until = min(z, case["to"] + 4 * S)
    names = bus.on("name/heard", a - S // 2, until)
    turn = next((m for m in bus.on("hearing/turn", a - S // 2, until) if m.body.get("state") in ("speaking", "resumed")), None)
    began = (turn.body.get("since_us") if turn else None) or a
    began = began if abs(began - a) < 5 * S else turn.at_us
    lines = {m.body.get("line") for m in bus.on("hearing/turn", a - S // 2, until)} - {None}
    # The first sign of this call's name. One from before anybody spoke is another sound's.
    told = next((m.at_us for m in names if m.at_us >= began - S // 10), None)
    zero = told or began + 6 * S // 10
    ms = lambda at: round((at - zero) / 1000)
    args = lambda m: (m.body.get("action") or {}).get("args") or {}
    asks = [m for m in bus.on("act/request", began - S, until, lambda b: (b.get("action") or {}).get("kind") == "light" and b.get("from") == "expression")
            if m.body.get("cause") in ("called", "thinks", "notice") and args(m).get("line") in lines | {None}]
    ids = list(dict.fromkeys(m.body.get("id") for m in asks))
    verdicts = bus.on("call/verdict", began, z, lambda b: b.get("line") in lines)
    worlds = bus.on("world/state", began - 3 * S, began)
    world = worlds[-1].body if worlds else {}
    before = bus.on("light/drawn", began - 5 * S, began)
    light = lambda b: [b.get("on"), b.get("colour"), b.get("level")]
    state = [m.body.get("state") for m in bus.on("voice/state", began - 3 * S, began)][-1:]
    holds = [m.body.get("scopes") for m in bus.on("gate/hold", began - 3 * S, until) if m.body.get("scopes")]
    # When its voice stood still for whoever speaks (`voice/now`, contract 0.405).
    still = next((m.at_us for m in bus.on("voice/now", began - S // 2, until) if m.body.get("silent")), None)
    drawn = []
    for m in bus.on("light/drawn", began - S // 2, until):
        if not drawn or drawn[-1][1] != light(m.body):
            drawn.append([ms(m.at_us), light(m.body)])
    row = {
        "id": case.get("id"), "began": ms(began), "said_to": ms(case["to"]), "talk_open": world.get("conversation_open"), "voice": (state or [None])[0],
        "own": light((world.get("signals") or {}).get("own_light") or {}), "light": light(before[-1].body) if before else None,
        "names": [[ms(m.at_us), round(m.body.get("score", 0), 2), bool(m.body.get("rising"))] for m in names],
        "verdicts": [[ms(m.at_us), bool((m.body.get("called") or {}).get("open")), (m.body.get("called") or {}).get("why"), bool(m.body.get("settled"))] for m in verdicts],
        "asks": [], "drawn": drawn[:12], "holds": holds[:3], "still": ms(still) if still else None, "finals": len([m for m in bus.finals if m.body.get("line") in lines]),
    }
    shown_at = None
    for ask in ids:
        its = [m for m in asks if m.body.get("id") == ask]
        want = light({**{"on": its[0].body["action"].get("what") != "off", "colour": its[0].body["action"].get("what")}, **args(its[0])})
        reached = [m.at_us for m in bus.starts[ask]]
        first = min([its[0].at_us] + [m.at_us for m in bus.turns[ask] if m.body.get("turn") == "given"])
        up = next((m.at_us for m in bus.on("light/drawn", first, first + 2 * S) if light(m.body)[1:] == want[1:]), None)
        at = up or (reached[0] if reached else None)
        row["asks"].append({"id": str(ask).split("-")[0], "cause": its[0].body.get("cause"), "at": ms(first), "want": want[1:], "named": bool(args(its[0]).get("named_us")),
                            "turns": [[ms(m.at_us), m.body.get("turn"), m.body.get("why")] for m in bus.turns[ask]][:4],
                            "started": ms(reached[0]) if reached else None, "drawn": ms(up) if up else None,
                            "ends": [[ms(m.at_us), m.body.get("status"), m.body.get("why"), m.body.get("by")] for m in bus.ends[ask]][:2]})
        if at and its[0].body.get("cause") != "thinks" and not str(ask).startswith("thinks"):
            shown_at = min(shown_at or at, at)
    row["light_ms"] = ms(shown_at) if shown_at else None
    row["why"] = why(row)
    return row


def why(row):
    """The first link that failed, from the sound to the ring."""
    lifts = [ask for ask in row["asks"] if ask["id"] != "thinks" and ask["cause"] != "thinks"]
    best = max([score for _, score, _ in row["names"]], default=0)
    if row["light_ms"] is not None and row["light_ms"] <= 500:
        return "in time"
    if not lifts:
        if not row["names"]:
            return "no light: the name wasn't heard by its sound"
        return f"no light: the name was heard, {'under 0.85' if best < 0.85 else '0.85 or more'}, and no light was asked for"
    if row["light_ms"] is None:
        turn = next((f"{t[1]} {t[2] or ''}".strip() for ask in lifts for t in ask["turns"] if t[1] != "given"), None)
        end = next((f"{e[1]} {e[2] or ''}".strip() for ask in lifts for e in ask["ends"] if e[1] != "done"), None)
        return "no light: asked for, " + (f"pai-act: {turn}" if turn else f"pai-light: {end}" if end else "and nothing says why")
    first = min(ask["at"] for ask in lifts)
    if first <= 450:
        return "late: from the ask to the ring"
    return f"late: asked late, the name was heard {'under' if best < 0.85 else 'at'} 0.85{'' if best < 0.85 else ' or more'}" if row["names"] else "late: asked late, the name wasn't heard by its sound"


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("paths", nargs="+")
    parser.add_argument("--scene")
    parser.add_argument("--rows")
    args = parser.parse_args()
    rows = []
    for path in args.paths:
        name = os.path.basename(path.rstrip("/"))
        if os.path.isdir(path) and os.path.exists(os.path.join(path, "cases.jsonl")):
            bus, said = chain.lamp_run(path)
            start = bus.told[0].at_us
        else:
            path = os.path.join(path, "rec.jsonl") if os.path.isdir(path) else path
            bus, first = chain.recording(path)
            start = first[0].at_us if first else bus.told[0].at_us
            said = chain.scene_said(args.scene, start) if args.scene else None
        for case in chain.cases_of(bus, said, start)[4]:
            # The words stay where they are: only the case's number goes on.
            rows.append({"list": name, **trace(bus, case)})
    if args.rows:
        with open(args.rows, "w", encoding="utf-8") as out:
            out.writelines(json.dumps(row) + "\n" for row in rows)
    for over, name in ((False, "silent"), (True, "speaking")):
        its = [row for row in rows if (row["voice"] == "speaking") == over]
        count = collections.Counter(row["why"] for row in its)
        print(f"the lamp was {name}: {len(its)} calls; {count['in time']} with the light within 0.5 s of the name")
        for reason, many in count.most_common():
            print(f"{many:4}  {reason}")
    times = sorted(row["light_ms"] for row in rows if row["light_ms"] is not None)
    if times:
        at = lambda share: times[min(len(times) - 1, int(len(times) * share))]
        print(f"light after the name was told, ms: middle {at(0.5)}, nine in ten {at(0.9)}, the slowest {times[-1]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
