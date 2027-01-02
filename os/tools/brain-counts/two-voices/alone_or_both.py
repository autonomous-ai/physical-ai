#!/usr/bin/env python3
"""The caller goes on right behind the call, somebody else beside them: is a line another's, or another's and the caller's together?

    alone_or_both.py PRINTS.npz LENGTHS.npz                  # needs numpy and scipy; sends nothing, writes nothing, prints numbers only
    alone_or_both.py PRINTS.npz LENGTHS.npz as-the-lamp      # the same rows with what stands in `lately.rs`, learnt on other people

The two files are those of hear-m2's `voices/another.py print` (`another_p.npz`) and `voices/goeson.py` (`another_n.npz`): prints of pieces with
one voice and of mixtures, and how long each print was before it was made 1.

Three ways, on the same rows:
- `today`   the numbers of `pai-same-voice` (`lately.rs`) as they are: "another" where both lines have one and it isn't the same
- `length`  as today, but not known where either print is likelier two voices than one by its length alone
- `both`    as today, but not known where either print is likelier made of both voices than of its own alone: by its length, and by where it lies.
            A mixture lies between the two voices it is made of, and those are known from the lines before

Nothing in it is set by hand but how often a piece has two voices in it, one in four (`ODDS`), as `lately.rs` has how often one more voice comes. All
else is learnt on half of the voices and counted on the other half, for every way to halve them (at most 20).

Bars, fixed before any run on a lamp's sound: `both` is worth building if a caller who goes on beside a voice as loud is "another" in at most
10 in 100, beside one 6 dB softer and alone in at most 2, and 75 in 100 of the real others are still found."""
import collections
import itertools
import json
import math
import pathlib
import random
import re
import sys

import numpy as np
from scipy.optimize import minimize

FREE, ANOTHER, ODDS = 78.4, 0.25, 0.25
EACH = 250
ROWS = (("goes on alone", None, None, False), ("a voice 6 dB softer beside it", None, "m6", False), ("one as loud beside it", None, "m0", False),
        ("one as loud beside the call", "m0", None, False), ("one as loud beside both", "m0", "m0", False), ("REALLY another", None, None, True),
        ("REALLY another, one as loud beside the call", "m0", None, True))


class Sounds:
    def __init__(self, prints, lengths):
        self.whose = np.array([str(voice) for voice in prints["v"]])
        self.one = prints["x"], lengths["x"]
        self.two = {name: (prints[name], lengths[name]) for name in ("m0", "m6")}
        self.of = prints["w0"]
        if not np.array_equal(self.of, prints["w6"]):
            sys.exit("the two loudnesses have to be of the same pairs")
        self.voices = sorted(set(self.whose) - {"-"})
        self.numbers = self.one[0].shape[1]


def learn(sounds, voices):
    """How far voices lie apart and lines round their voice, what a print's length says, and where mixtures lie."""
    prints, lengths = sounds.one
    mine = np.isin(sounds.whose, voices)
    whose, own = sounds.whose[mine], prints[mine]
    same = (whose[:, None] == whose[None]) & ~np.eye(len(own), dtype=bool)
    between = (own @ own.T)[same].mean()
    middle = {voice: own[whose == voice].mean(0) for voice in voices}
    pairs = np.flatnonzero(np.isin(sounds.whose[sounds.of], voices).all(1))
    first, second = (np.array([middle[voice] for voice in sounds.whose[sounds.of[pairs, side]]]) for side in (0, 1))
    shares, round_it = [], []
    for name in ("m0", "m6"):
        mixed = sounds.two[name][0][pairs]
        crossed = (first * second).sum()
        square = np.array([[(first ** 2).sum(), crossed], [crossed, (second ** 2).sum()]])
        share = np.linalg.solve(square, [(first * mixed).sum(), (second * mixed).sum()])
        shares += [share, share[::-1]]
        round_it.append(((mixed - share[0] * first - share[1] * second) ** 2).sum(1).mean())
    long = np.concatenate([lengths[mine], *(sounds.two[name][1][pairs] for name in ("m0", "m6"))]) / 10
    two = np.arange(len(long)) >= len(own)
    weight = np.where(two, ODDS / two.sum(), (1 - ODDS) / (~two).sum())
    line = np.c_[np.ones(len(long)), long]
    says = minimize(lambda at: (weight * np.logaddexp(0, -np.where(two, 1, -1) * (line @ at))).sum(), [0, 0]).x
    return between / sounds.numbers, (1 - between) / sounds.numbers, says, shares, np.mean(round_it) / sounds.numbers


def lamp():
    """What stands in `lately.rs`."""
    rust = (pathlib.Path(__file__).resolve().parents[3] / "crates/same-voice/src/lately.rs").read_text()
    apart, around, two, parts, round_it = (json.loads(re.sub(r"_|,(?=\s*\])", "", re.search(rf"const {name}: [^=]*= ([^;]*);", rust)[1]))
                                           for name in ("APART", "AROUND", "TWO", "PARTS", "ROUND_TWO"))
    return apart, around, np.array(two) * (1, 10), parts, round_it


