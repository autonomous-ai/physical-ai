#!/usr/bin/env python3
"""Seven answers of an afternoon stood still in `pai-mind` for 2 to 10 s, and small questions had no answer in time five times as often as in the morning (29 Dec, Mood 2 and Reviewer 5 on #13122).
Is the service slow, does the lamp ask too much at once, or does it wait inside itself?

    asks.py JOURNAL... --stretch 08:02-14:53 --stretch 15:22-17:49 [--day 2026-12-29]     # `pai-mind`'s journal, and `pai-thought`'s beside it, `-o short-unix` or `short-iso-precise`
    asks.py --test

No model, no bus, seconds. `pai-mind` writes one line for each ask of a model, by its kind and its size and never a word of it (`model.rs`): when the answer began, or after how long it was given up without a word. Those are read here, by
- the stretch of the day
- how many other asks of `pai-mind`'s were under way as this one waited for its first word
*Which model a kind goes to stands in the code and not in the line:* who a line is for, whose words, and whether they have finished are the judge's; what stands before or beside the lamp's own words goes to the talk's.
**What I take from it, set before the run,** for each kind with 20 or more in the cells that are compared:
- **the service:** with no other ask beside it, its first word comes 1.3 times as late in the later stretch, in the middle, or more
- **our own load:** within one stretch, with two or more others beside it, 1.5 times as late as with none, or more
- **neither:** then the seconds go inside the program, and Mood 2's names of what it waited for say where
More than one can be so. *What it can't tell:* a line is written as the answer ends, so of a long answer (the talk's own words) the beginning is reckoned too late, and beside one a few are missed. The thinking's steps, if `pai-thought`'s journal is given as well,
stand in a row of their own and are never counted as beside: they run one behind the other all day, so that one of them is there nearly always. Whether *its* first word comes later in the later stretch says whether our Qwen was slower.
**Tried** on 10,551 real lines of the virtual lamp's logs before it met a day: each was read. Their times are a scripted model's and say nothing.
It prints kinds, counts and milliseconds."""
import argparse
import bisect
import collections
import datetime
import re
import sys
import tempfile
import zoneinfo

ZONE = zoneinfo.ZoneInfo("Asia/Ho_Chi_Minh")
BEGAN = re.compile(r"pai-mind: an ask: (?:(.+?), )?told \d+ bytes, .*?(?:, (\d+) in the answer)?; headers at (\d+) ms, (?:begun at (\d+) ms|not begun)")
GIVEN_UP = re.compile(r"pai-mind: an ask was given up at (\d+) ms, without a word yet: (?:(.+?), )?told \d+ bytes")
ENOUGH, SERVICE, LOAD, LATE = 20, 1.3, 1.5, 1_000
STEP = "a step"      # the thinking's, in `pai-thought`'s journal: it writes for a second and more behind its first word, so when it began isn't in its line


def at_ms(text):
    head = text.split(" ", 1)[0]
    try:
        return float(head) * 1000 if re.fullmatch(r"\d+\.\d+", head) else datetime.datetime.fromisoformat(head).timestamp() * 1000
    except ValueError:
        return None


def asks(lines):
    """[(asked at, ms to its first word or until it was given up, its kind, whether a word came, others beside it)], oldest first."""
    out = []
    for text in lines:
        found, up = BEGAN.search(text), GIVEN_UP.search(text)
        at = at_ms(text) if found or up else None
        if at is None:
            continue
        if up:
            out.append([at - int(up[1]), int(up[1]), up[2] or "without a name", False])
        elif found[4]:
            out.append([at - int(found[4]), int(found[4]), found[1] or "without a name", True])
    out.sort(key=lambda one: one[0])
    small = [one for one in out if one[2] != STEP]
    starts, longest = [one[0] for one in small], max((one[1] for one in small), default=0)
    others = lambda one: sum(other[0] + other[1] > one[0] and other is not one for other in small[bisect.bisect_left(starts, one[0] - longest):bisect.bisect_right(starts, one[0] + one[1])])
    return [(*one, others(one)) for one in out]


def middle(numbers, of=0.5):
    return sorted(numbers)[min(len(numbers) - 1, int(len(numbers) * of))]


def beside(n):
    return "none" if n == 0 else "one" if n == 1 else "two or more"


