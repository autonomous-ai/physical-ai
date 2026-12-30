#!/usr/bin/env python3
"""A question among many voices that talk on for a minute: how long does its line stay open, by the older speech detector alone and with Silero beside it (PM and laptop team, #13196, 8212899751, 8213050599)?

    DATA=... python3 among_many.py LINES_OF SILERO.onnx [OVER]      under a minute, six at a time; OVER: the question so many dB over the room, 20 if not said

LINES_OF: `pai-hear`'s example at `08b880709f`. DATA as `make.py`. The three ears are those of `cut_in_the_middle.py`: older (as `8aaa132eab`), both (as `bdf4432363`), half (begins by the older one, goes on by both).
Each case is 70 s of our room's noise with N others who read on without an end, each somebody else, and from second 8 a question of up to 4 s, OVER dB over the room; the others UNDER dB below it, all of them together. 12 cases a row.
Told: how long after the question's last word its line is over (a line that's still open when the sound ends counts as 58 s), and how long all lines of the row are open.
Set before the run: the older ear holds the line at least twice as long, in the middle, as both, in more than half of the rows where the question is heard and the others are 6 or 10 dB below: then the second detector alone can explain what was seen at noon. Under a quarter longer, and it can't.
At 14:15 on 30 December this had been run with 20 alone, where the two are nearly alike, and it left out the lines that never ended: both hid what Hear 2 found. With 34, others at 24 and 28, it's Hear 2's case (`words-right/many_voices.py`).
Limits: a line ends here after 0.6 s of quiet, with no judge of the turn's end and no reader; on a lamp the judge ends some earlier and no other thing ends any later."""
import collections, glob, os, random, statistics, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import numpy as np, soundfile as sf

TOOL, SILERO = sys.argv[1:3]
OVER = int(sys.argv[3]) if len(sys.argv) > 3 else 20
DATA, CASES, LONG, AT = os.environ["DATA"], 12, 70, 8
EARS = {"older": (), "both": (SILERO, "0.05"), "half": (SILERO, "0")}
room = np.load(os.path.join(DATA, "sounds-ears/twenty/noise.npy")).astype(float)
who = collections.defaultdict(list)
for file in sorted(glob.glob(os.path.join(DATA, "stop-train/data/LibriSpeech/dev-clean/*/*/*.flac"))):
    who[file.split("/")[-3]].append(file)
hold = tempfile.TemporaryDirectory()


def loud(x):
    p = np.array([np.mean(x[i:i + 320] ** 2) for i in range(0, len(x) - 319, 320)])
    return np.sqrt(p[p >= np.median(p)].mean() + 1e-20)


def one(job):
    many, under, case = job
    r = random.Random(f"{many}-{under}-{case}")
    people = r.sample(sorted(who), many + 1)
    n = LONG * 16_000
    others = np.zeros(n)
    for person in people[1:]:
        said = np.zeros(0)
        files = r.sample(who[person], len(who[person]))
        while len(said) < n + 16_000 * 8:
            said = np.r_[said, sf.read(files.pop())[0]]
            files = files or r.sample(who[person], len(who[person]))
        begin = r.randrange(16_000 * 8)
        x = said[begin:begin + n]
        others += x / loud(x)
    asks = sf.read(r.choice([f for f in who[people[0]] if sf.info(f).duration > 4]))[0][:4 * 16_000]
    p = np.array([np.sqrt(np.mean(asks[i:i + 160] ** 2)) for i in range(0, len(asks) - 159, 160)])
    asks = asks[:(np.nonzero(p > p.max() * .1)[0][-1] + 1) * 160]
    quiet, own = np.take(room, np.arange(s := r.randrange(len(room)), s + n), mode="wrap"), np.sqrt(np.mean(room ** 2))
    y = quiet + others / loud(others) * own * 10 ** ((OVER - under) / 20)
    y[AT * 16_000:AT * 16_000 + len(asks)] += asks / loud(asks) * own * 10 ** (OVER / 20)
    path = os.path.join(hold.name, f"{many}-{under}-{case}")
    (np.clip(y, -1, 1) * 32767).astype("<i2").tofile(path + ".raw"), open(path + ".own", "w").write("no\n" * (n // 320 + 5))
    end, got = AT * 1000 + len(asks) / 16, {}
    for ear, args in EARS.items():
        lines = [tuple(map(int, row.split())) for row in subprocess.run([TOOL, path + ".raw", path + ".own", *args], capture_output=True, text=True, check=True).stdout.splitlines()]
        its = [line for line in lines if line[0] < end and line[1] > AT * 1000 + 300]
        # `lines_of` tells no line that's still open as the sound ends: it held the question to there.
        got[ear] = (max(0, its[-1][2] - end) / 1000 if its else LONG - end / 1000, [(line[2] - line[0]) / 1000 for line in lines])
    os.remove(path + ".raw"), os.remove(path + ".own")
    return many, under, got


jobs = [(many, under, case) for many in (4, 8, 16) for under in (6, 10) for case in range(CASES)]
with ThreadPoolExecutor(6) as pool:
    found = list(pool.map(one, jobs))
print("| others, together | after the last word its line is over, the middle, s: " + " | ".join(EARS) + " | over 10 s: " + " | ".join(EARS) + " | all lines, the middle, s: " + " | ".join(EARS) + " |\n|---|" + "---:|" * 9)
for many, under in dict.fromkeys(job[:2] for job in jobs):
    its = [got for m, u, got in found if (m, u) == (many, under)]
    after = {ear: [got[ear][0] for got in its if got[ear][0] is not None] for ear in EARS}
    lines = {ear: [one for got in its for one in got[ear][1]] for ear in EARS}
    mid = lambda some: f"{statistics.median(some):.1f}" if some else "none"
    print(f"| {many}, {under} dB under | " + " | ".join(mid(after[ear]) for ear in EARS) + " | " + " | ".join(f"{sum(a > 10 for a in after[ear])} of {len(after[ear])}" for ear in EARS) + " | " + " | ".join(mid(lines[ear]) for ear in EARS) + " |")
