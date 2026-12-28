#!/usr/bin/env python3
"""An answer begun at the pause, beside the question whom the line was for, is ready sooner. How often is it thrown away as the line is taken, for what, and how much longer do they wait then?

    thrown.py JOURNAL...        `pai-mind`'s journal of played lists or a day (`journalctl -o short-unix` or as it is; `.gz` too)
    thrown.py --try

It reads three of the program's own lines and prints counts, times and the program's own words for its reasons. No line id, nobody's words.

- *kept:* the line was answered by the talk begun beside the question.
- *thrown away:* that talk was let go as the line was taken, and the model asked anew. Only these cost anybody time.
- *not begun:* answered, with no such talk: too short a pause, or none.
Left out, as nobody waits for them: talks let go because the line wasn't for the lamp or had ended, and those that gave way at the next pause of the same line, when more had been said.

What it can't show: whether the reason was a good one. "something_said" and "a_setting" are mostly right, as the answer would have been told wrongly.
Bars, fixed before any run. `a_skill`: every one of them before `bb9419b536` where nothing was turned on or off is that commit's gain; none in 100 answers, and it mends what hardly happens, and I say
so. All reasons together: under 1 in 10 of those begun, or less than 0.5 s more to the first word in the middle, and there is nothing here to take; else the most frequent one is looked at line by line."""
import collections
import gzip
import pathlib
import re
import statistics
import sys
import tempfile

ANSWER = re.compile(r"pai-mind: line (\S+): [a-z_ ]+; first words (?:(\d+) ms|none), the end (\d+) ms after it came")
KEPT = re.compile(r"pai-mind: line (\S+): its talk was begun beside the question, (\d+) ms ago")
THROWN = re.compile(r"pai-mind: line (\S+): the talk begun beside the question is thrown away: ([a-z_]+)(, \d+ ms after it was begun)?")
NOBODY_WAITS = {"not_called", "ended", "no_words", "answered", "awaiting_address"}


def read(names):
    """Of each line answered with words: its reason, or "kept", or "not begun", and ms to the first words."""
    first, kept, thrown = {}, set(), {}
    for name in names:
        with (gzip.open if str(name).endswith(".gz") else open)(name, "rt", errors="replace") as file:
            for text in file:
                if one := ANSWER.search(text):
                    first.setdefault(one[1], int(one[2]) if one[2] else None)
                elif one := KEPT.search(text):
                    kept.add(one[1])
                elif (one := THROWN.search(text)) and not one[3] and one[2] not in NOBODY_WAITS:
                    thrown[one[1]] = one[2]
    return [(thrown.get(line) or ("kept" if line in kept else "not begun"), ms) for line, ms in first.items() if ms is not None]


def told(names):
    rows = read(names)
    if not rows:
        raise SystemExit("NO RESULT: not one answer in what was read. Is it pai-mind's journal?")
    by = collections.defaultdict(list)
    for why, ms in rows:
        by[why].append(ms)
    lost = [ms for why, times in by.items() if why not in ("kept", "not begun") for ms in times]
    middle = lambda times: f"{statistics.median(times) / 1000:.2f} s" if times else "–"
    begun = len(by["kept"]) + len(lost)
    print(f"{len(rows)} answers with words · begun beside the question {begun} · thrown away as the line was taken {len(lost)}" + (f", {100 * len(lost) / begun:.0f} of 100" if begun else ""))
    print("\n| | answers | to the first word, the middle |\n|---|---:|---:|")
    print(f"| kept | {len(by['kept'])} | {middle(by['kept'])} |\n| thrown away | {len(lost)} | {middle(lost)} |\n| not begun | {len(by['not begun'])} | {middle(by['not begun'])} |")
    if lost:
        print("\n| thrown away for | times | to the first word, the middle |\n|---|---:|---:|")
        for why, times in sorted(by.items(), key=lambda one: -len(one[1])):
            if why not in ("kept", "not begun"):
                print(f"| {why} | {len(times)} | {middle(times)} |")
    print()
    return {why: len(times) for why, times in by.items() if times}


def try_out():
    line = lambda n, text: f"1766950000.{n:03} lamp pai-mind[7]: pai-mind: line l-{n}: {text}\n"
    done = lambda n, ms: line(n, f"answered; first words {ms} ms, the end 4000 ms after it came; 1 acts")
    begun = lambda n: line(n, "its talk was begun beside the question, 700 ms ago")
    gone = lambda n, why: line(n, f"the talk begun beside the question is thrown away: {why}")
    text = (begun(1) + done(1, 900) + gone(2, "a_skill") + done(2, 1900) + gone(3, "said_on, 300 ms after it was begun") + begun(3) + done(3, 1000) + gone(4, "not_called")
            + done(5, 2000) + gone(6, "other_words") + done(6, 2100) + line(7, "answered; first words none, the end 90 ms after it came; 0 acts"))
    with tempfile.TemporaryDirectory() as folder:
        path = pathlib.Path(folder) / "journal"
        path.write_text(text)
        assert told([path]) == {"kept": 2, "a_skill": 1, "other_words": 1, "not begun": 1}
        path.write_text("nothing of it\n")
        try:
            told([path])
        except SystemExit as said_so:
            assert "NO RESULT" in str(said_so)
        else:
            raise AssertionError("an empty journal passed for a result")
    print("ok")


if __name__ == "__main__":
    if len(sys.argv) < 2 or sys.argv[1] in ("-h", "--help"):
        raise SystemExit(__doc__)
    try_out() if sys.argv[1] == "--try" else told(sys.argv[1:])
