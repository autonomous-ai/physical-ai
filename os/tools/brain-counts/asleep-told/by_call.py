#!/usr/bin/env python3
"""A list of calls to a sleeping lamp (`asleep24`): how each one ended, and whether `pai-gate` itself lost it.

    by_call.py CASES.jsonl BUS...

CASES is the list as it was played: each case with `id`, `kind` and `said`, `[{"from", "to", "voice"}]` in ms. BUS is its record, as
`asleep_told.py` reads it. Prints times, scores and codes, never a word that was heard. Asks no model and writes nothing.

A call ends in one of these; the gate is asked only for its own:
  woke             the lamp is awake behind it
  not heard        no sound like its name, or none of 0.6: the ear for the name
  GATE kept shut   a sound of 0.6 or more, and its ears did not open
  GATE shut early  they opened, and shut again before the line said into them was judged, or with none begun
  GATE slept on    the last settled word on the line was that it is for the lamp, and it did not wake
                   or it was read to its end, had no word, and the sound was sure (0.9): that is "Lamp?", and wakes it
  no word          they opened, the line was read to its end and had none, and the sound was not sure
  not its name     it was read and had words, "lamp" not among them; a sleeping lamp's ear tells that it had some, and not which
  lost at its end  nobody can say whether it had words: no reading of it came to its end
  its name read    "lamp" was among the words, and it was judged to be nobody's call
  awake before     the lamp was awake already as the call began: no call to a sleeping lamp"""
import argparse, collections, json
import asleep_told
from asleep_told import LAMP, OPENS, SURE, rows, state

asleep_told.TOPICS = (*asleep_told.TOPICS, "hearing/turn")

BEHIND_MS = 12_000  # the last word of a call to its end here, unless the next one begins
GATE = "GATE"


def played(path):
    with open(path) as lines:
        for line in lines:
            case = json.loads(line)
            said = [one for one in case.get("said") or [] if one.get("from")]
            if said:
                yield {"id": str(case.get("id", "?")), "kind": str(case.get("kind", "")), "voice": said[0].get("voice") or case.get("voice") or "?",
                       "from": said[0]["from"], "to": said[-1].get("to") or said[-1]["from"]}


def of_calls(cases, told):
    cases, told = sorted(cases, key=lambda one: one["from"]), sorted(told, key=lambda one: one[0])
    out = []
    for n, case in enumerate(cases):
        until = min(case["to"] + BEHIND_MS, cases[n + 1]["from"] if n + 1 < len(cases) else float("inf"))
        before = [state(body) for at, topic, body in told if topic == "gate/senses" and at < case["from"]][-1:]
        here = [one for one in told if case["from"] <= one[0] < until]
        sounds = [(at, body.get("score") or 0) for at, topic, body in here if topic == "name/heard"]
        best = max((score for _, score in sounds), default=None)
        gate = [(at, state(body)) for at, topic, body in here if topic == "gate/senses"]
        opened = next((at for at, now in gate if now == "opened"), None)
        woke = next((at for at, now in gate if now == "awake"), None)
        shut = next((at for at, now in gate if opened and at > opened and now == "asleep"), None)
        lines, judged, ended = {}, {}, {}
        for at, topic, body in here:
            if topic == "hearing/line":
                # A line's last message with words counts, and that there were some.
                was = lines.setdefault(body.get("line"), {"at": at, "words": None})
                was["words"] = body.get("words") or was["words"]
            elif topic == "hearing/turn" and body.get("state") == "ended":
                # Only as it ends: a yes before that is of a first word, and may still change.
                ended[body.get("line")] = body["words"] if "words" in body else ended.get(body.get("line"))
            elif topic == "call/verdict" and body.get("line"):
                now = judged.setdefault(body["line"], {"called": False, "settled": None})
                # The first word on a line, as it begins, is before anybody has read it: only a settled one counts, and the last of those.
                if body.get("settled"):
                    now["called"] = bool(body.get("called", {}).get("open"))
                    now["settled"] = now["settled"] or at
        words = " ".join(line["words"] or "" for line in lines.values())
        settled = min((one["settled"] for one in judged.values() if one["settled"]), default=None)
        if before == ["awake"]:
            end = "awake before"
        elif woke:
            end = "woke"
        elif best is None or best < OPENS:
            end = "not heard"
        elif opened is None:
            end = GATE + " kept shut"
        elif any(one["called"] for one in judged.values()):
            end = GATE + " slept on"
        elif shut and (settled is None or shut < settled):
            end = GATE + " shut early"
        elif words.strip():
            end = "its name read" if LAMP.search(words) else "not its name"
        elif True in ended.values():
            end = "not its name"
        elif None in ended.values() or not ended:
            end = "lost at its end"
        else:
            end = GATE + " slept on" if best >= SURE else "no word"
        first = next((at for at, score in sounds if score >= OPENS), None)
        out.append({**case, "end": end, "best": best, "opened_ms": opened and first and opened - first,
                    "open_ms": opened and (woke or shut) and (woke or shut) - opened, "lines": len(lines), "words": bool(words.strip()) or True in ended.values(),
                    "named": bool(LAMP.search(words)), "judged_ms": opened and settled and settled - opened, "woke_ms": woke and woke - case["to"]})
    return out


def show(calls):
    told = lambda value, form="{}": "-" if value is None else form.format(value)
    asleep = [one for one in calls if one["end"] != "awake before"]
    woke = sum(one["end"] == "woke" for one in asleep)
    print(f"{woke} of {len(asleep)} calls woke it" + (f"; {len(calls) - len(asleep)} came to a lamp that was awake" if len(asleep) < len(calls) else ""))
    gates = sum(one["end"].startswith(GATE) for one in asleep)
    print(f"lost by the gate itself: {gates}; before it or behind it: {len(asleep) - woke - gates}\n")
    for what, key in (("how it ended", "end"), ("by voice, lost", "voice"), ("by kind, lost", "kind")):
        some = asleep if key == "end" else [one for one in asleep if one["end"] != "woke"]
        print(f"{what}: " + " · ".join(f"{name} {count}" for name, count in collections.Counter(one[key] for one in some).most_common()))
    print("\n| call | voice | kind | sound | opened after, ms | open for, ms | lines | words | \"lamp\" | judged after, ms | awake behind the last word, ms | end |")
    print("|---|---|---|---:|---:|---:|---:|---|---|---:|---:|---|")
    for one in calls:
        print(f"| {one['id']} | {one['voice']} | {one['kind']} | {told(one['best'], '{:.2f}')} | {told(one['opened_ms'])} | {told(one['open_ms'])} | {one['lines']} | "
              f"{'yes' if one['words'] else 'no'} | {'yes' if one['named'] else 'no'} | {told(one['judged_ms'])} | {told(one['woke_ms'])} | {one['end']} |")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("cases")
    parser.add_argument("bus", nargs="+")
    args = parser.parse_args()
    cases, told = list(played(args.cases)), [(at, topic, body) for path in args.bus for at, _, topic, body in rows(path)]
    if not cases:
        raise SystemExit("no case says when it was spoken: nothing to count")
    inside = sum(cases[0]["from"] <= at <= cases[-1]["to"] + BEHIND_MS for at, topic, _ in told if topic == "gate/senses")
    if not inside:
        raise SystemExit("not one gate/senses while the calls were spoken: is it the record of this list?")
    show(of_calls(cases, told))


if __name__ == "__main__":
    main()
