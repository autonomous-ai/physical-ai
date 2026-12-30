#!/usr/bin/env python3
"""The lamp has asked somebody something, and the next one speaks. Can 1.8 s of a voice carry "that's another than the one I asked" (Builder 4, #13196, 8213778798)?

    another_than_asked.py MODEL.onnx MEETINGS ...      numpy and onnxruntime, about a minute; reads local files, sends nothing, prints numbers only

MODEL: the lamp's (3dspeaker campplus zh_en advanced, 53cab20ba8f2eb2f). MEETINGS: folders with NAME.wav (16 kHz) and, there or in the first one, NAME.tsv: from, to, who, in seconds. Real meetings, one microphone in the room (AMI, CC BY 4.0).
Pieces: 1.8 s out of somebody's turn of 2 s and more in which nobody else speaks, up to 40 a person, each out of another turn. Prints as `two_voices.py` makes them, which is as `pai-same-voice` does.
Asked of each two pieces of one meeting, at most three minutes apart, is what `lately.rs` asks already: do they fit one voice better or two? (`fits`, with its APART, AROUND, FREE and ANOTHER as at `0a09291e2d`, measured for this model: another model needs others; no new number here.) "Another" is: two fit better.
  one line known      the one who was asked has said one line so far, as in `-191` and `-192`
  three lines known   they have been talking with the lamp
Bar, Builder 4's, set before the run: of 100 pairs of two people at least 60 are told apart, of 100 of one person at most 2 are called another.
Beside it: with the bar moved until only 2 in 100 of one person are called another, how many of two people are left, for the pieces as they are. That's the most this print can give, whatever the rule."""
import collections, math, os, random, sys, wave
from concurrent.futures import ProcessPoolExecutor

import numpy as np

if sys.argv[1:2] != [""]:     # two_voices.py wants its model second; the six helpers get this list as it is
    sys.argv.insert(1, "")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from two_voices import printed

APART, AROUND, FREE, ANOTHER, NEAR_S, EACH, PIECE = 0.002_63, 0.002_79, 103.0, 1.0, 180, 40, 28_800


def fits(lines, total, numbers):
    wide = AROUND + lines * APART
    return -0.5 * FREE * ((lines - 1) * math.log(AROUND) + math.log(wide) + (lines / AROUND - APART * total / (AROUND * wide)) / numbers)


def one_voice(known, new):
    """How much better `known` and `new` fit one voice than two; under 0 it's another."""
    both, n, k = known.sum(0), len(new), len(known)
    return math.log(math.factorial(k)) - math.log(math.factorial(k - 1)) + fits(k + 1, float((both + new) @ (both + new)), n) - fits(k, float(both @ both), n) - fits(1, float(new @ new), n) - math.log(ANOTHER)


def pieces(folder, first):
    out = []
    for name in sorted(one[:-4] for one in os.listdir(folder) if one.endswith(".wav")):
        marks = next((os.path.join(at, name + ".tsv") for at in (folder, first) if os.path.exists(os.path.join(at, name + ".tsv"))), None)
        if marks is None:
            continue
        with wave.open(os.path.join(folder, name + ".wav")) as file:
            sound = np.frombuffer(file.readframes(file.getnframes()), "<i2").astype(np.float32) / 32768
        turns = [(float(a), float(b), who) for a, b, who, *_ in (row.rstrip("\n").split("\t") for row in open(marks))]
        r, by = random.Random(name), collections.defaultdict(list)
        for a, b, who in turns:
            if b - a >= 2 and not any(x < b and y > a and other != who for x, y, other in turns):
                by[who].append((a, b))
        for who, its in sorted(by.items()):
            for a, b in sorted(r.sample(its, min(EACH, len(its)))):
                at = int((a + r.random() * (b - a - 1.8)) * 16_000)
                if at + PIECE <= len(sound):
                    out.append((name, who, at / 16_000, sound[at:at + PIECE]))
    return out


def main():
    first = sys.argv[3]
    for folder in sys.argv[3:]:
        some = pieces(folder, first)
        with ProcessPoolExecutor(6) as pool:
            prints = list(pool.map(printed, [one[3] for one in some], chunksize=16))
        prints = [one / np.linalg.norm(one) for one in prints]
        by = collections.defaultdict(list)
        for (name, who, at, _), one in zip(some, prints):
            by[name].append((at, who, one))
        print(f"\n{os.path.basename(folder.rstrip('/'))}: {len(some)} pieces, {len({one[:2] for one in some})} voices in {len(by)} meetings")
        print("| the one who was asked has said | pairs, one person · two | one person called another | **two people told apart** | with 2 in 100 of one person wrong: told apart |\n|---|---:|---:|---:|---:|")
        for lines in (1, 3):
            same, other = [], []
            for its in by.values():
                for n, (at, who, new) in enumerate(its):
                    for asked in sorted({one[1] for one in its}):
                        known = sorted((abs(one[0] - at), k) for k, one in enumerate(its) if one[1] == asked and k != n and abs(one[0] - at) <= NEAR_S)[:lines]
                        if len(known) == lines:
                            (same if asked == who else other).append(one_voice(np.stack([its[k][2] for _, k in known]), new))
            same, other = np.array(same), np.array(other)
            bar = np.quantile(same, 0.02)
            print(f"| {lines} line{'s' * (lines > 1)} | {len(same)} · {len(other)} | {100 * (same < 0).mean():.1f} of 100 | **{100 * (other < 0).mean():.0f} of 100** | {100 * (other < bar).mean():.0f} of 100 |", flush=True)


if __name__ == "__main__":
    main() if len(sys.argv) > 3 else sys.exit(__doc__)
