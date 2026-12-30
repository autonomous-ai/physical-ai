#!/usr/bin/env python3
"""Somebody calls "Hey Lamp", is greeted, says nothing, and comes with it only half a minute or more later, without the name. What takes that line for the lamp's?

  late.py FOLDER [JOURNAL]   one play on one build is enough. The folder's own journal unless another is named
  late.py --test             the script by itself

The judge says whom a line is for. Beside it stands a second question, "is that an answer to what the lamp asked?", and its yes turns the judge's no: of 45 lines
wrongly taken on 30 Dec it had let in 9 (#13196). Not to ask it behind a mere greeting would spare those, and lose each wish that only it had let in.
This counts them. `late10.json`: six wishes and four remarks, 25 to 90 s behind the call, two others talking in between in every other one.

Each case ends as one of: taken by the judge itself · taken by the second question alone · let go · can't be told.
Bar, set before: at most one of ten taken by the second question alone, and it can go behind a greeting; two or more, and it stays. Under eight usable: no verdict.
One throw each: where the second question had the word, the judge had said no that time, and might not the next. It prints no word of what was heard."""
import calendar
import gzip
import json
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from whose import heard, of  # noqa: E402

HERE = pathlib.Path(__file__).resolve().parent
MONTHS = ("Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec")
STAMP = re.compile(r"^(\w{3}) +(\d+) (\d\d):(\d\d):(\d\d)\.(\d+) .*?pai-call: (.*)$")
TURNED = "that line answers what the lamp asked"
SAID_TO = re.compile(r"line (\S+) was said to: (\w+) ")
ENDS = ("the judge itself", "the second question alone", "let go", "can't be told")


def turned(lines):
    """Of each line, whether the last word on whom it was said to was a no that the second question turned."""
    last, before = {}, None
    for line in lines:
        found = STAMP.match(line)
        if not found:
            continue
        month, day, hour, minute, second, part, said = found.groups()
        at = calendar.timegm((2026, MONTHS.index(month) + 1, int(day), int(hour), int(minute), int(second))) + float("0." + part)
        if said.startswith(TURNED):
            before = at
        elif told := SAID_TO.match(said):
            # The two are written one behind the other, for the same answer.
            last[told[1]] = told[2] == "Lamp" and before is not None and at - before < 0.05
            before = None
    return last


def end(clips, target, lines, taken, by_second):
    mine = clips[target]
    if not mine.get("from") or not mine.get("to"):
        return ENDS[3]
    its = [line for line, (first, last, _) in lines.items() if first < mine["to"] + 1500 and last > mine["from"] + 200]
    # A line that still holds the call is taken for that one.
    if not its or any(lines[line][0] < clips[0]["to"] for line in its):
        return ENDS[3]
    ways = [by_second.get(line, False) for line in its if taken.get(line)]
    return ENDS[2] if not ways else ENDS[1] if all(ways) else ENDS[0]


def verdict(ends):
    usable = [one for one in ends if one != ENDS[3]]
    if len(usable) < 8:
        return "NO VERDICT: fewer than eight usable"
    return "IT CAN GO behind a greeting" if usable.count(ENDS[1]) <= 1 else "IT STAYS"


def test():
    journal = ["Jan  1 10:00:01.000100 lamp pai-mind[1]: pai-call: that line answers what the lamp asked, so it is the lamp's",
               "Jan  1 10:00:01.000400 lamp pai-mind[1]: pai-call: line a was said to: Lamp (asked, 700 ms)",
               "Jan  1 10:00:02.000000 lamp pai-mind[1]: pai-call: line b was said to: Lamp (asked, 300 ms)",
               "Jan  1 10:00:03.000000 lamp pai-mind[1]: pai-call: line c was said to: Person (asked, 300 ms)"]
    assert turned(journal) == {"a": True, "b": False, "c": False}
    # Taken by the second question first, by the judge itself at its end: that one isn't lost.
    assert turned(journal + [journal[1].replace("10:00:01", "10:00:09")]) == {"a": False, "b": False, "c": False}
    clips = [{"from": 1000, "to": 2000}, {"from": 40000, "to": 41000}]
    lines = {"call": [1200, 2500, True], "x": [40300, 42000, True]}
    for taken, by, got in (({"x": True}, {"x": True}, 1), ({"x": True}, {"x": False}, 0), ({"x": False}, {}, 2), ({}, {}, 2)):
        assert end(clips, 1, lines, taken, by) == ENDS[got]
    assert end(clips, 1, {"call": [1200, 42000, True]}, {"call": True}, {}) == ENDS[3] == end(clips, 1, {}, {}, {})
    one, two, three, four = ENDS
    for ends, said in (([one] * 9 + [two], "IT CAN GO"), ([one] * 8 + [two] * 2, "IT STAYS"), ([one] * 7 + [four] * 3, "NO VERDICT")):
        assert verdict(ends).startswith(said)
    cases = json.loads((HERE / "late10.json").read_text())
    assert len(cases) == 10 and all(len(case["say"]) == len(case["voices"]) and case["target"] == len(case["say"]) - 1 for case in cases)
    assert all(case["say"][0][1] == "Hey Lamp." and case["voices"][0] == case["voices"][-1] for case in cases)
    print("ok")


def main(argv):
    if argv == ["--test"]:
        return test()
    if len(argv) not in (1, 2) or argv[0].startswith("-"):
        raise SystemExit(__doc__)
    folder = pathlib.Path(argv[0])
    lines, taken, _ = heard(folder)
    journal = pathlib.Path(argv[1]) if len(argv) == 2 else next(iter(sorted(folder.glob("journal*"))), None)
    if not journal:
        raise SystemExit("no journal in the folder: name one")
    with (gzip.open if journal.suffix == ".gz" else open)(journal, "rt", errors="replace") as text:
        by_second = turned(text)
    if not by_second:
        raise SystemExit("no line of pai-call read in the journal: nothing can be told")
    plan = {case["id"]: case for case in json.loads((HERE / "late10.json").read_text())}
    ends = []
    for case in of(folder, "cases.jsonl"):
        want = plan.get(case.get("id"))
        if want and len(case.get("said") or []) > want["target"]:
            ends.append(end(case["said"], want["target"], lines, taken, by_second))
            print(case["id"], want["kind"], "·", ends[-1])
    print("\n| | of", len(ends), "|\n|---|---:|")
    for one in ENDS:
        print(f"| {one} | {ends.count(one)} |")
    print("\n" + verdict(ends))
    return None


if __name__ == "__main__":
    main(sys.argv[1:])