def grouped(prints, apart, around):
    """As `grouped` in `lately.rs`: the two that gain most go together, as long as one voice fits better than two."""
    numbers = prints.shape[1]
    alike, groups = (prints @ prints.T).astype(float), [[at] for at in range(len(prints))]

    def fits(lines, total):
        wide = around + lines * apart
        spread = (lines - 1) * math.log(around) + math.log(wide)
        return math.lgamma(lines) - 0.5 * FREE * (spread + (lines / around - apart * total / (around * wide)) / numbers)

    while True:
        best = 0, None
        for one, two in itertools.combinations(range(len(groups)), 2):
            total = alike[one, one] + alike[two, two] + 2 * alike[one, two]
            better = (fits(len(groups[one]) + len(groups[two]), total) - fits(len(groups[one]), alike[one, one])
                      - fits(len(groups[two]), alike[two, two]) - math.log(ANOTHER))
            best = max(best, (better, (one, two)), key=lambda found: found[0])
        if best[1] is None:
            return groups
        one, two = best[1]
        groups[one] += groups.pop(two)
        alike[one] += alike[two]
        alike[:, one] += alike[:, two]
        alike = np.delete(np.delete(alike, two, 0), two, 1)


def told(prints, lengths, learnt):
    """What each way says of the last two lines."""
    apart, around, says, shares, round_it = learnt
    groups, (call, line) = grouped(prints, apart, around), (len(prints) - 2, len(prints) - 1)
    callers, others = (next(group for group in groups if at in group) for at in (call, line))
    if callers is others:
        return dict.fromkeys(("today", "length", "both"), "same")
    if min(len(callers), len(others)) < 2:
        return dict.fromkeys(("today", "length", "both"), "not known")
    odds = says[0] + says[1] * lengths / 10
    numbers = prints.shape[1]

    def known(group, but):
        lines = [at for at in group if at != but]
        wide = around + len(lines) * apart
        return prints[lines].sum(0) * apart / wide, apart * around / wide

    def is_both(at, own, other):
        """By how much it is likelier made of both, as a logarithm."""
        (mine, sure), (theirs, as_sure) = known(own, at), known(other, at)

        def likely(middle, wide):
            return -0.5 * FREE * (math.log(wide) + ((prints[at] - middle) ** 2).sum() / wide / numbers)

        mixed = [likely(a * mine + b * theirs, round_it + a * a * sure + b * b * as_sure) for a, b in shares]
        return odds[at] + np.logaddexp.reduce(mixed) - math.log(len(mixed)) - likely(mine, around + sure)

    muddled = max(is_both(call, callers, others), is_both(line, others, callers)) > 0
    return {"today": "another", "length": "not known" if max(odds[call], odds[line]) > 0 else "another",
            "both": "not known" if muddled else "another"}


def count(sounds, voices, learnt, chance, found):
    pieces = {voice: np.flatnonzero(sounds.whose == voice).tolist() for voice in voices}
    mixtures = collections.defaultdict(list)
    for at, (own, other) in enumerate(sounds.whose[sounds.of]):
        if own in voices and other in voices:
            mixtures[own, other].append(at)
    pairs = sorted(pair for pair in mixtures if len(mixtures[pair]) > 1)
    for heard, (name, in_call, in_line, really) in itertools.product((0, 6), ROWS):
        for _ in range(EACH):
            caller, other = chance.choice(pairs)
            both = chance.sample(mixtures[caller, other], 2)
            theirs, others = ([at for at in pieces[voice] if at not in sounds.of[both, side]] for side, voice in enumerate((caller, other)))
            chance.shuffle(theirs)
            chance.shuffle(others)

            def piece(mixed, at, alone):
                prints, lengths = sounds.two[mixed] if mixed else sounds.one
                return (prints[at], lengths[at]) if mixed else (prints[alone], lengths[alone])

            before = [piece(None, 0, at) for at in theirs[2:2 + heard] + others[1:2 + chance.randrange(4)]]
            chance.shuffle(before)
            before += [piece(in_call, both[0], theirs[0]), piece(None, 0, others[0]) if really else piece(in_line, both[1], theirs[1])]
            said = told(np.array([print_ for print_, _ in before]), np.array([length for _, length in before]), learnt)
            for way, what in said.items():
                found[heard, name][way, what] += 1


def main():
    if len(sys.argv) not in (3, 4):
        sys.exit(__doc__)
    sounds, chance = Sounds(np.load(sys.argv[1]), np.load(sys.argv[2])), random.Random(28)
    found = collections.defaultdict(collections.Counter)
    if len(sounds.voices) <= 6:
        halves = [set(half) for half in itertools.combinations(sounds.voices, len(sounds.voices) // 2)]
    else:
        halves = [set(chance.sample(sounds.voices, len(sounds.voices) // 2)) for _ in range(4)]
    for half in halves:
        count(sounds, set(sounds.voices) - half, lamp() if len(sys.argv) == 4 else learn(sounds, sorted(half)), chance, found)
    apart, around, says, shares, round_it = learn(sounds, sounds.voices)
    print(f"learnt on all of them: APART {apart:.6f} AROUND {around:.6f} TWO {[round(float(one), 3) for one in says / (1, 10)]} "
          f"PARTS {[[round(float(one), 3) for one in part] for part in shares]} ROUND_TWO {round_it:.6f}")
    print(f"{len(sounds.voices)} voices, {len(halves)} halvings, {EACH * len(halves)} a row. In 100: another / same, the rest is not known")
    for (heard, name), row in found.items():
        every = row.total() / 3 / 100
        ways = "   ".join(f"{way} {row[way, 'another'] / every:5.1f} /{row[way, 'same'] / every:5.1f}" for way in ("today", "length", "both"))
        print(f"the caller heard {heard} times, {name:44s} {ways}")


if __name__ == "__main__":
    main()
