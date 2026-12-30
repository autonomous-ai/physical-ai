#!/usr/bin/env python3
"""Only the half of the new ear that keeps a line open: what does it win behind a sentence, and does it cut soft voices in the middle (Hear 2, #13196, 8211056456)?

    DATA=... python3 cut_in_the_middle.py LINES_OF SILERO.onnx MADE      some forty seconds, six at a time

LINES_OF: `pai-hear`'s example at `08b880709f`. DATA as `make.py`; MADE: the folder with make.py's w/ and truth.tsv, for the sounds. Three ears over the very same files:
  older    the older detector alone, as `8aaa132eab` has it
  both     begins where Silero doesn't rule it out (0.05), goes on while both hear speech: the trial that came out
  half     begins by the older one alone (bar 0), goes on while both do: Hear 2's question
Voices: 200 sentences of 4 to 12 s that people read (LibriSpeech, dev-clean, 40 readers), in our room's own noise: near at 20, 10 and 5 dB over it; from across a room, through measured rooms, at 10, 5 and 3 dB; and muffled besides, nothing over 2 kHz.
A line ends here after 0.6 s of quiet, with nobody to say "not yet", so a reader's own pauses end some lines with every ear. Counted is what an ear does beyond the older one on the same sentence:
  cut      it's in more pieces than with the older ear
  early    its last piece ends 0.3 s and more before the older one's
  lost     no line at all where the older one had one
Sounds: as `behind.py`: a sentence, 0.2 s, then a knock, keys, cups, typing, a door, steps, a clap. Held: the line is over 0.15 s and more later than with nothing behind it, and no line more.
Set before the run: "half" cuts, ends early or loses at most 1 in 20 of the soft and far ones, and holds no more of the 280 than "both". Else it isn't worth the laptop team's time."""
import collections, glob, os, random, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import numpy as np, soundfile as sf
from scipy.signal import butter, fftconvolve, sosfilt

TOOL, SILERO, MADE = sys.argv[1:4]
DATA = os.environ["DATA"]
EARS = {"older": (), "both": (SILERO, "0.05"), "half": (SILERO, "0")}
WAYS = [("near, 20 dB over the room", 20, False, False), ("near, 10 dB", 10, False, False), ("near, 5 dB", 5, False, False), ("across a room, 10 dB", 10, True, False), ("across a room, 5 dB", 5, True, False),
        ("across a room, 3 dB", 3, True, False), ("across a room and muffled, 5 dB", 5, True, True)]
MUFFLE = butter(4, 2_000, "low", fs=16_000, output="sos")
room = np.load(os.path.join(DATA, "sounds-ears/twenty/noise.npy")).astype(float)
rooms = np.load(os.path.join(DATA, "stop-train/rooms/rirs.npz"))
hold = tempfile.TemporaryDirectory()


