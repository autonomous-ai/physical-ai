#!/usr/bin/env python3
"""Does the lamp's voice go up or down where it should? Its ten answers of `feeling10` beside the same words said plainly. No model and no ear.

    python3 -B -I felt_or_plain.py level FELT                 first, over the ten cut answers alone: do they differ in loudness at all?
    python3 -B -I felt_or_plain.py judge FELT PLAIN AGAIN      ten marks, lively, quiet or ?, without the list's own word beside them
    python3 -B -I felt_or_plain.py score FELT PLAIN AGAIN      the same held against `want`
    python3 -B -I felt_or_plain.py control FOLDER             the rule tried on people (below)

FELT is what `own_sound.py RUN FOLDER feeling` cut. PLAIN and AGAIN are the same ten names, the same words in the same voice without anything in square brackets, said twice: what differs between those two is chance.

**The rule, set before any of the ten was measured.** Of what was said, without its pauses, the mean loudness L in dB and the time T: `2 * (L - L plain) - 6 * log2(T / T plain)`. Above 1 it's lively, below 0 quiet. It has to be so
against both plain ones, and by more than those two differ from each other. Else it's `?`, and that's no yes.
**Where it comes from:** 60 people who act one sentence plainly, happily and sadly (CREMA-D, "IEO", the strong ones; Open Database License). Set on the 30 with odd numbers, where 240 rules were tried; then tried once on the other 30: happy was
lively in 27, sad was quiet in 29, one sad one was called lively. Pitch adds nothing there. Without loudness it's 23 of 30 at best, so **it lives by loudness**: a service that levels that out leaves it nothing to go by. Hence `level`:
less than 3 dB between the loudest and the softest of the ten, and it judges nothing.
**What a yes says:** that the voice goes up for glad and amused and down for gentle and calm. Not that somebody would name the feeling. The sound stays on the Mac that has it; what's printed is numbers."""
import argparse, array, json, math, sys, wave
from concurrent.futures import ProcessPoolExecutor
from operator import mul
from pathlib import Path

HERE = Path(__file__).resolve().parent
RATE, HOP, SPAN = 8_000, 80, 320            # 10 ms steps, 40 ms at a time
UNDER_DB = 30                               # how far under its loudest speech counts as said
LIVELY, QUIET, APART_DB = 1, 0, 3
WAYS = {"glad": "lively", "amused": "lively", "gentle": "quiet", "calm": "quiet"}


def samples(path):
    with wave.open(str(path)) as file:
        assert file.getsampwidth() == 2 and file.getnchannels() == 1 and file.getframerate() % RATE == 0, f"{path}: 16 bit, one channel, a multiple of 8 kHz"
        by, pcm = file.getframerate() // RATE, array.array("h", file.readframes(file.getnframes()))
    if sys.byteorder == "big":
        pcm.byteswap()
    return [sum(pcm[at:at + by]) / by for at in range(0, len(pcm) - by + 1, by)]


def of(path):
    """How loud what is said is, in dB, and how long it takes without its pauses, in seconds; none where nothing is said."""
    pcm = samples(path)
    levels = [10 * math.log10(sum(map(mul, part, part)) / SPAN + 1e-9) for part in (pcm[at:at + SPAN] for at in range(0, len(pcm) - SPAN + 1, HOP))]
    if not levels or max(levels) < 0:
        return None
    top = sorted(levels)[int(len(levels) * 0.95)]
    said = [level for level in levels if level > top - UNDER_DB]
    return sum(said) / len(said), len(said) * HOP / RATE


def differs(one, plain):
    return 2 * (one[0] - plain[0]) - 6 * math.log2(one[1] / plain[1])


def way(felt, plain, again):
    if None in (felt, plain, again):
        return "?"
    by, chance = (differs(felt, plain), differs(felt, again)), abs(differs(plain, again))
    if min(by) > max(LIVELY, chance):
        return "lively"
    if max(by) < min(QUIET, -chance):
        return "quiet"
    return "?"


def measured(folder, names):
    paths = [folder / f"{name}.wav" for name in names]
    with ProcessPoolExecutor(4) as pool:
        found = iter(pool.map(of, [path for path in paths if path.exists()]))
        return [next(found) if path.exists() else None for path in paths]


def apart(felt):
    levels = [one[0] for one in felt if one]
    return max(levels) - min(levels) if len(levels) > 1 else 0


def control(folder):
    """CREMA-D's `1001_IEO_NEU_XX.wav` and the like, one plain take each, so there is no chance to go by."""
    for word, wanted in (("HAP_HI", "lively"), ("SAD_HI", "quiet")):
        people = range(1002, 1061, 2)
        felt, plain = (measured(folder, [f"{who}_IEO_{what}" for who in people]) for what in (word, "NEU_XX"))
        ways = [way(one, other, other) for one, other in zip(felt, plain)]
        print(f"{word}: {wanted} in {ways.count(wanted)} of {len(ways)}, the other way in {len(ways) - ways.count(wanted) - ways.count('?')}, ? {ways.count('?')}")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("what", choices=("level", "judge", "score", "control"))
    asks.add_argument("folders", type=Path, nargs="+")
    args = asks.parse_args()
    if len(args.folders) != (1 if args.what in ("level", "control") else 3):
        asks.error("level and control want one folder, judge and score three: FELT PLAIN AGAIN")
    if len({folder.resolve() for folder in args.folders}) != len(args.folders):
        asks.error("the same folder twice: the two plain ones have to be two takes")
    if args.what == "control":
        return control(args.folders[0])
    cases = json.loads((HERE / "feeling10.json").read_text())
    names = [case["id"] for case in cases]
    # One take under two names leaves nothing to chance, and then most of the ten go one way or the other by nothing at all.
    for name in names if len(args.folders) == 3 else ():
        plain_ones = [folder / f"{name}.wav" for folder in args.folders[1:]]
        if all(path.exists() for path in plain_ones) and len({path.read_bytes() for path in plain_ones}) == 1:
            asks.error(f"{name}: the two plain ones are one take, copied")
    felt, *plain = (measured(folder, names) for folder in args.folders)
    db, enough = apart(felt), len([one for one in felt if one]) == len(names)
    print(f"{sum(one is not None for one in felt)} of {len(names)} measured; {db:.1f} dB between the loudest and the softest: " + ("they differ, it can judge" if enough and db >= APART_DB else "it judges nothing"))
    if args.what == "level" or db < APART_DB:
        return
    ways = [way(*three) for three in zip(felt, *plain)]
    if args.what == "judge":
        for name, its in zip(names, ways):
            print(name, its)
        return
    right = [WAYS[case["want"]] == its for case, its in zip(cases, ways)]
    for case, its, yes in zip(cases, ways, right):
        print(case["id"], case["want"], its, "yes" if yes else "?" if its == "?" else "no")
    print(f"goes the way it should: {sum(right)} of {len(right)}; not to be judged {ways.count('?')}")


if __name__ == "__main__":
    main()
