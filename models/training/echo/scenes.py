"""Made-up scenes: a person says "stop" over the lamp's own voice, at the lamp's microphone.

    python scenes.py CLIPS RIRS.npz OUT_DIR [--scenes N] [--seed S]

CLIPS is the stop model's own store of clips (models/training/stop/store.py),
of which only the held-out test speakers are used. RIRS.npz holds measured
room responses (`rir`, 16 kHz). For each scene and each PATH below it writes
into OUT_DIR, all raw 16-bit, mono:

    PATH-N.mic.pcm    the microphone, 16 kHz, person and lamp
    PATH-N.alone.pcm  the same scene with nobody speaking
    PATH-N.ref24.pcm  what the speaker played, 24 kHz (pai-audio's reference)
    PATH-N.ref16.pcm  the same at 16 kHz
    clear-N.mic.pcm   the person alone, no lamp
    words.tsv         scene, start_s, end_s, dB of the word against the lamp

How the lamp's voice reaches the microphone (PATH):

    plain   through a room, at one fixed delay
    bent    the same, with the loudspeaker's distortion
    chip    the same, and through a microphone board like the lamp's mic2: a
            clock 98 ppm off, a delay that steps by 5.4 ms every few seconds,
            gain control and noise suppression of its own
            (os/docs/duplex-listening.md, os/docs/microphone-topology.md)

`bent` and `chip` are guesses at a lamp, set so that the coherence of the two
sounds is near what lamp-4ace showed. Only a recording settles which one a
lamp is.
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path

import numpy as np
from scipy.signal import fftconvolve, istft, resample_poly, stft

RATE, FULL = 16_000, 32768.0
SECONDS, FIRST, EVERY, WORDS = 52, 10, 3.4, 12
BESIDE = (0, -5, -10, -15)
PATHS = ("plain", "bent", "chip")


class Store:
    def __init__(self, root: Path, name: str):
        self.samples = np.load(root / f"{name}.audio.npy", mmap_mode="r")
        self.offsets = np.load(root / f"{name}.offsets.npy")
        self.meta = [json.loads(line) for line in (root / f"{name}.json").read_text().splitlines() if line]

    def audio(self, i: int) -> np.ndarray:
        return np.asarray(self.samples[self.offsets[i] : self.offsets[i + 1]], np.float32)


def active(x: np.ndarray) -> float:
    """dBFS over the 20 ms pieces within 25 dB of the loudest."""
    p = (x[: len(x) // 320 * 320].reshape(-1, 320) ** 2).mean(axis=1) / FULL**2 + 1e-12
    return float(10 * np.log10(p[p > p.max() * 10**-2.5].mean()))


def at(x: np.ndarray, db: float) -> np.ndarray:
    return x * 10 ** ((db - active(x)) / 20)


def bend(v: np.ndarray) -> np.ndarray:
    """A small loudspeaker near its limit: odd and even distortion."""
    u = v / np.abs(v).max() * 2.0
    return (np.tanh(u + 0.35 * u * u) - 0.1 * u**3 / 8) * np.abs(v).max() / 2.0


def moving(x: np.ndarray, rng: np.random.Generator) -> np.ndarray:
    """The board's clock: 98 ppm off, and a step of 5.4 ms every few seconds."""
    late = np.arange(len(x)) * 98e-6
    t, away = 0, 0
    while t < len(x):
        t += int(rng.uniform(2.5, 6) * RATE)
        away = 1 - away
        late[t:] += (1 if away else -1) * 0.0054 * RATE
    return np.interp(np.arange(len(x)) - late, np.arange(len(x)), x, left=0).astype(np.float32)


