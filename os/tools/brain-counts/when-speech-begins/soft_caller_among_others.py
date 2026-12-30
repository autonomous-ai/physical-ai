#!/usr/bin/env python3
"""Both detectors only behind a call among others (Hear 2, #13196, 8213469589): what does a *soft* caller from across a room pay?

    DATA=... python3 soft_caller_among_others.py LINES_OF_NOW LINES_OF_TRIAL SILERO.onnx      about a minute, six at a time

LINES_OF_NOW: `pai-hear`'s example at `08b880709f`, for today's ear (the older detector alone) and the half everywhere. LINES_OF_TRIAL: the one at `114361a98a`, for the new way.
Voices: people reading (LibriSpeech, dev-clean, 40 readers), our room's own noise. Somebody else has talked for three seconds; then a sentence of 4 to 9 s through a measured room, 2 m and more away, so many dB over the room. Its first 0.6 s stand for the
lamp's name and the ear knows of it 0.6 s later: always, so the way is switched on as often as it ever could be.
  they talk on   one other, or four, as loud as the caller, to the end
  they stop      four others, 14 dB over the room, who stop 0.2 s before the call: the line's still open, and the room is quiet from then on
A line ends here after 0.6 s of quiet with nobody to say "not yet", so today's ear ends most of these sentences at some pause as well. So counted is, of the calls where the way *was* switched on and today's ear ended no line in the middle: how often the new way does,
from 1.2 s behind the call's beginning to 0.3 s before its last word. And over within 5 s of the last word, of all switched on.
Set before the run: at most 1 in 20 of those, in every row. *Said openly: a first look with 100 a row and no such denominator came before this one; the bar is the same.* Else the soft voice pays here too, and it's said how much."""
import collections, glob, os, random, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import numpy as np, soundfile as sf
from scipy.signal import fftconvolve

NOW, TRIAL, SILERO = sys.argv[1:4]
DATA, EACH, LEAD, KNOWN = os.environ["DATA"], 300, 3, 1_200
WAYS = ("older", "half", "named")
ROWS = [("four talk on, as loud", 4, 0, 10, False), ("one talks on, as loud", 1, 0, 10, False), ("four stop, the caller 10 dB over the room", 4, -4, 10, True), ("four stop, 5 dB", 4, -9, 5, True)]
room = np.load(os.path.join(DATA, "sounds-ears/twenty/noise.npy")).astype(float)
own = np.sqrt(np.mean(room ** 2))
with np.load(os.path.join(DATA, "stop-train/rooms/rirs.npz")) as rooms:
    far = [i for i in np.where(rooms["distance"] >= 2)[0]][:80]
    rirs, long = rooms["rir"], rooms["length"]
    FAR = [rirs[i][:int(long[i])] for i in far]
who = collections.defaultdict(list)
for file in sorted(glob.glob(os.path.join(DATA, "stop-train/data/LibriSpeech/dev-clean/*/*/*.flac"))):
    who[file.split("/")[-3]].append(file)
sentences = [file for person in sorted(who) for file in who[person] if 4 <= sf.info(file).duration <= 9]
hold = tempfile.TemporaryDirectory()


def loud(x):
    p = np.array([np.mean(x[i:i + 320] ** 2) for i in range(0, len(x) - 319, 320)])
    return np.sqrt(p[p >= np.median(p)].mean() + 1e-20)


def spoken(x):
    """From its first sound to its last."""
    p = np.array([np.sqrt(np.mean(x[i:i + 160] ** 2)) for i in range(0, len(x) - 159, 160)])
    on = np.nonzero(p > p.max() * .05)[0]
    return x[on[0] * 160:(on[-1] + 1) * 160]


def one(job):
    row, case = job
    name, many, under, over, stop = ROWS[row]
    r = random.Random(f"{row}-{case}")
    file = r.choice(sentences)
    call = spoken(sf.read(file)[0])
    end = LEAD * 16_000 + len(call)
    n = end + 16_000 * 6
    through = lambda x: fftconvolve(x, FAR[r.randrange(len(FAR))])[:len(x) + 4_000]
    others = np.zeros(n)
    for person in r.sample([p for p in sorted(who) if p != file.split("/")[-3]], many):
        said = np.concatenate([spoken(sf.read(f)[0]) for f in r.sample(who[person], min(12, len(who[person])))])
        said = np.resize(said, n)
        others += through(said)[:n] / loud(said)
    if stop:
        others[LEAD * 16_000 - 3_200:] = 0
    heard = through(call)
    y = np.take(room, np.arange(s := r.randrange(len(room)), s + n), mode="wrap") + others / loud(others[:LEAD * 16_000 - 3_200]) * own * 10 ** ((over - under) / 20)
    y[LEAD * 16_000:LEAD * 16_000 + len(heard)] += heard / loud(heard) * own * 10 ** (over / 20)
    path = os.path.join(hold.name, f"{row}-{case}")
    (np.clip(y, -1, 1) * 32767).astype("<i2").tofile(path + ".raw"), open(path + ".own", "w").write("no\n" * (n // 320 + 5)), open(path + ".named", "w").write(f"{LEAD * 1000} {LEAD * 1000 + KNOWN}\n")
    got, on = {}, None
    for way, command in (("older", [NOW, path + ".raw", path + ".own"]), ("half", [NOW, path + ".raw", path + ".own", SILERO, "0"]), ("named", [TRIAL, path + ".raw", path + ".own", SILERO, "0", path + ".named"])):
        done = subprocess.run(command, capture_output=True, text=True, check=True)
        got[way] = [tuple(map(int, line.split())) for line in done.stdout.splitlines()]
        on = done.stderr.strip() if way == "named" else on
    for part in (".raw", ".own", ".named"):
        os.remove(path + part)
    a, z = LEAD * 1000 + KNOWN, end / 16
    # The line that holds the call; one that's still open as the sound ends isn't printed, and is no cut.
    lay = any(line[0] < LEAD * 1000 + 600 and line[2] > LEAD * 1000 for line in got["older"]) or not any(line[2] > a for line in got["older"])
    cut = {way: any(a < line[2] < z - 300 for line in lines) for way, lines in got.items()}
    # Over in time: no line that began before the last word lies open 5 s behind it.
    soon = {way: any(z - 300 <= line[2] <= z + 5_000 and line[0] < z for line in lines) for way, lines in got.items()}
    return row, lay, cut, soon, on == "1"


with ThreadPoolExecutor(6) as pool:
    found = list(pool.map(one, [(row, case) for row in range(len(ROWS)) for case in range(EACH)]))
print("| a caller from across a room | switched on, of all | today's ear cut nothing | cut by the new way · by the half | over within 5 s, of those switched on: today · half · only behind the name |\n|---|---:|---:|---:|---:|")
for row, (name, *_) in enumerate(ROWS):
    on = [one for one in found if one[0] == row and one[4]]
    whole = [one for one in on if not one[2]["older"]]
    soon = " · ".join(str(sum(one[3][way] for one in on)) for way in WAYS)
    print(f"| {name} | {len(on)} of {EACH} | {len(whole)} | **{sum(one[2]['named'] for one in whole)}** · {sum(one[2]['half'] for one in whole)} | {soon} |")
