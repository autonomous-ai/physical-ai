#!/usr/bin/env python3
"""How often is the eyes' own word for what somebody does (`humans/doing_now`) right? Held against what two people wrote down of the films by eye. No model.

    python3 -B -I how_right.py --test
    python3 -B -I how_right.py meeting FOLDER HH:MM:SS [FOLDER HH:MM:SS ...]      each run of that film on the lamp, and when its first picture came
    python3 -B -I how_right.py desk FOLDER HH:MM:SS

Look-up's piece (contract 0.621) would tell a thought that word; until then it is never told, and only "on a call" does anything: the lamp holds its words. One wrong word in ten ended up in a thought's record as so (print 4747), so the PM asks whether it is right more often than wrong.

**What is so, second by second,** from the sheets of hear-m2 (`among-people-sheet.tsv`, the meeting, 30 min) and Touch (#13392 8275253848, the quiet desk, 38 min), written before this was:
- they write, or look down for a minute and may read: `working`, `reading`, each where the sheet has it
- they talk, laugh, point or turn to somebody: only `none` is right, for the word means somebody at work, reading or sitting still; where they only laugh along with the others `resting` is as well
- they sit and hardly move: `resting`, and `reading` where they look down
- the sheets have nobody eat, drink or telephone: those three are wrong in every stretch that can be judged, and told by the hour for the whole film
- anywhere else the sheet says nothing of it: *not known*, and counts for neither side
Readings less than 3 s from an edge of such a stretch count for neither side either.

**Two things by the laptop team (#13392 8278828162), put in before any run:**
- *"On a call" has two sources* (`eyes/src/doing_now.rs`): the model, or `CallCue`, a rule by how much one face speaks in 20 s. The cue's sureness is a whole number of twentieths, from 0.5, and the model's isn't, so they're told apart. The bar is for the model's words.
- *A word is the mean of up to four pictures, 5.25 s apart,* so it speaks of the last 16 s too. The bar is for readings at least 16 s into a stretch; all of them stand beside it, which tells "late" from "wrong".

**Bars, set before any run, 1 January, 17:20, and put right as above at 17:26, before any run.** Of the readings that name something and can be judged, over all runs of a film:
- **right in at least 2 of 3, or the word isn't worth telling;** wrong more often than right, and it goes out
- and the named kind has to be right more often where it's said than by chance: the same readings with every time moved on by 47 s (Touch's way)
- a kind with fewer than 10 judged readings says nothing by itself
*What it can't show:* whether the eyes see it when somebody does eat, drink or telephone. In both films nobody does. Two people, one light, a camera closer than the lamp's."""
import collections
import datetime
import gzip
import json
import os
import sys

EDGE, MOVED, LEAST, LOOKS_BACK, HOLDS = 3, 47, 10, 16, 0.5
ZONE = datetime.timezone(datetime.timedelta(hours=7))
NEVER = ("eating", "drinking", "on_a_call")
WRITES, DOWN, TALKS, LISTENS, STILL = ("working",), ("working", "reading"), ("none",), ("none", "resting"), ("resting",)
# (from s, to s, what is right there), by the sheets' own rows.
FILMS = {
    "meeting": (1800, [
        (0, 195, TALKS), (211, 247, WRITES), (249, 256, TALKS), (268, 271, TALKS), (291, 298, WRITES), (327, 335, TALKS), (370, 387, WRITES), (404, 407, TALKS), (423, 425, TALKS), (439, 444, TALKS),
        (464, 473, TALKS), (514, 527, TALKS), (600, 605, TALKS), (626, 638, LISTENS), (648, 670, TALKS), (695, 702, WRITES), (732, 740, TALKS), (762, 774, LISTENS), (890, 962, DOWN), (1016, 1020, TALKS),
        (1103, 1116, TALKS), (1142, 1156, TALKS), (1188, 1250, DOWN), (1285, 1293, WRITES), (1299, 1305, TALKS), (1412, 1425, TALKS), (1479, 1484, TALKS), (1531, 1543, TALKS), (1605, 1615, TALKS),
        (1686, 1698, TALKS), (1704, 1708, TALKS), (1730, 1768, WRITES), (1783, 1800, WRITES)]),
    "desk": (2280, [
        (204, 300, ("resting", "reading")), (985, 1050, STILL), (1340, 1486, ("resting", "reading")), (1997, 2084, DOWN)]),
}


