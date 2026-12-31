#!/usr/bin/env python3
"""What the lamp did with each typed line of home-today-typed.json: the acts it began, how they ended, and the light behind them.

    home_today.py FOLDER        a recorded list (cases.jsonl, plain or gzip)
    home_today.py --test

It gives no score. A stretch goes from one line to the next, wherever the recorder parted the cases."""
import gzip, json, os, sys

SHOWS = ("light", "dance")


def cases(folder):
    for name in ("cases.jsonl", "cases.jsonl.gz"):
        path = os.path.join(folder, name)
        if os.path.exists(path):
            with open(path, "rb") as f:
                packed = f.read(2) == b"\x1f\x8b"
            with (gzip.open if packed else open)(path, "rt") as f:
                return [json.loads(line) for line in f if line.strip()]
    sys.exit("no cases.jsonl in " + folder)


def stretches(rows):
    lines = [(r["said"][0]["from"], r) for r in rows if r.get("said")]
    if not lines:
        sys.exit("no line was said in this recording")
    events = sorted((e for r in rows for e in r.get("events", [])), key=lambda e: e["at"])
    for n, (at, r) in enumerate(lines):
        end = lines[n + 1][0] if n + 1 < len(lines) else float("inf")
        before = [e for e in events if e["at"] <= at]
        yield r, at, before, [e for e in events if at < e["at"] < end], end


def light(events):
    seen = [e["b"].get("person") for e in events if e["t"] == "light/show"]
    return seen[-1] if seen else None


def read(rows):
    out = []
    for r, at, before, events, end in stretches(rows):
        acts = []
        for e in events:
            action = (e["b"].get("action") or {}) if e["t"] == "act/request" else {}
            if action.get("kind") != "act":
                continue
            own = e["b"]["id"]
            ends = [p for p in events if p["t"] == "act/progress" and p["b"].get("status") in ("done", "stopped", "failed")
                    and (str(p["b"].get("id", "")).startswith(own) or p["b"].get("cause") == own)]
            acts.append({"what": action.get("what"), "from": e["b"].get("from"), "after_s": round((e["at"] - at) / 1000, 1),
                         "ended": ends[-1]["b"]["status"] if ends else "not in the record",
                         "lasted_s": round((ends[-1]["at"] - e["at"]) / 1000, 1) if ends else None})
        asked = lambda ev: [e["b"]["pages"].get("asked") for e in ev if e["t"] == "memory/pages" and e["b"].get("pages")]
        said = [e["b"].get("text") for e in events if e["t"] == "voice/line"]
        was, now, first, last = light(before), light(events), asked(before), asked(events)
        out.append({"id": r["id"], "kind": r.get("kind"), "acts": acts, "said": said, "light_before": was, "light_behind": now,
                    "light_back": "unknown" if was is None or now is None else was == now,
                    "wishes": [first[-1] if first else None, last[-1] if last else None]})
    return out


def show(rows):
    for r in read(rows):
        print(f"\n{r['id']}")
        for a in r["acts"]:
            print(f"  act {a['what']} from {a['from']}, begun after {a['after_s']} s, {a['ended']}, lasted {a['lasted_s']} s")
        if not r["acts"]:
            print("  no act")
        if r["kind"] in SHOWS:
            print(f"  the person's light: {r['light_before']} -> {r['light_behind']}, back: {r['light_back']}")
        if r["kind"] == "wish":
            print(f"  wishes on the list: {r['wishes'][0]} -> {r['wishes'][1]}")
        print("  said:", " | ".join(r["said"]) or "nothing")


def test():
    on, off = {"on": True, "colour": "warm", "level": 2}, {"on": False}
    ev = lambda t, at, **b: {"t": t, "at": at, "b": b}
    line = lambda i, kind, at, *e: {"id": i, "kind": kind, "said": [{"from": at}], "events": list(e)}
    rows = [line("a", "dance", 1000, ev("light/show", 500, person=on), ev("act/request", 2000, id="x", **{"from": "talk"}, action={"kind": "act", "what": "music_jazz"})),
            # The end came only after the recorder had begun the next case.
            line("b", "light", 90000, ev("act/progress", 17000, id="x", status="done"), ev("light/show", 18000, person=on),
                 ev("act/request", 91000, id="y", **{"from": "talk"}, action={"kind": "act", "what": "light_show"}), ev("light/show", 99000, person=off)),
            line("c", "wish", 200000, ev("memory/pages", 199000, pages={"asked": 0}), ev("memory/pages", 203000, pages={"asked": 1}))]
    a, b, c = read(rows)
    assert (a["acts"][0]["lasted_s"], a["acts"][0]["ended"], a["light_back"]) == (15.0, "done", True), a
    assert b["acts"][0]["ended"] == "not in the record" and b["light_back"] is False, b
    assert c["wishes"] == [0, 1] and c["acts"] == [] and c["light_back"] == "unknown", c
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else show(cases(sys.argv[1])) if len(sys.argv) == 2 else sys.exit(__doc__)
