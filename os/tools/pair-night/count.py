#!/usr/bin/env python3
"""What the night gave, out of the journal alone: numbers, no word anybody said and no time of day.

    python3 count.py night.txt        night.txt: journalctl -u pai-name -o short-unix --since ... --until ...
    python3 count.py --test           tries itself on a made night with holes in it

A minute counts only if its own line is there. That line also says how many names and answers the minute had, so a line
that was dropped is found. What isn't known is said as not known, never as quiet."""
import re
import sys
from collections import Counter

# In a form that acts both ears say so with the same words, each by its own name.
TODAYS = lambda line: line.startswith("heard its name:") and "by=pair" not in line
LINE = re.compile(r"(\d+\.\d+)\s+(?:\S+ pai-name(?:\[\d+\])?: )?(?:pai-name: )?(.*)")
MARKS = (0.5, 0.6, 0.7, 0.9)


def number(key, text):
    found = re.search(rf"\b{key}=(-?[\d.]+)", text)
    return float(found[1]) if found else None


def cover(who, minutes, lines, key, begins, whole):
    """How much of the night was heard for sure, and how many of its own lines are missing."""
    heard = missing = 0
    gaps = []
    before = None
    for at, text in minutes:
        fresh = before is None or any(before < begin <= at for begin in begins)
        gap = not fresh and at - before > 75
        if gap:
            gaps.append(at - before - 60)
        heard += 60 if fresh or gap else min(60, at - before)
        since = at - 61.5 if fresh or gap else before
        said = number(key, text)
        there = sum(since < when <= at for when, _ in lines)
        if said is not None and there < said:
            missing += int(said) - there
        before = at
    print(f"{who}: heard for sure {heard / 60:.0f} of {whole / 60:.0f} minutes")
    for n, long in enumerate(gaps, 1):
        print(f"   gap {n}: {long / 60:.0f} minutes, NOT KNOWN")
    print(f"   lines missing by its own count: {missing}")
    return not gaps and not missing and whole - heard < 120


def hearings(lines):
    """The new ear's yeses: one call heard on both sounds, or asked about again, is one."""
    found = []
    for at, text in lines:
        if "verdict=yes" not in text:
            continue
        lamp = re.search(r"\blamp=(\w+)", text)
        yes = (at, number("score", text) or 0, lamp[1] if lamp else "?", "own=true" in text)
        if found and at - found[-1][0] <= 2.5:
            found[-1] = max(found[-1], yes, key=lambda one: one[1])
        else:
            found.append(yes)
    return found


def count(text):
    lines = [(float(m[1]), m[2]) for m in map(LINE.match, text.splitlines()) if m]
    if not lines:
        sys.exit("No line of pai-name in it. It wants: journalctl -u pai-name -o short-unix")
    of = lambda start: [line for line in lines if line[1].startswith(start)]
    whole = lines[-1][0] - lines[0][0]
    begins = [at for at, _ in of("started ") + of("the pair listens beside")]
    print(f"{whole / 3600:.1f} hours in the journal; pai-name started {len(of('started '))} times")
    today, minutes, pair = [line for line in lines if TODAYS(line[1])], of("pair, last minute:"), of("pair heard:")
    sure = cover("today's ear", of("last minute:"), today, "heard", begins, whole)
    if minutes:
        sure &= cover("the new ear", minutes, pair, "answers", begins, whole)
    else:
        print("the new ear: NOT ONE of its minute lines. It didn't run, or couldn't listen")
        sure = False
    print(f"the new ear rested in {sum('rests=true' in text for _, text in minutes)} of {len(minutes)} minutes")
    for why, times in Counter(text.split(": ")[-1] for _, text in of("the pair rests")).items():
        print(f"   {times} times: {why}")
    silent = sum(number("steps", text) == 0 for _, text in of("last minute:"))
    print(f"minutes in which no sound reached today's ear: {silent}")

    found = hearings(pair)
    calls = [one for one in found if not one[3]]
    old = [(at, number("score", text) or 0) for at, text in today]
    for who, scores in (("the new ear", [one[1] for one in calls]), ("today's ear", [score for _, score in old])):
        print(f"{who} took for its name: " + ", ".join(f"{sum(s >= mark for s in scores)} from {mark}" for mark in MARKS))
    doing = Counter(one[2] for one in found)
    print("the new ear's, while the lamp was: " + (", ".join(f"{what} {n}" for what, n in doing.items()) or "none"))
    print(f"the lamp's own 'Lamp', only noted: {len(found) - len(calls)}")
    surely = [at for at, score in old if score >= 0.9]
    near = lambda at, others: any(abs(at - other) <= 3 for other in others)
    both = sum(near(one[0], surely) for one in calls)
    print(f"both within 3 s: {both}; only the new one: {len(calls) - both}; only today's, sure: "
          f"{sum(not near(at, [one[0] for one in calls]) for at in surely)}")
    for n, one in enumerate(calls, 1):
        print(f"   call {n} of the new ear: score {one[1]:.2f}, lamp {one[2]}, today's ear sure of it: {'yes' if near(one[0], surely) else 'no'}")
    print("two yeses within one minute:", sum(b[0] - a[0] <= 60 for a, b in zip(calls, calls[1:])))
    print("ALL OF IT IS THERE: what isn't in these numbers didn't happen." if sure else
          "NOT ALL OF IT IS THERE: say these numbers only with the minutes and lines that are missing.")
    return sure


def test():
    """A made night of an hour: whole, with four minutes gone, and with one line dropped."""
    night = ["1000.5 lamp pai-name[7]: pai-name: started models=/x", "1003.0 lamp pai-name[7]: pai-name: the pair listens beside, silently: x"]
    for n in range(1, 61):
        end = 1000 + 60 * n
        yes = n % 20 == 0
        if yes:
            night.append(f"{end - 30}.0 lamp pai-name[7]: pai-name: pair heard: word=\"lamp\" verdict=yes score=0.950 lamp=quiet own=false to=-")
            night.append(f"{end - 29}.0 lamp pai-name[7]: pai-name: heard its name: score=0.970 began_ms_ago=600")
        night.append(f"{end}.6 lamp pai-name[7]: pai-name: last minute: steps=750 heard={int(yes)} stops=0")
        night.append(f"{end}.7 lamp pai-name[7]: pai-name: pair, last minute: blocks=3000 answers={int(yes)} rests=false")
    hole = [line for line in night if not 1500 < float(line.split()[0]) < 1730]
    dropped = [line for n, line in enumerate(night) if n != next(i for i, x in enumerate(night) if "pair heard" in x)]
    for name, lines, right in (("whole", night, True), ("four minutes gone", hole, False), ("one line dropped", dropped, False)):
        print(f"--- {name}")
        if count("\n".join(lines)) != right:
            sys.exit(f"TEST FAILED: {name}")
    print("--- TEST RIGHT")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) == 2 and not sys.argv[1].startswith("-"):
        with open(sys.argv[1], errors="replace") as journal:
            count(journal.read())
    else:
        sys.exit(__doc__)
