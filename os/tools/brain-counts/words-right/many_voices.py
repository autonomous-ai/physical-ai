"""How soon is a line over behind a call, where four others talk without a pause? By the ear's line-cutter alone, from files: no lamp, no model of ours, no sound played (#13196, 30 Dec).

  1. in a checkout of `bdf4432363`, which has both detectors:   cargo build --release -p pai-hear --example lines_of
  2. python many_voices.py FOLDER LINES_OF SILERO.onnx          numpy, Python 3.12 (`loud24.py` wants audioop), macOS (`say`); half a minute

`loud12-many`'s own twelve calls and its own murmur (`loud24.py`: Fred, Kathy, Ralph, Junior), and the same sentences by Samantha, Daniel, Karen, Moira. A plain room of 0.35 s, a
quiet noise, the murmur so many dB over it and the calls 10 dB over the murmur, a call each 20 s. The same program cuts them three ways:
  older    the older detector alone: `0a09291e2d`, all builds since `5a0e44c892`
  half     it alone begins a line, both have to hear a voice for it to go on
  both     both for either: `bdf4432363`
Told: how many of the twelve calls had their line over within 5 s of their last word, how long that took in the middle, and the longest line.
There is no judge here: a line is over after 0.6 s of quiet. On the lamp the mind may hold it longer, so these are the soonest.
"""
import concurrent.futures, os, random, statistics, subprocess, sys, wave

import numpy as np

import loud24

RATE, EACH, LOUD = 16_000, 20, (30, 24, 18, 12, 6)
VOICES = {"own": loud24.OTHERS, "natural": {"Samantha": 175, "Daniel": 170, "Karen": 165, "Moira": 180}}
WAYS = {"older": [], "half": ["MODEL", "0"], "both": ["MODEL"]}


def level(sound):
    return sound / np.sqrt((sound**2).mean())


def mixes(folder):
    """Writes each mix, and gives when each call ends, in seconds."""
    calls = loud24.listed("many")
    with concurrent.futures.ThreadPoolExecutor(6) as some:
        said = list(some.map(lambda case: np.frombuffer(loud24.said(case["voice"], case["say"][0][1], 175), dtype="<i2").astype(float), calls))
    long, chance = len(said) * EACH * RATE, np.random.default_rng(1)
    tail = int(0.35 * RATE)
    room = chance.normal(size=tail) * np.exp(-np.arange(tail) / (tail / 6.9)) * 0.04
    room[0] = 1
    size = 1 << int(np.ceil(np.log2(long + tail)))
    heard = lambda sound: np.fft.irfft(np.fft.rfft(sound, size) * np.fft.rfft(room, size), size)[:long]
    whole, ends = np.zeros(long), []
    for n, one in enumerate(said):
        at = (n * EACH + 12) * RATE
        whole[at:at + len(one)] += level(one)
        ends.append((at + len(one)) / RATE)
    pink = np.fft.rfft(chance.normal(size=long))
    pink /= np.sqrt(np.maximum(np.fft.rfftfreq(long, 1 / RATE), 60) / 60)
    noise, whole = level(np.fft.irfft(pink, long)), heard(whole)
    for name, voices in VOICES.items():
        loud24.OTHERS = voices
        murmur = heard(level(np.resize(np.frombuffer(loud24.murmur(random.Random(29)), dtype="<i2").astype(float), long)))
        for db in LOUD:
            mix = noise * 10 ** (-58 / 20) + 10 ** ((db - 58) / 20) * (murmur + whole * 10**0.5)
            (np.clip(mix, -1, 1) * 32767).astype("<i2").tofile(os.path.join(folder, f"{name}-{db}.raw"))
    with open(os.path.join(folder, "none-its-own.tsv"), "w") as out:
        out.write("no\n" * (long // 320 + 1))
    return ends


def judged(lines, ends):
    behind = [min((over - end for began, _, over in lines if began < end < over + 0.3), default=99) for end in ends]
    return sum(one <= 5 for one in behind), statistics.median(behind), max((over - began for began, _, over in lines), default=0)


def main(folder, cutter, model):
    ends = mixes(folder)

    def cut(job):
        name, db, way = job
        command = [cutter, os.path.join(folder, f"{name}-{db}.raw"), os.path.join(folder, "none-its-own.tsv"), *(model if part == "MODEL" else part for part in WAYS[way])]
        told = subprocess.run(command, check=True, capture_output=True, text=True).stdout
        return job, judged([[int(ms) / 1000 for ms in line.split()] for line in told.splitlines()], ends)
    with concurrent.futures.ThreadPoolExecutor(8) as some:
        found = dict(some.map(cut, [(name, db, way) for name in VOICES for db in LOUD for way in WAYS]))
    for name, voices in VOICES.items():
        print(f"\n{', '.join(voices)}\n\n| the murmur over the room | " + " | ".join(f"{way}: within 5 s, of {len(ends)} · middle · longest line" for way in WAYS) + " |\n|---:|" + "---|" * len(WAYS))
        for db in LOUD:
            print(f"| {db} dB | " + " | ".join("{} · {:.1f} s · {:.0f} s".format(*found[name, db, way]) for way in WAYS) + " |")


if __name__ == "__main__":
    main(*sys.argv[1:]) if len(sys.argv) == 4 else sys.exit(__doc__)
