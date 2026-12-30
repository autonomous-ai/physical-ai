#!/usr/bin/env python3
"""First repeat after 10, 15 or 20 seconds (#13196, 8212853632).

PM only: python3 -B first_repeat.py --run (same settings as read_twice.py).
Offline: python3 -B first_repeat.py --test

One greeting, then 18 independent pairs, in all six orders to spread load
changes. No other traffic from this probe in the gap. Wall wait is at least
270 s plus the 37 calls. Each page is synthetic and sent twice, with only the
last question changed. No picture. Max five output tokens. Stop on any failure.

The test is Backend's first content under 700 ms (#12192, 8212275339).
A fast first send is a control for how often that can happen without reuse.
Time alone cannot establish a cache hit. Report usage separately if available.
"""
import argparse
import http.client
import itertools
import random
import statistics
import time
from collections import defaultdict
from functools import partial

from read_twice import LONG, QUESTION, call, page

GAPS = (10, 15, 20)
LIMIT_MS = 700


def run(ask, sleep=time.sleep, now=time.monotonic, dice=None):
    dice = dice or random.Random()
    pairs = defaultdict(list)
    ask("You answer briefly.", "Good morning! Is a cup a container? Answer yes or no.")
    gaps = itertools.chain.from_iterable(itertools.permutations(GAPS))
    for n, gap in enumerate(gaps):
        system = f"{n}. " + page(dice, LONG)
        first = ask(system, QUESTION)
        end = now()
        sleep(gap)
        elapsed = now() - end
        if not gap <= elapsed < gap + 1:
            raise ValueError("missed gap")
        repeat = ask(system, "Once more: " + QUESTION)
        pairs[gap].append((elapsed, first, repeat))
    return pairs


def tell(pairs):
    print("| gap s | actual idle s | fresh <700 ms | repeat <700 ms | slow to fast | median ms fresh / repeat | median input tokens | ≥half cached / reported repeats |")
    print("|---|---|---|---|---|---|---|---|")
    for gap in GAPS:
        rows = pairs[gap]
        waits, fresh, repeated = zip(*rows)
        fast = sum(r[0] < LIMIT_MS for r in fresh)
        again = sum(r[0] < LIMIT_MS for r in repeated)
        crossed = sum(b[0] < LIMIT_MS <= a[0] for _, a, b in rows)
        usage = [r[1] for r in repeated if r[1]]
        cache = [r[2] / r[1] for r in repeated if r[1] and r[2] is not None]
        tokens = f"{statistics.median(usage):.0f} ({len(usage)}/6)" if usage else "unknown"
        known = f"{sum(f >= 0.5 for f in cache)}/{len(cache)}" if cache else "unknown"
        ms = " / ".join(f"{statistics.median(r[0] for r in group):.0f}" for group in (fresh, repeated))
        print(f"| {gap} | {min(waits):.3f}–{max(waits):.3f} | {fast}/6 | {again}/6 | {crossed}/6 | {ms} | {tokens} | {known} |")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--test", action="store_true")
    mode.add_argument("--run", action="store_true")
    if parser.parse_args().test:
        import unittest
        suite = unittest.defaultTestLoader.loadTestsFromName("test_first_repeat")
        return 0 if unittest.TextTestRunner().run(suite).wasSuccessful() else 1
    try:
        tell(run(partial(call, yes_or_no=True)))
    except (OSError, ValueError, KeyError, http.client.HTTPException) as error:
        print(f"Stopped at {type(error).__name__}. Incomplete run, no verdict.")
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
