#!/usr/bin/env python3
"""A remark of the lamp's own ended as `model_failed` or `late`. Was it the model for its words, or a small yes or no beside it that had no answer in time (Reviewer 5 on #13122, 29 December: "about half were lost to a yes or no that came too late")?

    python3 -B failed_or_asked.py --journal FILE... --bus BUS... [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM]
    python3 -B failed_or_asked.py --test

FILE: the journal of `pai-mind` (`-o short-unix` or short-iso-precise), also .gz. BUS: files or folders with `mind/decision`. No model is asked and no word is printed: clocks and codes.

Each such end is held against the journal's own lines on small questions, from 3 s before it to 0.3 s after:

- **no answer**: one of them says "not known", "wasn't known in time" or "no conclusive answer". Which of them stands beside it
- **answered**: the lines there are have their answers, so it was something else · **no line**: nothing of the kind was asked

It goes by time, so one that belongs to another remark of the same three seconds may be taken for this one's: ends that share a line are marked `shared`, and are read by hand. One wish asked again and again (`-again-N`) is one matter in the
last table, with `no answer` if any of its ends was.

**Set before the run** (Reviewer 5's, 20:09), of the `model_failed` ends: half or more had a small question without an answer, and the new code comes before Brain Loop's piece, which would else ask for words that were there. Fewer: the
longer wait is the mend. Under five of them: no verdict from this stretch alone, both are added up. `late` stands beside it and is in no verdict."""
import argparse
import collections
import datetime
import gzip
import re
import sys

import judge_saw
import same_subject  # noqa: F401  (it puts the folders of the others on the path)
from same_subject import ZONE, real_talk

CODES = FAILED, LATE = "model_failed", "late"
BEFORE_MS, AFTER_MS = 3_000, 300
# (what is asked, how its line begins, how that line says that there was no answer)
QUESTIONS = (
    ("does their talk go on, can it wait", re.compile(r"others talked near it: their talk goes on"), re.compile(r"goes on: not known|can't wait: not known")),
    ("can the finished words wait", re.compile(r"the finished words can't wait"), re.compile(r"can't wait: not known")),
    ("do they still fit", re.compile(r"whether its own words fit now"), re.compile(r"wasn't known in time|isn't known")),
    ("are the final words the same once more", re.compile(r"it has brought this up before|it said just these words"), re.compile(r"no conclusive answer|once more: None")),
    ("had it brought this up before", re.compile(r"whether it brought this up before"), re.compile(r"isn't known")),
    ("is anybody here for it", re.compile(r"nobody is there: somebody here it is for"), re.compile(r"for: not known|hears it: not known")),
)
# Asked of finished words alone: with one of these beside it the words were there (Bus, 29 December).
WRITTEN = {"can the finished words wait", "are the final words the same once more"}
NO, YES, NONE = "no answer", "answered", "no line"


def asked(lines):
    """[(ms, which question, whether it had no answer)] in their order."""
    out = []
    for line in lines:
        for name, begins, unknown in QUESTIONS:
            if begins.search(line) and (at := judge_saw.when(line)):
                out.append((at, name, bool(unknown.search(line))))
                break
    return sorted(out)


def count(told, journal):
    """[(ms, code, the matter, way, [questions without an answer], shared)] of each such end."""
    ends = [(at, body["quiet"], re.sub(r"-again-\d+$", "", str(body.get("cause_id")))) for at, topic, body in told if topic == "mind/decision" and body.get("cause") == "moment" and body.get("quiet") in CODES]
    near = [[n for n, one in enumerate(journal) if at - BEFORE_MS <= one[0] <= at + AFTER_MS] for at, *_ in ends]
    times = collections.Counter(n for its in near for n in its if journal[n][2])
    out = []
    for (at, code, matter), its in zip(ends, near):
        missing = [n for n in its if journal[n][2]]
        out.append((at, code, matter, NO if missing else YES if its else NONE, sorted({journal[n][1] for n in missing}), any(times[n] > 1 for n in missing)))
    return out


