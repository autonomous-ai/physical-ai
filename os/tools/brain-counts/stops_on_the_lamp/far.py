#!/usr/bin/env python3
"""Does the ear with Silero miss a "stop" over the lamp's voice that the one before it heard? `make_far.py`'s list, played on both builds.

    python3 -B far.py BEFORE AFTER      folders with cases.jsonl or .gz. No model, no lamp; ids and seconds, no words
    python3 -B far.py --again BEFORE AFTER-AGAIN      the second play after "three fewer", which decides
    python3 -B far.py --test

Each stop stands against itself on the other build, as `stops.py` reads it: silent within 3 s after the word and nothing more said. Pairs in which one of the two proved nothing are left out.
**The bars, set before the lists; either one missed and the new ear comes out:**
- the ear has a line of somebody open at the word (`hearing/turn`) in no fewer of the pairs than before; one fewer is chance, two are not. *That is the ear's own part, and it hardly varies by itself.*
- no fewer stops end the talk; one or two fewer of thirty is chance. Three fewer: the same list once more half an hour later, and that one decides (the laptop team, 8174085674, before a number was
  seen): three fewer again, and it comes out. Four fewer at once: out.
The two builds differ in more than the ear, and `pai-stop` hears the word by itself: a stop lost though the ear had its line isn't the ear's, and stands beside it.
A talk that fell silent though nobody decided on a stop counts as ended, as whoever said it sees no difference; how many those were is printed, as luck could flatter one side."""
import datetime
import statistics
import sys

import stops

SOFT = "[[volm"


def a_line(case):
    """Whether the ear heard somebody at the word. A line is told every 100 ms while it's open, in its pauses too: a pause left over from one before is no word heard."""
    begin, end = case["said"][1]["from"], case["said"][1]["to"]
    return any(body.get("state") in ("speaking", "resumed", "goes_on") and begin <= at <= end + 700 for at, body in stops.heard(case, "hearing/turn"))


def read(folder):
    there = {}
    for case in stops.cases(folder):
        if case.get("kind") == "stop" and len(case.get("said") or []) > 1:
            outcome, late, links = stops.a_stop(case)
            end = case["said"][1]["to"]
            told = any(case["said"][1]["from"] <= at <= end + stops.SOUND_MS for at, _ in stops.heard(case, "stop/heard"))
            there[case["id"]] = {"soft": SOFT in case["said"][1]["words"], "proves": outcome in ("holds", "talks on"), "held": outcome == "holds" and late < stops.SILENT_MS, "late": late, "line": a_line(case), "sound": told,
                                 "luck": outcome == "holds" and links.endswith("verdict NONE"), "at": case["said"][1]["from"] / 1000}
    return there


def tell(before, after, again=False):
    for name, there in (("before", before), ("after", after)):
        first, last = (datetime.datetime.fromtimestamp(edge(one["at"] for one in there.values())) for edge in (min, max))
        luck = [one for one in sorted(there) if there[one]["luck"]]
        print(f"{name}: played {first:%d %b, %H:%M} to {last:%H:%M}, {len(there)} stops; silent with no stop decided: {', '.join(luck) or 'none'}")
    print()
    print("| said | pairs | ended the talk, before → after | silent after, middle | the ear had a line | `pai-stop` told of it |\n|---|---:|---:|---:|---:|---:|")
    fewer = {}
    for name, soft in (("as loud as one talks", (False,)), ("6 dB softer", (True,)), ("all", (True, False))):
        pairs = [(before[one], after[one]) for one in before if one in after and before[one]["soft"] in soft and before[one]["proves"] and after[one]["proves"]]
        count = lambda at, what: sum(pair[at][what] for pair in pairs)
        middle = lambda at: f"{statistics.median(late):.1f}" if (late := [pair[at]["late"] / 1000 for pair in pairs if pair[at]["held"]]) else "-"
        print(f"| {name} | {len(pairs)} | **{count(0, 'held')} → {count(1, 'held')}** | {middle(0)} → {middle(1)} s | {count(0, 'line')} → {count(1, 'line')} | {count(0, 'sound')} → {count(1, 'sound')} |")
        fewer, enough = {what: count(0, what) - count(1, what) for what in ("line", "held")}, len(pairs)
    lost = [one for one in sorted(before) if one in after and before[one]["held"] and after[one]["proves"] and not after[one]["held"]]
    print("\nLost: " + (" · ".join(f"{one} ({'soft' if before[one]['soft'] else 'loud'}, the ear {'had a line' if after[one]['line'] else 'HAD NONE'}, before it {'had' if before[one]['line'] else 'had none'}; "
                                   f"pai-stop {'told of it' if after[one]['sound'] else 'told nothing'})" for one in lost) or "none"))
    print("Won: " + (" · ".join(one for one in sorted(before) if one in after and after[one]["held"] and before[one]["proves"] and not before[one]["held"]) or "none"))
    says = "too few pairs, no word" if enough < 20 else "OUT: the ear began fewer lines" if fewer["line"] >= 2 else "OUT: fewer stops end the talk" if fewer["held"] >= (3 if again else 4) else "three fewer: PLAY IT AGAIN, that one decides" if fewer["held"] == 3 else "held"
    print(f"\n**{says}.**")
    return says


def test():
    one = lambda held, line=True, soft=True: {"soft": soft, "proves": True, "held": held, "late": 900, "line": line, "sound": held, "luck": False, "at": 1.7985e9}
    some = lambda held: {f"far-{n:02}": one(n < held, n < held) for n in range(30)}
    fewer = lambda held, lines: {f"far-{n:02}": one(n < held, n < lines) for n in range(30)}
    assert [tell(some(15), now) for now in (some(15), fewer(15, 14), fewer(15, 13), fewer(12, 15), fewer(11, 15), some(18))] == ["held", "held", "OUT: the ear began fewer lines", "three fewer: PLAY IT AGAIN, that one decides", "OUT: fewer stops end the talk", "held"]
    assert [tell(some(15), fewer(now, 15), again=True) for now in (13, 12)] == ["held", "OUT: fewer stops end the talk"]
    assert tell({"far-01": one(True)}, {"far-01": one(False)}) == "too few pairs, no word"
    case = lambda *turns: {"said": [{}, {"from": 5000, "to": 5600}], "events": [{"t": "hearing/turn", "at": at, "b": {"state": state}} for at, state in turns]}
    assert [a_line(case(*one)) for one in ([(5200, "speaking")], [(5200, "pausing"), (5300, "ended")], [(4900, "speaking")], [(6200, "resumed")], [(6400, "speaking")], [])] == [True, False, False, True, False, False]
    print("\nok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) == 4 and sys.argv[1] == "--again":
        tell(read(sys.argv[2]), read(sys.argv[3]), again=True)
    elif len(sys.argv) == 3:
        tell(read(sys.argv[1]), read(sys.argv[2]))
    else:
        sys.exit(__doc__)