def by_cue(kind, sure):
    return kind == "on_a_call" and sure >= 0.5 and abs(sure * 20 - round(sure * 20)) < 1e-4


def judge(film, at_s, kind, into=0):
    """"right", "wrong", or None where nobody can say; `into`, only from so many seconds into a stretch."""
    for since, until, right in FILMS[film][1]:
        if since <= at_s < until:
            if at_s - since < into:
                return None
            if at_s - since < EDGE and since > 0 or until - at_s <= EDGE and until < FILMS[film][0]:
                return None
            return "right" if kind in right else "wrong"
        if since - EDGE < at_s < since or until <= at_s < until + EDGE:
            return None
    return None


def readings(folder, began):
    """(seconds of the film, kind, how sure) of each reading."""
    path = next(path for name in ("bus.jsonl", "bus.jsonl.gz") if os.path.exists(path := os.path.join(folder, name)))
    first = None
    with (gzip.open if path.endswith(".gz") else open)(path, "rt", encoding="utf-8", errors="replace") as file:
        for line in file:
            if '"humans/doing_now"' not in line[:200]:
                continue
            try:
                row = json.loads(line)
            except ValueError:
                continue
            at = datetime.datetime.fromtimestamp(row["at"] / 1000, ZONE)
            if first is None:
                hour, minute, second = map(float, began.split(":"))
                first = at.replace(hour=int(hour), minute=int(minute), second=0, microsecond=0) + datetime.timedelta(seconds=second)
            yield (at - first).total_seconds(), row["b"]["doing"], row["b"].get("confidence") or 0


def count(film, each, into=0):
    """By kind: how many, right, wrong; and right and wrong with every time moved on."""
    length, rows = FILMS[film][0], collections.defaultdict(lambda: [0, 0, 0, 0, 0])
    for at_s, kind, sure in each:
        if not 0 <= at_s < length:
            continue
        kind = "on_a_call, the cue" if by_cue(kind, sure) else kind
        row = rows[kind]
        row[0] += 1
        for place, second in ((1, at_s), (3, (at_s + MOVED) % length)):
            said = judge(film, second, kind, into)
            row[place] += said == "right"
            row[place + 1] += said == "wrong"
    return rows


def share(right, wrong):
    return f"{100 * right / (right + wrong):.0f}" if right + wrong else "-"


def named(rows, at, cue=False):
    """Of what names something, by the model alone or with the cue."""
    return sum(row[at] for kind, row in rows.items() if kind != "none" and (cue or "cue" not in kind))


def verdict(rows):
    right, wrong = named(rows, 1), named(rows, 2)
    if right + wrong < LEAST:
        return "NO VERDICT, fewer than 10 that can be judged"
    return "HELD" if right >= 2 * wrong else "MISSED: wrong more often than right, not to be told" if wrong > right else "MISSED: right more often than wrong, and not in 2 of 3"


def table(rows):
    print("\n| the eyes say | readings | right | wrong | not known | right, of 100 judged | the same 47 s later | |\n|---|---:|---:|---:|---:|---:|---:|---|")
    for kind, (many, right, wrong, late, late_wrong) in sorted(rows.items(), key=lambda row: -row[1][0]):
        few = "few" if right + wrong < LEAST else "no better than chance" if right and right * (late + late_wrong) <= late * (right + wrong) else ""
        print(f"| {kind} | {many} | {right} | {wrong} | {many - right - wrong} | {share(right, wrong)} | {share(late, late_wrong)} | {few} |")
    right, wrong = named(rows, 1), named(rows, 2)
    print(f"| **all the model names** | {named(rows, 0)} | {right} | {wrong} | | **{share(right, wrong)}** | {share(named(rows, 3), named(rows, 4))} | |")