def tell(stretches):
    """stretches: [(its name, asks)]"""
    kinds = collections.Counter(one[2] for _, its in stretches for one in its)
    print("| kind | stretch | asks | first word, ms, in the middle | nine in ten | over 1 s | given up without a word |\n|---|---|---:|---:|---:|---:|---:|")
    for kind, _ in kinds.most_common():
        for name, its in stretches:
            some = [one for one in its if one[2] == kind]
            if some:
                came = [one[1] for one in some if one[3]]
                print(f"| {kind} | {name} | {len(some)} | {middle(came) if came else '–'} | {middle(came, 0.9) if came else '–'} | {sum(one[1] > LATE for one in some)} | {sum(not one[3] for one in some)} |")
    # One given up counts with the time it was waited for: left out, the slowest would be the ones that are missing.
    cell = {(kind, name, many): [one[1] for one in its if one[2] == kind and beside(one[4]) == many] for kind in kinds for name, its in stretches for many in ("none", "one", "two or more")}
    print("\n| kind | stretch | other asks beside it: none | one | two or more |\n|---|---|---:|---:|---:|")
    for kind, many in kinds.most_common():
        if many >= ENOUGH:
            for name, _ in stretches:
                print(f"| {kind} | {name} | " + " | ".join(f"{middle(some)} ({len(some)})" if some else "–" for some in (cell[kind, name, n] for n in ("none", "one", "two or more"))) + " |")
    told = {"the service": [], "our own load": []}
    for kind in kinds:
        if len(stretches) > 1:
            before, after = cell[kind, stretches[0][0], "none"], cell[kind, stretches[-1][0], "none"]
            if min(len(before), len(after)) >= ENOUGH:
                told["the service"].append((kind, middle(after) / max(middle(before), 1), SERVICE))
        for name, _ in stretches:
            alone, crowded = cell[kind, name, "none"], cell[kind, name, "two or more"]
            if min(len(alone), len(crowded)) >= ENOUGH:
                told["our own load"].append((f"{kind}, {name}", middle(crowded) / max(middle(alone), 1), LOAD))
    print()
    out = {}
    for name, each in told.items():
        so = [one for one in each if one[1] >= one[2]]
        out[name] = (len(so), len(each))
        print(f"**{name}:** in {len(so)} of the {len(each)} that can be compared" + (": " + " · ".join(f"{kind} {times:.1f} times" for kind, times, _ in so) if so else ""))
    return out


def test():
    line = lambda s, kind, ms: f"{s:.3f} lamp pai-mind[7]: pai-mind: an ask: {kind}, told 900 bytes, functions 0, lines 80; 300 tokens, 200 known from before, 1 in the answer; headers at {ms - 5} ms, begun at {ms} ms"
    early = [line(1000 + 10 * n + 0.2, "whether a guest may", 200) for n in range(20)]
    late = [line(5000 + 10 * n + 0.3, "whether a guest may", 300) for n in range(20)]
    crowd = [text for n in range(20) for text in (line(7000 + 10 * n + 0.6, "whether a guest may", 600), line(7000 + 10 * n + 0.7, "who a line is for", 700), line(7000 + 10 * n + 0.9, "the talk", 900))]
    up = ["9000.500 lamp pai-mind[7]: pai-mind: an ask was given up at 1500 ms, without a word yet: whether a guest may, told 900 bytes, functions 0, lines 80", "9001.0 lamp pai-mind[7]: pai-mind: line l-1: whole", "an ask: nonsense"]
    got = asks(early + late + crowd + up)
    assert len(got) == 101 and got[-1] == (8_999_000.0, 1500, "whether a guest may", False, 0), got[-1]
    assert [one[4] for one in got[:3]] == [0, 0, 0] and {one[4] for one in got[40:100]} == {2}, got[40:44]
    cut = lambda since, until: [one for one in got if since <= one[0] / 1000 < until]
    assert tell([("early", cut(900, 4000)), ("late", cut(4900, 9100))]) == {"the service": (1, 1), "our own load": (1, 1)}
    assert tell([("early", cut(900, 4000)), ("same", cut(900, 4000))]) == {"the service": (0, 1), "our own load": (0, 0)}
    steps = asks(early + [line(1000 + 10 * n + 0.2, STEP, 700) for n in range(20)])
    assert {(one[2], one[4]) for one in steps} == {("whether a guest may", 0), (STEP, 1)}, steps[:3]
    with tempfile.NamedTemporaryFile("w+") as file:
        file.write("\n".join(early)), file.flush()
        assert len(asks(open(file.name))) == 20
    assert at_ms("2026-12-29T08:02:00.500000+07:00 lamp x") == at_ms("1798506120.500 lamp x")
    print("ok")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("journals", nargs="*")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--stretch", action="append", default=[], help="HH:MM-HH:MM, the earlier first")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    found = asks(line for name in given.journals for line in open(name, errors="replace"))
    clock = lambda one: datetime.datetime.strptime(f"{given.day} {one}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000
    whole = [(name, [clock(one) for one in name.split("-")]) for name in given.stretch] or [("all of it", (0, 10 ** 14))]
    stretches = [(name, [one for one in found if since <= one[0] < until]) for name, (since, until) in whole]
    print(f"{len(found)} asks in the journal; " + ", ".join(f"{len(its)} in {name}" for name, its in stretches) + "\n")
    if not any(its for _, its in stretches):
        sys.exit("none of them in these stretches: is the journal printed with -o short-unix, and is it `pai-mind`'s?")
    return tell(stretches)


if __name__ == "__main__":
    main()
