#!/usr/bin/env python3
"""A line has no word by its first pause and goes on before that was told: is it a noise, or somebody who first coughed?

    python3 -B -I then_they_speak.py [--from HH:MM] [--to HH:MM] RUN...

RUN as in `noises.py`. No model; counts and times, no word of anybody's.

Told or not, an answer waits today for such a line until its next pause. If "no word so far" were said of it as soon as it is read, some 0.3 s
after the pause and though it has gone on, the answer would begin. Right where the line never gets a word. Where it does, the lamp would begin
to speak and somebody would speak too, until their first word is heard: `overlap`, from 0.3 s after the pause to that word.

The bar, written before the run: built only if at least 9 of 10 of these lines never get a word. Else somebody would be talked into one time in
ten, and that is worse than a wait."""
import argparse, datetime, importlib.util, os

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("noises", os.path.join(HERE, "noises.py"))
N = importlib.util.module_from_spec(spec)
spec.loader.exec_module(N)
READ_MS = 300


def sort(steps, words):
    """Of a line that went on from a pause with no word heard and none told: the pause, and its first word if one came; None for any other."""
    for (at, state, worded, _), (after, then, _, _) in zip(steps, steps[1:]):
        if worded is not None or state == "goes_on":
            return None
        if state == "pausing" and then == "resumed":
            first = next((when for when, _, known, _ in steps if when >= after and known), None)
            return at, first, words
    return None


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, N.V.ZONE).strftime("%H:%M")
    steps, worded = N.lines([row for run in args.runs for row in N.V.rows(run) if args.begins <= clock(row[0]) < args.ends])
    some = [found for line, (_, words) in worded.items() if (found := sort(steps.get(line, []), words))]
    none = [one for one in some if not one[2]]
    print(f"{len(worded)} lines over; {len(some)} went on from their first pause with no word heard by then, and nobody told")
    if not some:
        return
    print(f"never a word in the end: {len(none)} of {len(some)}, bar 9 of 10: {'held' if len(none) * 10 >= 9 * len(some) else 'MISSED'}")
    overlap = [max(first - at - READ_MS, 0) for at, first, words in some if words and first]
    if overlap:
        print(f"the others would be talked into, until their first word is heard: the middle {N.middle(overlap):.0f} ms, nine in ten {N.middle(overlap, 0.9):.0f}; at once heard, so no overlap: {sum(ms == 0 for ms in overlap)} of {len(overlap)}")


if __name__ == "__main__":
    main()