def board(x: np.ndarray) -> np.ndarray:
    """The board's own noise suppression and gain control, over whatever it hears."""
    _, _, z = stft(x, RATE, nperseg=320, noverlap=160)
    p = np.abs(z) ** 2
    floor = np.empty_like(p)
    level = p[:, 0] + 1e-3
    for k in range(p.shape[1]):
        level = np.where(p[:, k] < level, 0.7 * level + 0.3 * p[:, k], level * 1.01 + 1e-6)
        floor[:, k] = level
    gain = np.clip(1 - 2.0 * floor / (p + 1e-9), 0.1, 1)
    loud, slow = np.empty(p.shape[1]), 0.0
    total = p.sum(axis=0)
    for k, e in enumerate(total):
        slow = max(e, slow * 0.997) if e > slow else slow * 0.997
        loud[k] = slow
    lift = np.clip((np.percentile(total, 97) / (loud + 1e-9)) ** 0.35, 0.5, 3)
    _, y = istft(z * gain * lift, RATE, nperseg=320, noverlap=160)
    y = np.pad(y, (0, max(0, len(x) - len(y))))[: len(x)]
    return (np.tanh(y / FULL * 1.1) / 1.1 * FULL).astype(np.float32)


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("clips", type=Path)
    p.add_argument("rirs", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--scenes", type=int, default=10)
    p.add_argument("--seed", type=int, default=25)
    a = p.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    talk = Store(a.clips, "piper-talk-test")
    stores = {n: Store(a.clips, n) for n in ("sc-stop-test", "mswc-stop-test")}
    pool = [(n, i) for n, s in stores.items() for i in range(len(s.meta))]
    np.random.default_rng(a.seed).shuffle(pool)
    z = np.load(a.rirs)
    rirs, rt60, distance = z["rir"], z["rt60"], z["distance"]
    near = np.flatnonzero((rt60 < 0.45) & (distance <= np.percentile(distance, 15)))
    far = np.flatnonzero((rt60 < 0.6) & (distance > np.percentile(distance, 30)))
    write = lambda name, x: np.clip(np.round(x), -32768, 32767).astype("<i2").tofile(a.out / name)  # noqa: E731
    length, rows = SECONDS * RATE, []
    for n in range(a.scenes):
        rng = np.random.default_rng([n, a.seed])
        v = np.zeros(0, np.float32)
        while len(v) < length:
            clip = talk.audio(int(rng.integers(len(talk.meta))))
            v = np.concatenate([v, at(clip, -18), np.zeros(int(rng.uniform(0.15, 0.6) * RATE), np.float32)])
        v = v[:length]
        person, room = np.zeros(length, np.float32), rirs[rng.choice(far)]
        beside = rng.permutation(np.repeat(BESIDE, WORDS // len(BESIDE)))
        for k in range(WORDS):
            name, i = pool[n * WORDS + k]
            clip, (start, end) = stores[name].audio(int(i)), stores[name].meta[int(i)]["targets"][0][1:]
            a0 = int((FIRST + EVERY * k + rng.uniform(0, 0.8)) * RATE)
            db = -12 + float(beside[k])
            clip = clip * 10 ** ((db - active(clip[int(start * RATE) : int(end * RATE)])) / 20)
            wet = fftconvolve(clip, room / np.abs(room).max())
            wet = at(wet, active(clip))[: length - a0]
            person[a0 : a0 + len(wet)] += wet
            rows.append(f"{n}\t{a0 / RATE + start:.3f}\t{a0 / RATE + end:.3f}\t{beside[k]}")
        hiss = rng.standard_normal(length) * FULL * 10 ** (-66 / 20)
        shell = rirs[rng.choice(near)]
        for path in PATHS:
            out = v if path == "plain" else bend(v)
            echo = at(np.concatenate([np.zeros(int(0.1 * RATE), np.float32), fftconvolve(out, shell)])[:length], -12)
            both, alone = echo + person + hiss, echo + hiss
            if path == "chip":
                both, alone = (board(moving(x, np.random.default_rng([n, 7]))) for x in (both, alone))
            write(f"{path}-{n}.mic.pcm", both)
            write(f"{path}-{n}.alone.pcm", alone)
            write(f"{path}-{n}.ref24.pcm", resample_poly(v, 3, 2))
            write(f"{path}-{n}.ref16.pcm", v)
        write(f"clear-{n}.mic.pcm", person + hiss)
    (a.out / "words.tsv").write_text("\n".join(rows) + "\n")


if __name__ == "__main__":
    main()
