#!/usr/bin/env python3
"""How often is the eyes' own word for what somebody does (`humans/doing_now`) right? Held against what two people wrote down of the films by eye. No model.

    python3 -B -I how_right.py --test
    python3 -B -I how_right.py meeting FOLDER HH:MM:SS [FOLDER HH:MM:SS ...]      each run of that film on the lamp, and when its first picture came
    python3 -B -I how_right.py desk FOLDER HH:MM:SS

A thought is told that word. One wrong word in ten ended up in its record as so (print 4747), so the PM asks whether it is right more often than wrong; if not, it goes out of the thought.

**What is so, second by second,** from the sheets of hear-m2 (`among-people-sheet.tsv`, the meeting, 30 min) and Touch (#13392 8275253848, the quiet desk, 38 min), written before this was:
- they write, or look down for a minute and may read: `working`, `reading`, each where the sheet has it
- they talk, laugh, point or turn to somebody: only `none` is right, for the word means somebody at work, reading or sitting still; where they only laugh along with the others `resting` is as well
- they sit and hardly move: `resting`, and `reading` where they look down
- the sheets have nobody eat, drink or telephone: those three are wrong wherever they're said
- anywhere else the sheet says nothing of it: `working`, `reading` and `resting` are *not known* there, and count for neither side
Readings less than 3 s from an edge of such a stretch count for neither side either.

**Bars, set before any run, 1 January, 17:20.** Of the readings that name something and can be judged, over all runs of a film:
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

EDGE, MOVED, LEAST = 3, 47, 10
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


def judge(film, at_s, kind):
    """"right", "wrong", or None where nobody can say."""
    if kind in NEVER:
        return "wrong"
    for since, until, right in FILMS[film][1]:
        if since <= at_s < until:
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


def count(film, each):
    """By kind: how many, right, wrong; and right and wrong with every time moved on."""
    length, rows = FILMS[film][0], collections.defaultdict(lambda: [0, 0, 0, 0, 0])
    for at_s, kind, _ in each:
        if not 0 <= at_s < length:
            continue
        row = rows[kind]
        row[0] += 1
        for place, second in ((1, at_s), (3, (at_s + MOVED) % length)):
            said = judge(film, second, kind)
            row[place] += said == "right"
            row[place + 1] += said == "wrong"
    return rows


def share(right, wrong):
    return f"{100 * right / (right + wrong):.0f}" if right + wrong else "-"


def verdict(rows):
    right, wrong = (sum(row[at] for kind, row in rows.items() if kind != "none") for at in (1, 2))
    if right + wrong < LEAST:
        return "NO VERDICT, fewer than 10 that can be judged"
    return "HELD" if right >= 2 * wrong else "MISSED: wrong more often than right, out of the thought" if wrong > right else "MISSED: right more often than wrong, and not in 2 of 3"


def told(film, runs):
    every = [one for each in runs for one in each]
    rows = count(film, every)
    print(f"{film}: {len(runs)} runs, {sum(row[0] for row in rows.values())} readings")
    print("\n| the eyes say | readings | right | wrong | not known | right, of 100 judged | the same 47 s later | |\n|---|---:|---:|---:|---:|---:|---:|---|")
    for kind, (many, right, wrong, late, late_wrong) in sorted(rows.items(), key=lambda row: -row[1][0]):
        few = "few" if right + wrong < LEAST else "no better than chance" if kind not in NEVER and share(right, wrong) != "-" and right * (late + late_wrong) <= late * (right + wrong) else ""
        print(f"| {kind} | {many} | {right} | {wrong} | {many - right - wrong} | {share(right, wrong)} | {share(late, late_wrong)} | {few} |")
    right, wrong = (sum(row[at] for kind, row in rows.items() if kind != "none") for at in (1, 2))
    print(f"| **all that name something** | {sum(row[0] for kind, row in rows.items() if kind != 'none')} | {right} | {wrong} | | **{share(right, wrong)}** | | |")
    for least in (0.5, 0.7, 0.9):
        sure = count(film, [one for one in every if one[2] >= least])
        right, wrong = (sum(row[at] for kind, row in sure.items() if kind != "none") for at in (1, 2))
        print(f"- of those at {least} and more: {right} right, {wrong} wrong, {share(right, wrong)} of 100")
    if len(runs) > 1:
        by_slot = [{int(at_s // 5): kind for at_s, kind, _ in each if 0 <= at_s < FILMS[film][0]} for each in runs]
        both = [(one[slot], other[slot]) for n, one in enumerate(by_slot) for other in by_slot[n + 1:] for slot in one.keys() & other.keys()]
        print(f"- the same five seconds of the film in two runs: the same word in {100 * sum(a == b for a, b in both) / max(1, len(both)):.0f} of 100")
    hours = sum(max((at_s for at_s, *_ in each), default=0) for each in runs) / 3600
    print(f"- eating, drinking or a call that nobody has on the sheet: {sum(rows[kind][0] for kind in NEVER) / max(hours, 1e-9):.0f} readings an hour")
    print("\n**" + verdict(rows) + "**")


def test():
    for film, (length, stretches) in FILMS.items():
        assert all(a[1] <= b[0] for a, b in zip(stretches, stretches[1:])) and stretches[-1][1] <= length, film
    assert judge("meeting", 220, "working") == "right" and judge("meeting", 220, "resting") == "wrong" and judge("meeting", 212, "working") is None
    assert judge("meeting", 900, "reading") == "right" and judge("meeting", 100, "reading") == "wrong" and judge("meeting", 1, "none") == "right"
    assert judge("meeting", 280, "working") is None and judge("meeting", 280, "drinking") == "wrong" and judge("desk", 30, "on_a_call") == "wrong"
    assert judge("desk", 250, "resting") == "right" and judge("desk", 2040, "resting") == "wrong" and judge("meeting", 1798, "working") == "right"
    good = [(float(at), "working" if 211 <= at < 247 else "none", 0.8) for at in range(2, 1800, 5)]
    assert verdict(count("meeting", good[:60])) == "NO VERDICT, fewer than 10 that can be judged"
    down = [(float(at), "working", 0.8) for at in range(893, 958, 5)]
    assert verdict(count("meeting", down)) == "HELD"
    assert verdict(count("meeting", down + [(10.0, "on_a_call", 0.9)] * 10)).startswith("MISSED: right more")
    assert verdict(count("meeting", down + [(10.0, "on_a_call", 0.9)] * 20)).startswith("MISSED: wrong more")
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
