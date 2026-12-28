#!/usr/bin/env python3
"""What the gate stopped, held and let go in a list played to a lamp: how soon it was still, and what began after it. No word is printed.

    gate_lists.py BUS…      BUS: a list's `bus.jsonl[.gz]`, each row {"t", "at", "by", "b"}

- stops: each stop the gate asked for: what had begun and not ended, how long until it had, and what began in the ten seconds after.
- holds: each time it held something still for a sound like "stop": how long, whether the lamp was speaking or moving, and what began
  meanwhile in what was held.
- talked over: each thing the lamp said that a person ended: from their first sound to its last, and whether it said more while they still spoke.
"""
import collections, gzip, json, sys
from concurrent.futures import ProcessPoolExecutor

LOUD, AFTER = 0.002, 10_000_000
WANT = ("act/request", "act/progress", "gate/hold", "speaker/played", "hearing/turn", "stop/heard")
OPEN = ("started", "playing")


def read(bus):
    out = collections.defaultdict(list)
    with (gzip.open if bus.endswith(".gz") else open)(bus, "rt", errors="replace") as rows:
        for row in rows:
            try:
                one = json.loads(row)
                if one["t"] in WANT:
                    out[one["t"]].append((one["at"], one["by"], one["b"]))
            except (ValueError, KeyError, TypeError):
                continue
    return out


def spans(progress):
    """Each thing that began: (kind, what, began, ended or none, why)."""
    begun, out = {}, []
    for _, _, one in progress:
        if one["status"] in OPEN:
            begun.setdefault(one["id"], (one["kind"], one["what"], one["at_us"]))
        elif one["id"] in begun and one["status"] in ("done", "stopped", "failed"):
            out.append((*begun.pop(one["id"]), one["at_us"], one.get("why")))
    return out + [(*one, None, None) for one in begun.values()]


def count(bus):
    got, name = read(bus), bus.split("/")[-2] if "/" in bus else bus
    did = spans(got["act/progress"])
    loud = [(b["start_us"], b["end_us"]) for _, _, b in got["speaker/played"] if (b.get("level") or 0) > LOUD]
    stops = []
    for _, by, ask in got["act/request"]:
        action = ask.get("action")
        if by != "gate" or not isinstance(action, dict) or action.get("kind") != "stop":
            continue
        at = ask["at_us"]
        stops.append((action["what"], round((at - ask["said_us"]) / 1000),
                      [(k, w, None if e is None else round((e - at) / 1000)) for k, w, b, e, _ in did if b <= at and (e is None or e > at)],
                      [(k, w, round((b - at) / 1000)) for k, w, b, _, _ in did if at < b <= at + AFTER]))
    # `gate/hold` has no time of its own: the clock of the acts is found by the rows that carry both.
    shift = sorted(b["at_us"] - at * 1000 for at, _, b in got["act/progress"])
    shift = shift[len(shift) // 2] if shift else 0
    holds, since = [], None
    for at, _, hold in got["gate/hold"]:
        now = at * 1000 + shift
        if hold["scopes"] and since is None:
            since = (now, hold.get("why"), hold["scopes"])
        elif since and (not hold["scopes"] or hold.get("why") != since[1]):
            begun, why, scopes = since
            held = {"move": ("move",), "all": ("move", "speech", "light", "skill"), "words": ("speech",)}
            what = {kind for scope in scopes for kind in held.get(scope, ())}
            holds.append((why, round((now - begun) / 1000), any(k == "speech" and b <= begun and (e is None or e > begun) for k, _, b, e, _ in did),
                          any(k == "move" and b <= begun and (e is None or e > begun) for k, _, b, e, _ in did),
                          [(k, w) for k, w, b, _, _ in did if k in what and begun + 50_000 < b < now - 50_000], hold.get("why")))
            since = (now, hold.get("why"), hold["scopes"]) if hold["scopes"] else None
    turns = collections.OrderedDict()
    for at, _, turn in got["hearing/turn"]:
        one = turns.setdefault(turn["line"], [turn["since_us"], None])
        one[0] = min(one[0], turn["since_us"])
        if turn["state"] == "ended" and one[1] is None:  # a line pauses many times before it ends
            one[1] = at * 1000 + shift
    over = []
    for kind, _, began, ended, why in did:
        if kind != "speech" or why != "user_interrupted":
            continue
        theirs = [t for t in turns.values() if t[0] < ended and (t[1] is None or t[1] > ended - 1_500_000)]
        sound = [e for s, e in loud if began <= s <= ended]  # after its end it is the next thing's sound
        if not theirs or not sound:
            over.append(None)
            continue
        first, still = max(theirs[-1][0], began), theirs[-1][1]
        over.append((max(0, round((max(sound) - first) / 1000)), any(k == "speech" and ended < b < (still or ended) for k, _, b, _, _ in did)))
    speech = sum(k == "speech" for k, *_ in did)
    return name, stops, holds, over, speech, len(got["stop/heard"])


def main():
    stops_all, holds_all, over_all, speech_all, heard_all = 0, [], [], 0, 0
    with ProcessPoolExecutor(2) as some:
        for name, stops, holds, over, speech, heard in some.map(count, sys.argv[1:]):
            speech_all, heard_all, stops_all = speech_all + speech, heard_all + heard, stops_all + len(stops)
            holds_all += holds
            over_all += over
            print(f"{name}: {speech} things said, {heard} sounds like a stop, {len(stops)} stops, {len(holds)} holds, {len(over)} talked over")
            for what, took, under, after in stops:
                print(f"  stop ({what}), {took} ms after its sound; under way: {under or 'nothing'}; began within ten seconds: {after or 'nothing'}")
    for why in sorted({h[0] for h in holds_all}):
        some = [h for h in holds_all if h[0] == why]
        ms = sorted(h[1] for h in some)
        print(f"holds ({why}): {len(some)}; ms: middle {ms[len(ms) // 2]}, longest {ms[-1]}; while it spoke {sum(h[2] for h in some)}, while it moved {sum(h[3] for h in some)}; "
              f"became a stop {sum(h[5] == 'stop' for h in some)}; something held began meanwhile in {sum(bool(h[4]) for h in some)}")
    known = sorted(o[0] for o in over_all if o)
    if known:
        print(f"talked over: {len(over_all)}, {len(known)} with both sounds; from their first sound to its last, ms: middle {known[len(known) // 2]}, "
              f"longest {known[-1]}; it said more while they still spoke: {sum(o[1] for o in over_all if o)}")
    print(f"in all: {speech_all} things said, {heard_all} sounds like a stop, {stops_all} stops")
    raise SystemExit(0 if speech_all else 2)


if __name__ == "__main__":
    main()
