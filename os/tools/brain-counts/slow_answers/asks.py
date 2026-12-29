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
**Read, 29 Dec 20:20:** the service, by "who a line is for", 1.4 times. But the short questions all got later by 150 to 230 ms, whichever of the two models they went to: that looks like the way there and not like a model. And the PM asked why half of "whether a skill fits" is given up. By reading: it's let go and asked anew
at each word anybody says. *Two tables since then, set before their run:*
- **the way there:** half or more of what the short kinds got later by was gone before the service had sent its headers. Then no model was slower, and the network or the relay is what to look at. *Headers may also wait for a place in a model's queue, so it's a hint and not a proof*
- **the question about a skill:** the questions somebody waits for come 1.3 times as late while it's under way, in half of the cells or more. Then it's to wait for a pause of the talk instead of beginning anew at each word. If not, it costs tokens and nobody's time, and is no hurry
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
SKILL = "whether a skill fits"   # the thinking's as well: asked anew at each word anybody says, 1,152 times an hour among people, seven of ten given up (29 Dec)
WAITED = ("who a line is for", "whether they have finished", "whose words they are", "the talk", "whether they want the rest", "whether a guest may", "a small one before its own words")   # somebody waits for these
STEP = "a step"      # the thinking's, in `pai-thought`'s journal: it writes for a second and more behind its first word, so when it began isn't in its line


def at_ms(text):
    head = text.split(" ", 1)[0]
    try:
        return float(head) * 1000 if re.fullmatch(r"\d+\.\d+", head) else datetime.datetime.fromisoformat(head).timestamp() * 1000
    except ValueError:
        return None


def asks(lines):
    """[(asked at, ms to its first word or until it was given up, its kind, whether a word came, others beside it, ms to the headers, whether SKILL was under way)], oldest first."""
    out = []
    for text in lines:
        found, up = BEGAN.search(text), GIVEN_UP.search(text)
        at = at_ms(text) if found or up else None
        if at is None:
            continue
        if up:
            out.append([at - int(up[1]), int(up[1]), up[2] or "without a name", False, None])
        elif found[4]:
            out.append([at - int(found[4]), int(found[4]), found[1] or "without a name", True, int(found[3])])
    out.sort(key=lambda one: one[0])
    small = [one for one in out if one[2] != STEP]
    starts, longest = [one[0] for one in small], max((one[1] for one in small), default=0)
    others = lambda one: sum(other[0] + other[1] > one[0] and other is not one for other in small[bisect.bisect_left(starts, one[0] - longest):bisect.bisect_right(starts, one[0] + one[1])])
    skill = [one for one in small if one[2] == SKILL]
    begins, most = [one[0] for one in skill], max((one[1] for one in skill), default=0)
    fits = lambda one: any(other[0] + other[1] > one[0] and other is not one for other in skill[bisect.bisect_left(begins, one[0] - most):bisect.bisect_right(begins, one[0] + one[1])])
    return [(*one[:4], others(one), one[4], fits(one)) for one in out]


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
    print("\n| kind | stretch | until the service took it (its headers), ms, in the middle | from there to the first word |\n|---|---|---:|---:|")
    way = []
    for kind, many in kinds.most_common():
        each = [[one for one in its if one[2] == kind and one[3]] for _, its in stretches]
        if min(map(len, each)) >= ENOUGH:
            for (name, _), some in zip(stretches, each):
                print(f"| {kind} | {name} | {middle([one[5] for one in some])} | {middle([one[1] - one[5] for one in some])} |")
            first, last = each[0], each[-1]
            whole, there = (middle([of(one) for one in last]) - middle([of(one) for one in first]) for of in (lambda one: one[1], lambda one: one[5]))
            if whole >= 50:
                way.append(there / whole)
    if len(stretches) > 1 and way:
        print(f"\nof what each kind got later by, from the first stretch to the last, this much was gone before the service had taken it: {100 * middle(way):.0f} of 100 in the middle of {len(way)} kinds")
    print("\n| somebody waits for it | stretch | while \"whether a skill fits\" was under way | while it wasn't |\n|---|---|---:|---:|")
    held = []
    for kind in WAITED:
        for name, its in stretches:
            beside_it, without = ([one[1] for one in its if one[2] == kind and one[6] == so] for so in (True, False))
            if min(len(beside_it), len(without)) >= ENOUGH:
                held.append(middle(beside_it) / max(middle(without), 1))
                print(f"| {kind} | {name} | {middle(beside_it)} ({len(beside_it)}) | {middle(without)} ({len(without)}) |")
    if held:
        print(f"\n**the question about a skill holds others up:** 1.3 times as late or more in {sum(times >= SERVICE for times in held)} of {len(held)}")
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
    assert len(got) == 101 and got[-1] == (8_999_000.0, 1500, "whether a guest may", False, 0, None, False) and got[0][5] == 195, got[-1]
    skill = asks([line(1000 + 10 * n + 0.2, "the talk", 200) for n in range(4)] + [line(1010.5, SKILL, 900), line(1030.1, SKILL, 300)])
    assert [one[6] for one in skill if one[2] == "the talk"] == [False, True, False, True], skill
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
