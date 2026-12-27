#!/usr/bin/env python3
"""The lamp's name over its own voice, from lists played to a lamp: the calls it heard, the names nobody said, and what each of those did.

    python3 -B count.py LIST_FOLDER...      (bus.jsonl and cases.jsonl)

It goes by what the list had said and by `speaker/played` (without it, by `voice/state`). It prints scores, times and ids, never a word."""
import collections
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "brain-v3-acceptance"))
import chain

S = 1_000_000
BARS = (0.5, 0.8, 0.85, 0.9)
# What goes by a name's sound alone, from its score on: the ring's lift (pai-expression, `LIFTS_AT`), the head and the waking
# (`TURNS_AT`, `WAKES_AT`), the call (pai-mind, `LEAST_SCORE`). From 0.8 on it calls a line that is a greeting and nearly the name.


def sounding(bus):
    """The stretches in which its own voice sounds, a gap of up to 0.3 s in one."""
    rows = [(m.body["start_us"], m.body["end_us"]) for m in bus.of["speaker/played"] if (m.body.get("level") or 0) > 0.02 and m.body.get("end_us")]
    if not rows:
        states = [(m.at_us, m.body.get("state") == "speaking") for m in bus.of["voice/state"]]
        rows = [(at, after) for (at, on), (after, _) in zip(states, states[1:]) if on]
    found = []
    for a, z in sorted(rows):
        if found and a <= found[-1][1] + 3 * S // 10:
            found[-1][1] = max(found[-1][1], z)
        else:
            found.append([a, z])
    return found


def hearings(bus):
    """Each hearing of the name once, at its highest: when it was first told, and how sure it became."""
    found = {}
    for n, m in enumerate(bus.of["name/heard"]):
        key = m.body.get("hearing") or f"row {n}"
        at, score = found.get(key, (m.at_us, 0))
        found[key] = (at, max(score, m.body.get("score") or 0))
    return sorted(found.values())


def did(bus, at):
    """What followed a name nobody said, within 2 s."""
    until, out = at + 2 * S, []
    line = next((m.body.get("line") for m in bus.on("hearing/turn", at - 3 * S // 2, until) if m.body.get("state") == "speaking"), None)
    if line:
        out.append("a line was open")
    if any((m.body.get("called") or {}).get("why") == "name" for m in bus.on("call/verdict", at, at + 6 * S, lambda b: line and b.get("line") == line)):
        out.append("it was taken for a call")
    asks = [m for m in bus.on("act/request", at, until) if m.body.get("cause") in ("called", "notice")]
    kinds = {(m.body.get("action") or {}).get("kind") for m in asks}
    out += [f"asked for by it: {kind}" for kind in sorted(filter(None, kinds))]
    if bus.on("voice/now", at, until, lambda b: b.get("silent")):
        out.append("its voice stood still")
    return out or ["nothing"]


def main(folders):
    calls, false, talk = [], [], 0
    for folder in folders:
        bus, said = chain.lamp_run(folder)
        voice, heard, used = sounding(bus), hearings(bus), set()
        speaks = lambda a, z: any(a < end and start < z for start, end in voice)
        for case in chain.cases_of(bus, said, bus.told[0].at_us)[4]:
            a = case["from"]
            # A name comes about as it ends, 0.4 to 1.6 s after the call's sound begins.
            its = [(at, score) for at, score in heard if a - S // 5 <= at <= a + 5 * S // 2]
            used |= set(its)
            calls.append((speaks(a - S // 5, a + 7 * S // 10), max([score for _, score in its], default=0), f"{os.path.basename(folder.rstrip('/'))} {case['id']}"))
        near = [(s.a - S // 2, s.e + 3 * S // 2) for s in said]
        for a, z in voice:
            step = S // 50
            talk += sum(step for at in range(a, z, step) if not any(b <= at <= e for b, e in near))
        for at, score in heard:
            if (at, score) not in used and speaks(at - 9 * S // 10, at) and not any(b <= at <= e for b, e in near):
                false.append((score, did(bus, at), f"{os.path.basename(folder.rstrip('/'))} at {(at - bus.told[0].at_us) / S:.0f} s"))
    for over, name in ((True, "over its own voice"), (False, "while it was silent")):
        its = [score for spoke, score, _ in calls if spoke == over]
        print(f"calls {name}: {len(its)}; heard " + ", ".join(f"at {bar}: {sum(score >= bar for score in its)}" for bar in BARS))
    print("not heard over its voice: " + (", ".join(id_ for spoke, score, id_ in calls if spoke and score < 0.5) or "none"))
    minutes = talk / 60 / S
    print(f"its own voice with nobody speaking: {minutes:.1f} min; names nobody said " + ", ".join(f"at {bar}: {sum(score >= bar for score, _, _ in false)}" for bar in BARS))
    for what, many in collections.Counter(what for _, all_, _ in false for what in all_).most_common():
        print(f"{many:4}  {what}")
    for score, what, where in sorted(false, reverse=True):
        print(f"      {score:.2f}  {where}: {'; '.join(what)}")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    main(sys.argv[1:])
