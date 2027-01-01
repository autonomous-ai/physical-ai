#!/usr/bin/env python3
"""Who speaks up over the lamp's voice loses their first words: their line opens late and is read from 0.3 s before that. Read from where speech began in `mic2/over_voice` (#13392, 8272506724), are they there, and how much of the lamp's own
voice comes along? Of what the example `first_words` prints; numbers alone.

    first_words MIC.raw PLAYED.raw SILERO.onnx > ONE.tsv         # os/crates/hear/examples/first_words.rs says what it wants
    python3 -B -I first_words.py ONE.tsv ONE.said ...            # .said: a row for each sentence, `from<TAB>to`, ms from the recording's beginning, of the words and not of the file where that is known
    python3 -B -I first_words.py --test

Three ways: today · `back`, read from where speech began · `either`, and a line begins by either sound (8272570972, 1).
Of each sentence that began while the lamp sounded, or up to 1 s behind that: the lines that overlap it. Its beginning is kept where the first one's sound begins at most 0.1 s behind the sentence; it's in one piece with one line.
Bars, set on 1 January before any run on a lamp's sound. `back`: kept in at least 9 of 10 that have a line, and in at most 1 of 10 over 0.5 s of sound before the sentence, which is the lamp's alone.
`either`, over `back`: more sentences with a line · those in one piece no fewer · lines at no sentence at most half as many again, and one more where there are fewer than four. Under 20 sentences with a line: NOT COUNTED."""
import statistics, sys

LATE, LAMPS = 100, 500
WAYS = ("today", "back", "either")


def count(lines, lamp, said):
    """Of one way: of each sentence None, or (its line's beginning from the sentence's, how many lines); and how long each line at no sentence is."""
    rows = []
    for since, until in said:
        if any(since - 1_000 <= at <= since + 1_000 for at in lamp):
            its = [(a, b) for a, b in lines if b > since and a < until]
            rows.append((its[0][0] - since, len(its)) if its else None)
    return rows, [b - a for a, b in lines if not any(b > since and a < until for since, until in said)]


def report(ways, out=print):
    out(f"sentences begun beside the lamp's voice: {len(ways['today'][0])}\n")
    out("| | with a line | beginning kept | over 0.5 s before the sentence | in one piece | lines at no sentence | seconds of these |\n|---|---:|---:|---:|---:|---:|---:|")
    sums = {}
    for name in WAYS:
        rows, alone = ways[name]
        some = [row for row in rows if row is not None]
        sums[name] = (len(some), sum(row[0] <= LATE for row in some), sum(row[0] < -LAMPS for row in some), sum(row[1] == 1 for row in some), len(alone))
        out(f"| {name} | " + " | ".join(map(str, sums[name])) + f" | {sum(alone) / 1000:.0f} |")
    some, kept, before, whole, alone = sums["back"]
    if some < 20:
        return out(f"\n{some} sentences with a line: NOT COUNTED")
    back = 10 * kept >= 9 * some and 10 * before <= some
    more = sums["either"]
    either = more[0] > some and more[3] >= whole and more[4] <= max(1.5 * alone, alone + 1)
    out(f"\n**back {'HELD' if back else 'MISSED'} · either {'HELD' if either else 'MISSED'}**")


def read(tsv, said):
    rows = [row.split("\t") for row in open(tsv).read().splitlines() if row]
    lamp = [int(row[1]) for row in rows if row[0] == "lamp"]
    said = [tuple(int(float(x)) for x in row.split("\t")[:2]) for row in open(said).read().splitlines() if row.strip()]
    return {name: count([tuple(map(int, row[1:3])) for row in rows if row[0] == name], lamp, said) for name in WAYS}


def test():
    rows, alone = count([(1_900, 2_800), (3_000, 4_000), (9_000, 9_500), (12_500, 14_000)], list(range(0, 15_000, 1_000)), [(2_000, 4_000), (6_000, 7_000), (12_000, 14_000), (30_000, 31_000)])
    assert rows == [(-100, 2), None, (500, 1)] and alone == [500], (rows, alone)
    good, late, none = (-100, 1), (600, 1), None
    for today, back, either, wanted in (([late] * 30 + [none] * 10, [good] * 30 + [none] * 10, [good] * 36 + [none] * 4, "**back HELD · either HELD**"), ([late] * 30, [late] * 30, [good] * 30, "**back MISSED · either MISSED**"),
                                        ([late] * 30 + [none] * 10, [good] * 30 + [none] * 10, [(-100, 2)] * 36 + [none] * 4, "**back HELD · either MISSED**"), ([good] * 10, [good] * 10, [good] * 10, "10 sentences with a line: NOT COUNTED")):
        told = []
        report({"today": (today, []), "back": (back, []), "either": (either, [700])}, told.append)
        assert told[-1].strip() == wanted, told
    print("all as it should be")


if __name__ == "__main__":
    args = sys.argv[1:]
    if args == ["--test"]:
        test()
    elif args and len(args) % 2 == 0:
        parts = [read(*pair) for pair in zip(args[::2], args[1::2])]
        report({name: ([row for part in parts for row in part[name][0]], [one for part in parts for one in part[name][1]]) for name in WAYS})
    else:
        sys.exit(__doc__)
