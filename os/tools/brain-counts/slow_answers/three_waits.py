#!/usr/bin/env python3
"""The three questions somebody waits for, asked of the queue of the thinking's model: how soon is their first word there? No model, no word of anybody's.

    three_waits.py JOURNAL [JOURNAL …]      `pai-mind`'s journal, .txt or .txt.gz; all of one build, taken together
    three_waits.py test

Bar (Mood 2, #13196, 30 Dec): nine in ten within 1 s, then that question stays where it is and its commit isn't laid.
One that was given up has no first word in the journal, nor how long it had waited. Those are the ones that came too late as often as not, so
they aren't left out in silence: HELD wants nine in ten with every one of them counted as late, MISSED means under nine in ten even with every
one counted as in time. Between the two, or with fewer than ten asked: no verdict."""
import gzip
import re
import sys

QUESTIONS = {
    "whether they want the rest": "do they want the rest?",
    "whose words they are": "whose words are these?",
    "whether it goes on with the line before": "does it go on with the line before?",
}
ASK = re.compile(r"pai-mind: an ask(?: was given up, and its answer didn't end)?: ([^,;]+), told ")
BEGUN = re.compile(r"begun at (\d+) ms")
SOON_MS = 1000


def read(lines, asks):
    for line in lines:
        if (hit := ASK.search(line)) and hit[1] in QUESTIONS:
            begun = BEGUN.search(line)
            asks[hit[1]].append(int(begun[1]) if begun else None)


def verdict(asks):
    soon, none = sum(ms is not None and ms <= SOON_MS for ms in asks), asks.count(None)
    if len(asks) < 10:
        return "no verdict, fewer than ten"
    if soon * 10 >= len(asks) * 9:
        return "HELD"
    return "MISSED" if (soon + none) * 10 < len(asks) * 9 else "no verdict, it hangs on those given up"


def tell(asks):
    print("| | asked | within 1 s | later | given up before a word | the middle | nine in ten | |\n|---|---:|---:|---:|---:|---:|---:|---|")
    for what, name in QUESTIONS.items():
        its = asks[what]
        begun = sorted(ms for ms in its if ms is not None)
        soon = sum(ms <= SOON_MS for ms in begun)
        at = lambda share: f"{begun[min(len(begun) - 1, int(len(begun) * share))] / 1000:.1f} s" if begun else "–"
        print(f"| {name} | {len(its)} | {soon} | {len(begun) - soon} | {its.count(None)} | {at(0.5)} | {at(0.9)} | {verdict(its)} |")


def test():
    asks = {what: [] for what in QUESTIONS}
    told = "Dec 30 11:22:02.2 lamp pai-mind[1]: pai-mind: an ask"
    read([f"{told}: whose words they are, told 9 bytes, functions 0, lines 2; 280 tokens, 2 in the answer; headers at 700 ms, begun at 1001 ms",
          f"{told} was given up, and its answer didn't end: whose words they are, told 9 bytes, functions 0, lines 2",
          f"{told}: who a line is for, told 9 bytes, functions 0, lines 2; begun at 5 ms", "pai-call: line x, 3 words"], asks)
    assert asks["whose words they are"] == [1001, None] and sum(map(len, asks.values())) == 2
    assert verdict([900] * 9 + [1001]) == "HELD" and verdict([900] * 9 + [None]) == "HELD"
    assert verdict([900] * 8 + [None] * 2).endswith("given up") and verdict([900] * 8 + [1001] * 2) == "MISSED"
    assert verdict([900] * 7 + [1001, 1001, None]) == "MISSED" and verdict([900] * 9).startswith("no verdict")
    print("ok")


def main(paths):
    asks = {what: [] for what in QUESTIONS}
    for path in paths:
        with (gzip.open if path.endswith(".gz") else open)(path, "rt", errors="replace") as lines:
            read(lines, asks)
    tell(asks)


if __name__ == "__main__":
    test() if sys.argv[1:] == ["test"] else main(sys.argv[1:])