def told(film, runs):
    every = [one for each in runs for one in each]
    settled, rows = count(film, every, LOOKS_BACK), count(film, every)
    print(f"{film}: {len(runs)} runs, {sum(row[0] for row in rows.values())} readings\n\n**At least 16 s into a stretch, what the bar is for:**")
    table(settled)
    print("\n**Wherever it can be judged, late ones too:**")
    table(rows)
    print()
    for least in (0.5, 0.7, 0.9):
        sure = count(film, [one for one in every if one[2] >= least], LOOKS_BACK)
        print(f"- of the settled at {least} and more: {named(sure, 1)} right, {named(sure, 2)} wrong, {share(named(sure, 1), named(sure, 2))} of 100")
    if len(runs) > 1:
        by_slot = [{int(at_s // 5): kind for at_s, kind, _ in each if 0 <= at_s < FILMS[film][0]} for each in runs]
        both = [(one[slot], other[slot]) for n, one in enumerate(by_slot) for other in by_slot[n + 1:] for slot in one.keys() & other.keys()]
        print(f"- the same five seconds of the film in two runs: the same word in {100 * sum(a == b for a, b in both) / max(1, len(both)):.0f} of 100")
    inside = [one for one in every if 0 <= one[0] < FILMS[film][0]]
    hours = len(runs) * FILMS[film][0] / 3600
    for what, many in (("eating or drinking", sum(kind in NEVER[:2] for _, kind, _ in inside)), ("a call, by the model", sum(kind == "on_a_call" and not by_cue(kind, sure) for _, kind, sure in inside)),
                       ("a call, by the cue", sum(by_cue(kind, sure) for _, kind, sure in inside)), (f"a call at {HOLDS} and more, so that the lamp would hold its words", sum(kind == "on_a_call" and sure >= HOLDS for _, kind, sure in inside))):
        print(f"- {what}, in the whole film, where nobody does: {many / hours:.0f} readings an hour, {100 * many / max(1, len(inside)):.0f} of 100")
    for kind in NEVER:
        when = sorted({int(at_s) for at_s, said, sure in inside if said == kind and not by_cue(said, sure)})
        if when:
            print(f"- {kind} by the model, at these seconds of the film, for whoever looks there by eye: {' '.join(f'{at // 60}:{at % 60:02}' for at in when)}")
    print("\n**" + verdict(settled) + "**")


def test():
    for film, (length, stretches) in FILMS.items():
        assert all(a[1] <= b[0] for a, b in zip(stretches, stretches[1:])) and stretches[-1][1] <= length, film
    assert judge("meeting", 220, "working") == "right" and judge("meeting", 220, "resting") == "wrong" and judge("meeting", 212, "working") is None
    assert judge("meeting", 900, "reading") == "right" and judge("meeting", 100, "reading") == "wrong" and judge("meeting", 1, "none") == "right"
    assert judge("meeting", 280, "working") is None and judge("meeting", 280, "drinking") is None and judge("meeting", 220, "drinking") == "wrong" and judge("meeting", 220, "working", 16) is None and judge("meeting", 228, "working", 16) == "right"
    assert by_cue("on_a_call", 0.55) and not by_cue("on_a_call", 0.5537) and not by_cue("resting", 0.55)
    assert judge("desk", 250, "resting") == "right" and judge("desk", 2040, "resting") == "wrong" and judge("meeting", 1798, "working") == "right"
    good = [(float(at), "working" if 211 <= at < 247 else "none", 0.8) for at in range(2, 1800, 5)]
    assert verdict(count("meeting", good[:60])) == "NO VERDICT, fewer than 10 that can be judged"
    down = [(float(at), "working", 0.8) for at in range(893, 958, 5)]
    assert verdict(count("meeting", down)) == "HELD"
    assert verdict(count("meeting", down + [(10.0, "on_a_call", 0.913)] * 10)).startswith("MISSED: right more")
    assert verdict(count("meeting", down + [(10.0, "on_a_call", 0.913)] * 20)).startswith("MISSED: wrong more")
    assert verdict(count("meeting", down + [(10.0, "on_a_call", 0.9)] * 20)) == "HELD", "the cue's isn't the model's"
    rows = count("meeting", down)
    assert rows["working"][:3] == [13, 13, 0], dict(rows)
    print("test: green")


def main():
    given = sys.argv[1:]
    if given == ["--test"]:
        return test()
    film, rest = given[0], given[1:]
    told(film, [list(readings(folder, began)) for folder, began in zip(rest[::2], rest[1::2])])


if __name__ == "__main__":
    main()