def lines(sound, name):
    path = os.path.join(hold.name, name)
    (np.clip(sound, -1, 1) * 32767).astype("<i2").tofile(path + ".raw")
    open(path + ".own", "w").write("no\n" * (len(sound) // 320 + 5))
    out = {ear: [tuple(map(int, row.split())) for row in subprocess.run([TOOL, path + ".raw", path + ".own", *args], capture_output=True, text=True, check=True).stdout.splitlines()] for ear, args in EARS.items()}
    os.remove(path + ".raw"), os.remove(path + ".own")
    return out


def loud(x):
    parts = np.array([np.mean(x[i:i + 320] ** 2) for i in range(0, len(x) - 319, 320)])
    return np.sqrt(parts[parts >= np.median(parts)].mean() + 1e-20)


def voice(job):
    at, file, way = job
    name, over, far, muffled = WAYS[way]
    r = np.random.default_rng(1_000 * way + at)
    x, _ = sf.read(file)
    if far:
        x = fftconvolve(x, FAR[int(r.integers(len(FAR)))])[:len(x) + 8_000]
    if muffled:
        x = sosfilt(MUFFLE, x)
    n = len(x) + 48_000
    quiet = np.take(room, np.arange(s := int(r.integers(len(room))), s + n), mode="wrap")
    y = quiet.copy()
    y[16_000:16_000 + len(x)] += x / loud(x) * np.sqrt(np.mean(room ** 2)) * 10 ** (over / 20)
    return way, lines(y, f"v{way}-{at}")


def behind(job):
    n, gain = job
    r = random.Random(n + str(gain))
    v = sf.read(f"{MADE}/w/{r.choice(VOICES)}.wav")[0][:-24_000]
    p = np.array([np.sqrt(np.mean(v[i:i + 160] ** 2)) for i in range(0, len(v) - 159, 160)])
    v = v[:(np.nonzero(p > p.max() * .1)[0][-1] + 1) * 160]
    x = sf.read(f"{MADE}/w/{n}.wav")[0]
    gap, s, tail = x[:3_200], x[24_000:72_000] * 10 ** (gain / 20), np.resize(x[:22_000], 48_000)
    with_it, without = lines(np.r_[v, gap, s, tail], f"s{n}{gain}"), lines(np.r_[v, gap, np.resize(x[:22_000], len(s)), tail], f"n{n}{gain}")
    last = lambda some: max([one[1] for one in some] or [0])
    return gain, {ear: (last(with_it[ear]) > last(without[ear]) + 150 and len(with_it[ear]) <= len(without[ear]), len(with_it[ear]) > len(without[ear])) for ear in EARS}


r = random.Random(30)
keys = {key: rooms[key] for key in rooms.files}
print("rooms:", {key: value.shape for key, value in keys.items()})
length = keys.get("length")
far_ones = np.where(keys["distance"] >= 2)[0] if "distance" in keys else np.arange(len(keys["rir"]))
FAR = [keys["rir"][i][:int(length[i]) if length is not None else None] for i in r.sample(list(map(int, far_ones)), min(60, len(far_ones)))]
who = collections.defaultdict(list)
for file in sorted(glob.glob(os.path.join(DATA, "stop-train/data/LibriSpeech/dev-clean/*/*/*.flac"))):
    who[file.split("/")[-3]].append(file)
files = [file for person in sorted(who) for file in r.sample([one for one in who[person] if 4 <= sf.info(one).duration <= 12], 5)]
truth = [row.split("\t")[0] for row in open(f"{MADE}/truth.tsv")]
NOISES = [n for n in truth if re.match(r"n-(knock|keys|cups|typing|door|steps|clap)-", n) and os.path.exists(f"{MADE}/w/{n}.wav")]
VOICES = [n for n in truth if n.startswith("v20-") and os.path.exists(f"{MADE}/w/{n}.wav")]
with ThreadPoolExecutor(6) as pool:
    voices = list(pool.map(voice, [(at, file, way) for way in range(len(WAYS)) for at, file in enumerate(files)]))
    sounds = list(pool.map(behind, [(n, gain) for n in NOISES for gain in (0, -10)]))
print(f"\n| {len(files)} sentences of {len(who)} readers | heard, older | in one piece, older | both: cut · early · lost | half: cut · early · lost | half, any of the three |\n|---|---:|---:|---:|---:|---:|")
for way, (name, *_) in enumerate(WAYS):
    its = [got for w, got in voices if w == way]
    heard = [got for got in its if got["older"]]
    cell, worse = {}, 0
    for ear in ("both", "half"):
        cut = [len(got[ear]) > len(got["older"]) for got in heard]
        lost = [not got[ear] for got in heard]
        early = [bool(got[ear]) and max(one[1] for one in got[ear]) < max(one[1] for one in got["older"]) - 300 for got in heard]
        cell[ear] = f"{sum(cut)} · {sum(early)} · {sum(lost)}"
        worse = sum(map(any, zip(cut, early, lost)))
    print(f"| {name} | {len(heard)} | {sum(len(got['older']) == 1 for got in heard)} | {cell['both']} | {cell['half']} | {worse} |")
print(f"\n| {len(NOISES)} sounds behind a sentence: the open line held · a line of its own | " + " | ".join(EARS) + " |\n|---|" + "---:|" * len(EARS))
for gain in (0, -10):
    its = [got for g, got in sounds if g == gain]
    print(f"| {20 + gain} dB over the room | " + " | ".join(f"{sum(got[ear][0] for got in its)} · {sum(got[ear][1] for got in its)}" for ear in EARS) + " |")
