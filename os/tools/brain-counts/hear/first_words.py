#!/usr/bin/env python3
"""Who speaks up over the lamp's voice loses their first words: their line opens late and is read from 0.3 s before that. Read from where speech began in `mic2/over_voice` (#13392, 8272506724), are they there, and how much of the lamp's own
voice comes along? Of what the example `first_words` prints; numbers alone.

    first_words MIC.raw PLAYED.raw SILERO.onnx > ONE.tsv         # os/crates/hear/examples/first_words.rs says what it wants
    python3 -B -I first_words.py ONE.tsv ONE.said ...            # .said: a row for each sentence, `from<TAB>to`, ms from the recording's beginning, of the words and not of the file where that is known
    python3 -B -I first_words.py --test

Of each sentence that began while the lamp sounded, or up to 1 s behind that: the first line that overlaps it. Its beginning is kept where the line's sound begins at most 0.1 s behind the sentence.
Bars, set on 1 January before any run: kept in at least 9 of 10 that have a line · in at most 1 of 10 over 0.5 s of sound before the sentence, which is the lamp's alone. Lines begun on the lamp's voice are as many either way, by
the way it's built; how far those reach back stands beside it. Under 20 sentences with a line: NOT COUNTED."""
import statistics, sys

LATE, LAMPS = 100, 500


def count(lines, lamp, said):
    rows, taken = [], set()
    for since, until in said:
        if not any(since - 1_000 <= at <= since + 1_000 for at in lamp):
            continue
        n = next((n for n, (today, so, end) in enumerate(lines) if end > since and today < until and n not in taken), None)
        if n is None:
            rows.append(None)
            continue
        taken.add(n)
        rows.append((lines[n][0] - since, lines[n][1] - since))
    alone = [today - so for n, (today, so, end) in enumerate(lines) if not any(end > since and so < until for since, until in said)]
    return rows, alone


def report(rows, alone, out=print):
    some = [row for row in rows if row is not None]
    out(f"sentences begun beside the lamp's voice: {len(rows)}, with a line {len(some)}; lines at no sentence: {len(alone)}, reaching back further by {statistics.median(alone) / 1000 if alone else 0:.1f} s in the middle\n")
    out("| the line's sound begins | beginning kept | over 0.5 s before the sentence | middle, s from its beginning |\n|---|---:|---:|---:|")
    for name, k in (("today", 0), ("from where speech began", 1)):
        its = [row[k] for row in some]
        out(f"| {name} | {sum(ms <= LATE for ms in its)} | {sum(ms < -LAMPS for ms in its)} | " + (f"{statistics.median(its) / 1000:+.2f}" if its else "-") + " |")
    if len(some) < 20:
        return out(f"\n{len(some)} sentences with a line: NOT COUNTED")
    kept, before = sum(row[1] <= LATE for row in some), sum(row[1] < -LAMPS for row in some)
    held = 10 * kept >= 9 * len(some) and 10 * before <= len(some)
    out(f"\n**{'HELD' if held else 'MISSED'}:** kept {kept} of {len(some)} (9 of 10) · the lamp alone before it {before} (1 of 10)")


def read(tsv, said):
    rows = [row.split("\t") for row in open(tsv).read().splitlines() if row]
    lines = [tuple(map(int, row[1:4])) for row in rows if row[0] == "line"]
    return count(lines, [int(row[1]) for row in rows if row[0] == "lamp"], [tuple(int(float(x)) for x in row.split("\t")[:2]) for row in open(said).read().splitlines() if row.strip()])


def test():
    lines = [(2_600, 1_900, 4_000), (9_000, 9_000, 9_500), (12_500, 10_000, 14_000)]
    rows, alone = count(lines, list(range(0, 15_000, 1_000)), [(2_000, 4_000), (6_000, 7_000), (12_000, 14_000), (30_000, 31_000)])
    assert rows == [(600, -100), None, (500, -2_000)] and alone == [0], (rows, alone)
    for some, wanted in (([(600, -100)] * 30, "**HELD"), ([(600, -100)] * 20 + [(0, -900)] * 5, "**MISSED"), ([(600, 300)] * 30, "**MISSED"), ([(600, -100)] * 10 + [None] * 30, "10 sentences")):
        told = []
        report(some, [], told.append)
        assert told[-1].strip().startswith(wanted), told
    print("all as it should be")


if __name__ == "__main__":
    args = sys.argv[1:]
    if args == ["--test"]:
        test()
    elif args and len(args) % 2 == 0:
        parts = [read(*pair) for pair in zip(args[::2], args[1::2])]
        report([row for rows, _ in parts for row in rows], [one for _, alone in parts for one in alone])
    else:
        sys.exit(__doc__)
