#!/usr/bin/env python3
"""The three questions somebody waits for, asked of the queue of the thinking's model: how soon is their first word there? No model, no word of anybody's.

    three_waits.py JOURNAL [JOURNAL …]      `pai-mind`'s journal, .txt or .txt.gz; all of one build, taken together
    three_waits.py test

Bar (Mood 2, #13196, 30 Dec): nine in ten within 1 s, then that question stays where it is and its commit isn't laid.
An ask that was given up says one of two things in the journal (`model.rs`):
  "given up at N ms, without a word yet"         after more than a second it is late, for certain; before that nobody knows what it would have been
  "given up, and its answer didn't end"          its first word had come and was handed on, and when isn't told
So HELD wants nine in ten with every one that isn't known counted as late, MISSED means under nine in ten even with every one of those counted
as in time. Between the two, or with fewer than ten asked: no verdict.
**"The rest" goes by the answers and not by the asks.** It goes out at a pause already, several asks side by side, and they are let go
as soon as nobody needs them (`rest.rs`): how many are given up says nothing of a wait. `pai-mind: waits for LINE: …, the rest N ms, …` says how long an
answer stood for it. Every answer has that line, and 0 ms where the question was answered in time or there was none: the journal doesn't tell
the two apart. Left out, the good ones would go as the queue empties and the slow ones stay. So its bar (Builder 4's, #13196, 8212405233, before the
run): 19 in 20 *of all answers* for no more than 1 s, as those never asked are in it too; and the question asked ten times at least, by the asks above, else
no verdict. Those that stood for it are shown beside it.
What this can't see: an answer without that line, and an ask given up before the service had sent anything at all has no line, in builds without `fourth/pictures-weighed`."""
import gzip
import re
import sys

QUESTIONS = {
    "whether they want the rest": "do they want the rest?",
    "whose words they are": "whose words are these?",
    "whether it goes on with the line before": "does it go on with the line before?",
}
ASK = re.compile(r"pai-mind: an ask(?: was given up, and its answer didn't end| was given up at (?P<ms>\d+) ms(?:, without a word yet)?)?: (?P<what>[^,;]+), told ")
REST = "whether they want the rest"
STOOD = re.compile(r"pai-mind: waits for [^:]+: .*\bthe rest (\d+) ms")
LATE = "given up after more than a second, without a word"
BEGUN = re.compile(r"begun at (\d+) ms")
SOON_MS = 1000


def read(lines, asks):
    for line in lines:
        if (stood := STOOD.search(line)):
            asks["stood"].append(int(stood[1]))
        if (hit := ASK.search(line)) and hit["what"] in QUESTIONS:
            begun = BEGUN.search(line)
            late = hit["ms"] and int(hit["ms"]) > SOON_MS
            asks[hit["what"]].append(int(begun[1]) if begun else LATE if late else None)


def verdict(asks):
    soon, none = sum(isinstance(ms, int) and ms <= SOON_MS for ms in asks), asks.count(None)
    if len(asks) < 10:
        return "no verdict, fewer than ten"
    if soon * 10 >= len(asks) * 9:
        return "HELD"
    return "MISSED" if (soon + none) * 10 < len(asks) * 9 else "no verdict, it hangs on those not known"


def verdict_of_the_rest(every, asked):
    if asked < 10 or len(every) < 10:
        return "no verdict, fewer than ten"
    return "HELD" if sum(ms <= SOON_MS for ms in every) * 20 >= len(every) * 19 else "MISSED"


def tell(asks):
    print("| | asked | within 1 s | later | given up after 1 s, no word yet | given up, and not known | the middle of those that began | nine in ten of them | |\n|---|---:|---:|---:|---:|---:|---:|---:|---|")
    for what, name in QUESTIONS.items():
        its = asks[what]
        begun = sorted(ms for ms in its if isinstance(ms, int))
        soon = sum(ms <= SOON_MS for ms in begun)
        at = lambda share: f"{begun[min(len(begun) - 1, int(len(begun) * share))] / 1000:.1f} s" if begun else "–"
        print(f"| {name} | {len(its)} | {soon} | {len(begun) - soon} | {its.count(LATE)} | {its.count(None)} | {at(0.5)} | {at(0.9)} | {'see below' if what == REST else verdict(its)} |")
    every = asks["stood"]
    stood = sorted(ms for ms in every if ms)
    longer = sum(ms > SOON_MS for ms in stood)
    at = lambda share: f"{stood[min(len(stood) - 1, int(len(stood) * share))] / 1000:.1f} s" if stood else "–"
    print("\n| | answers | stood for it | longer than 1 s | the middle of those that stood | nine in ten of them | the longest | |\n|---|---:|---:|---:|---:|---:|---:|---|")
    print(f"| {QUESTIONS[REST]} | {len(every)} | {len(stood)} | {longer} | {at(0.5)} | {at(0.9)} | {at(1)} | {verdict_of_the_rest(every, len(asks[REST]))} |")


def test():
    asks = {what: [] for what in [*QUESTIONS, "stood"]}
    told = "Dec 30 11:22:02.2 lamp pai-mind[1]: pai-mind: an ask"
    read([f"{told}: whose words they are, told 9 bytes, functions 0, lines 2; 280 tokens, 2 in the answer; headers at 700 ms, begun at 1001 ms",
          f"{told} was given up, and its answer didn't end: whose words they are, told 9 bytes, functions 0, lines 2",
          f"{told} was given up at 4100 ms, without a word yet: whose words they are, told 9 bytes, functions 0, lines 2",
          f"{told} was given up at 600 ms, without a word yet: whose words they are, told 9 bytes, functions 0, lines 2",
          f"{told} was given up at 2300 ms: whose words they are, told 9 bytes, functions 0, lines 2, pictures 90 bytes",
          f"{told}: who a line is for, told 9 bytes, functions 0, lines 2; begun at 5 ms", "pai-call: line x, 3 words",
          "pai-mind: waits for 9f-line-1: the talk begun 66 ms, the rest 793 ms, not to be heard 0 ms",
          "pai-mind: waits for 9f-line-2: the talk begun 66 ms, the rest 0 ms, not to be heard 9 ms"], asks)
    assert asks.pop("stood") == [793, 0]
    assert verdict_of_the_rest([0] * 48 + [600] * 9 + [1500] * 3, 12) == "HELD" and verdict_of_the_rest([0] * 56 + [1500] * 4, 12) == "MISSED"
    assert verdict_of_the_rest([0] * 60, 9).startswith("no verdict") and verdict_of_the_rest([0] * 9, 12).startswith("no verdict")
    assert asks["whose words they are"] == [1001, None, LATE, None, LATE] and sum(map(len, asks.values())) == 5
    assert verdict([900] * 9 + [1001]) == "HELD" and verdict([900] * 9 + [None]) == "HELD"
    assert verdict([900] * 8 + [None] * 2).endswith("not known") and verdict([900] * 18 + [LATE] * 12) == "MISSED" and verdict([900] * 8 + [1001] * 2) == "MISSED"
    assert verdict([900] * 7 + [1001, 1001, None]) == "MISSED" and verdict([900] * 9).startswith("no verdict")
    print("ok")


def main(paths):
    asks = {what: [] for what in [*QUESTIONS, "stood"]}
    for path in paths:
        with (gzip.open if path.endswith(".gz") else open)(path, "rt", errors="replace") as lines:
            read(lines, asks)
    tell(asks)


if __name__ == "__main__":
    test() if sys.argv[1:] == ["test"] else main(sys.argv[1:])