def tell(ends, journal):
    print(f"{len(journal)} small questions in the journal, {sum(one[2] for one in journal)} without an answer\n\n| when | told as | a small question beside it | which had no answer |\n|---|---|---|---|")
    for at, code, _, way, which, shared in ends:
        print(f"| {datetime.datetime.fromtimestamp(at / 1000, ZONE):%H:%M:%S} | `{code}` | {way}{', shared' if shared else ''} | {' · '.join(which) or '-'} |")
    there = [one for one in ends if WRITTEN & set(one[4])]
    print(f"\nits words were written by then, by the question itself: {len(there)} of {len(ends)}; of the others it can't be told")
    print("\n| told as | ends | no answer | answered | no line | matters | of these, with one without an answer |\n|---|---:|---:|---:|---:|---:|---:|")
    for code in CODES:
        its = [one for one in ends if one[1] == code]
        ways, matters = collections.Counter(one[3] for one in its), {one[2] for one in its}
        print(f"| `{code}` | {len(its)} | {ways[NO]} | {ways[YES]} | {ways[NONE]} | {len(matters)} | {len({one[2] for one in its if one[3] == NO})} |")
    failed = [one for one in ends if one[1] == FAILED]
    if not journal:
        return print("no line of a small question in the journal: nothing is told by this")
    if len(failed) < 5:
        return print("fewer than five `model_failed`: no verdict from this stretch alone")
    verdict = "the code comes first" if sum(one[3] == NO for one in failed) * 2 >= len(failed) else "the longer wait is the mend"
    print(verdict)
    return verdict


def test():
    base = 1_798_500_000_000
    note = lambda ms, text: f"{(base + ms) / 1000:.6f} lamp pai-mind[7]: pai-mind: {text}"
    lines = [note(9_000, "whether its own words fit now wasn't known in time"), note(19_000, "others talked near it: their talk goes on: no, its own words can't wait: no: they are said (asked, 300 ms)"),
             note(39_500, "others talked near it: their talk goes on: not known, its own words can't wait: no: they are left unsaid (asked, 1000 ms)"), note(49_000, "the finished words can't wait: not known"),
             note(60_100, "it has brought this up before, 2 min ago: no conclusive answer about the final words, kept quiet"), note(5, "something else")]
    end = lambda ms, wish, code, cause="moment": (base + ms, "mind/decision", {"cause": cause, "cause_id": wish, "quiet": code, "said": False})
    told = [end(10_000, "s-1", FAILED), end(20_000, "s-2", FAILED), end(30_000, "s-3", FAILED), end(40_000, "s-4", LATE), end(50_000, "s-5", FAILED), end(50_500, "s-6-again-1", FAILED), end(60_000, "s-6-again-2", FAILED),
            end(61_000, "l-1", FAILED, "line"), end(62_000, "s-7", "unsaid")]
    journal = asked(lines)
    got = count(told, journal)
    assert [(one[2], one[3], len(one[4]), one[5]) for one in got] == [("s-1", NO, 1, False), ("s-2", YES, 0, False), ("s-3", NONE, 0, False), ("s-4", NO, 1, False), ("s-5", NO, 1, True), ("s-6", NO, 1, True), ("s-6", NO, 1, False)], got
    assert tell(got, journal) == "the code comes first"
    assert tell(got[:3] + got[1:3] * 2, journal) == "the longer wait is the mend"
    assert tell(got[:3], journal) is None and tell(got, []) is None
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--journal", nargs="*", default=[])
    given.add_argument("--bus", nargs="*", default=[])
    given.add_argument("--from", dest="begin", default="08:02")
    given.add_argument("--to", default="17:49")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.journal or not given.bus:
        sys.exit("--journal and --bus, both")
    ms = lambda clock: datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000
    begin, end = ms(given.begin), ms(given.to)
    real_talk.WANTED = ("mind/decision",)
    told = sorted((row for name in given.bus for row in real_talk.rows(name) if begin <= row[0] < end), key=lambda row: row[0])
    lines = (line for name in given.journal for line in (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")))
    journal = [one for one in asked(lines) if begin - BEFORE_MS <= one[0] < end + AFTER_MS]
    return tell(count(told, journal), journal)


if __name__ == "__main__":
    main()
