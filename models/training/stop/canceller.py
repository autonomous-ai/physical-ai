"""Stop words said over the lamp's voice, as the lamp's own canceller leaves them, at both its outputs.

    python canceller.py inputs --part K/N      # training inputs, for train.py
    python canceller.py sounds --part K/N      # the test, held-out speakers
    python canceller.py measure SOUND:NAME=MODEL.onnx ...

SOUND is `out`, what `mic2/audio` carries and `pai-stop` gets today, or
`linear`, the canceller before its suppressor: more of the person's word is
left in it, and more of the lamp's voice. Both come from the same streams, so
a model of one can be set beside a model of the other.

While the lamp speaks, `pai-stop` gets the microphone after `pai-audio`'s echo
canceller. It takes the lamp's voice out, and with it much of a word said over
it. Here a made-up lamp speaks (a generated voice or a reader), bent as a
small loudspeaker bends it, through a made-up room, 90 to 130 ms late, at -16
to -10 dBFS; a person says a word every 4 s or so at -27 to -12 dBFS (levels
as on lamps, os/docs/duplex-listening.md); and both go through the canceller
itself, built from this repository:

    cd os && cargo build --release -p pai-audio --example cancel

CANCEL names that program if it is built elsewhere.

"inputs" writes, for each sound, words-canceller-SOUND-K.npz (targets that can
still be heard in it, other words, and a quarter of the rest) and
talk-canceller-SOUND-K.npz (the lamp alone). A target that can't be heard is
left out: in `out`, one the canceller took 9 dB or more from; in `linear`, one
more than 6 dB under what is left of the lamp's voice while it is said.
"sounds" keeps the test's inputs in canceller-test/; "measure" counts words
heard over the lamp, by how loud each was beside the lamp at the microphone,
and how often the lamp's voice alone is taken for a stop, then compares models
at the bars where that happens equally often. The room, the loudspeaker and
the voice are made up: only a lamp gives the true share.
"""

from __future__ import annotations

import argparse
import os
import subprocess
import tempfile
from pathlib import Path

import numpy as np
from scipy.signal import fftconvolve, resample_poly

from evaluate import Model, at_level, seen_until
from features import FrontEnd, stacks
from hearing import hearings
from mix import FULL, RATE, active_level
from store import CACHE, Store

CANCEL = os.environ.get("CANCEL") or str(Path(__file__).parents[3] / "os/target/release/examples/cancel")
TEST = CACHE / "canceller-test"
SECONDS = 64
FIRST, EVERY = 12, 4
WORDS = (SECONDS - FIRST - 2) // EVERY
STREAMS_WITH_WORDS, STREAMS_MIXED, STREAMS_TEST = 540, 800, 60
BARS = (0.7, 0.8, 0.9)
SOUNDS = ("out", "linear")


def room(rng: np.random.Generator, seconds: float, direct: float) -> np.ndarray:
    t = np.arange(int(seconds * RATE)) / RATE
    h = rng.standard_normal(len(t)) * np.exp(-6.9 * t / seconds)
    h[:32] = 0
    h /= np.sqrt((h**2).sum())
    h[0] = direct
    return (h / np.sqrt((h**2).sum())).astype(np.float32)


def noise(rng: np.random.Generator, length: int) -> np.ndarray:
    return rng.standard_normal(length) * FULL * 10 ** (-68 / 20)


def cancelled(microphone: np.ndarray, played: np.ndarray) -> dict[str, np.ndarray]:
    """The microphone (16 kHz) at each of SOUNDS, given what the speaker played (24 kHz)."""
    with tempfile.TemporaryDirectory() as folder:
        files = [str(Path(folder) / name) for name in ("microphone", "played", "out")]
        for sound, path in zip((microphone, played), files):
            np.clip(np.round(sound), -32768, 32767).astype("<i2").tofile(path)
        subprocess.run([CANCEL, *files], check=True)
        paths = {"out": files[2], "linear": f"{files[2]}.linear"}
        return {sound: np.fromfile(paths[sound], "<i2").astype(np.float32) for sound in SOUNDS}


def said_over(rng: np.random.Generator, voice, words: list, bend: float = 0.5):
    """A stretch of the lamp speaking with `words` (clip, start, end) said over it: the person alone
    in the microphone, the lamp alone, what the speaker played, and each word's (start, end, level)."""
    length = SECONDS * RATE
    v = np.zeros(0, np.float32)
    while len(v) < length:
        v = np.concatenate([v, at_level(voice(rng), -20), np.zeros(int(rng.uniform(0.15, 0.6) * RATE), np.float32)])
    v = v[:length]
    u = v / FULL * 6
    bent = np.tanh(u + 0.5 * u * u) * FULL / 6
    echo = (1 - bend) * v + bend * (bent - v * np.dot(bent, v) / np.dot(v, v)) * 3
    echo = fftconvolve(echo, room(rng, rng.uniform(0.15, 0.35), 1.5))[:length]
    late = int(rng.uniform(0.09, 0.13) * RATE)
    echo = at_level(np.concatenate([np.zeros(late, np.float32), echo])[:length], rng.uniform(-16, -10))
    person = np.zeros(length, np.float32)
    place = room(rng, rng.uniform(0.2, 0.5), 2.0)
    at = []
    for k, (clip, start, end) in enumerate(words):
        a = int((FIRST + EVERY * k + rng.uniform(0, 1.5)) * RATE)
        db = rng.uniform(-27, -12)
        word = clip[int(start * RATE) : int(end * RATE)]
        heard = fftconvolve(clip * 10 ** ((db - active_level(word)) / 20), place)[: length - a]
        person[a : a + len(heard)] += heard
        at.append((a / RATE + start, a / RATE + end, db))
    return person, echo, resample_poly(v, 3, 2), at


def level(sound: np.ndarray, start: float, end: float) -> float:
    """The mean level of a stretch, dBFS."""
    x = sound[int(start * RATE) : int(end * RATE)]
    return float(10 * np.log10((x**2).mean() / FULL**2 + 1e-9))


def audible(sound: str, heard: dict, lamp: dict, start: float, end: float, db: float) -> bool:
    """Whether a word said at `db` can still be heard in one of SOUNDS; `lamp` is the lamp's voice alone there."""
    if sound == "out":
        return db - level(heard["out"], start, end) < 9
    return db - level(lamp["linear"], start, end) > -6


def training_words(rng: np.random.Generator, targets: list, others: list):
    words, is_target = [], []
    while len(words) < WORDS:
        target = rng.random() < 0.65
        store = (targets if target else others)[rng.integers(5)]
        i = int(rng.integers(len(store)))
        meta, clip = store.meta[i], store.audio(i)
        if target:
            if not meta.get("targets"):
                continue
            start, end = meta["targets"][0][1:]
        else:
            start, end = meta.get("span") or (0.0, len(clip) / RATE)
        if len(clip) > 2.6 * RATE or end - start < 0.08:
            if not target:
                continue
            a = max(0, int((start - 0.25) * RATE))
            clip = clip[a : int((end + 0.25) * RATE)]
            start, end = start - a / RATE, end - a / RATE
        words.append((clip, start, end))
        is_target.append(target)
    return words, is_target


def inputs(part: int, parts: int) -> None:
    front = FrontEnd(CACHE / "oww", threads=int(os.environ.get("OMP_NUM_THREADS", "2")))
    generated, readers = Store("piper-talk-train"), Store("libri-talk-train")

    def voice(rng):
        store = generated if rng.random() < 0.7 else readers
        return store.audio(int(rng.integers(len(store))))

    targets = [Store(f"{n}-train") for n in ("sc-stop", "mswc-stop", "mswc-wait", "libri-asking", "piper-asking")]
    others = [Store(f"{n}-train") for n in ("mswc-near", "piper-near", "sc-word", "mswc-word", "piper-calling")]
    kept = {sound: ([], [], []) for sound in SOUNDS}
    left = []
    for n in range(part, STREAMS_WITH_WORDS + STREAMS_MIXED, parts):
        rng = np.random.default_rng([n, 17])
        # In the second run of streams, every third is the lamp alone.
        lamp_alone = n >= STREAMS_WITH_WORDS and n % 3 == 0
        words, is_target = ([], []) if lamp_alone else training_words(rng, targets, others)
        person, echo, played, at = said_over(rng, voice, words, float(rng.uniform(0.1, 0.6)))
        floor = noise(rng, len(echo))
        lamp = cancelled(echo + floor, played)
        left.append(active_level(echo[FIRST * RATE :]) - active_level(lamp["linear"][FIRST * RATE :]))
        heard = lamp if lamp_alone else cancelled(echo + person + floor, played)
        for sound, (xs, ys, alone) in kept.items():
            x = stacks(front.of(heard[sound])).astype(np.float16)
            if lamp_alone:
                alone.append(x)
                continue
            t = seen_until(np.arange(len(x)))
            y = np.zeros(len(x), np.int8)
            near = np.zeros(len(x), bool)
            for (start, end, db), target in zip(at, is_target):
                if not target:
                    near |= (t > start) & (t < end + 1.2)
                elif audible(sound, heard, lamp, start, end, db):
                    since = t - end
                    y[(since >= 0.02) & (since <= 0.74)] = 1
                    y[((since < 0.02) & (t > start)) | ((since > 0.74) & (since <= 1.2))] = -1
                else:
                    y[(t > start) & (t <= end + 1.2)] = -1
            keep = (y == 1) | ((y == 0) & (near | (rng.random(len(y)) < 0.25)))
            xs.append(x[keep])
            ys.append(y[keep])
    folder = CACHE / "inputs"
    folder.mkdir(parents=True, exist_ok=True)
    print(f"part {part}: `linear` has the lamp's voice {np.percentile(left, [5, 50, 95]).round(1)} dB quieter than the microphone")
    for sound, (xs, ys, alone) in kept.items():
        y, talk = np.concatenate(ys), np.concatenate([*alone, np.zeros((0, *xs[0].shape[1:]), np.float16)])
        np.savez(
            folder / f"words-canceller-{sound}-{part}.npz",
            x=np.concatenate(xs), y=y, source=np.zeros(len(y), np.int16), level=np.zeros(len(y), np.float16),
            suppressed=np.ones(len(y), np.int8), names=np.array(["canceller"]),
        )
        np.savez(
            folder / f"talk-canceller-{sound}-{part}.npz",
            x=talk, y=np.zeros(len(talk), np.int8), source=np.full(len(talk), -1, np.int16), names=np.array([]),
        )
        print(f"{sound}, part {part}: {len(y)} inputs, {int((y == 1).sum())} positive, {len(talk)} of the lamp alone", flush=True)


def sounds(part: int, parts: int) -> None:
    front = FrontEnd(CACHE / "oww", threads=int(os.environ.get("OMP_NUM_THREADS", "2")))
    generated = Store("piper-talk-test")
    stores = {name: Store(name) for name in ("sc-stop-test", "mswc-stop-test", "mswc-wait-test")}
    pool = [(name, i) for name, store in stores.items() for i in range(len(store))]
    np.random.default_rng(3).shuffle(pool)
    kept = {f"{kind}_{sound}": [] for kind in ("over", "clear", "alone") for sound in SOUNDS}
    at_all = []
    for n in range(part, STREAMS_TEST, parts):
        rng = np.random.default_rng([n, 5])
        words = [(stores[a].audio(int(i)), *stores[a].meta[int(i)]["targets"][0][1:]) for a, i in pool[n * WORDS : (n + 1) * WORDS]]
        person, echo, played, at = said_over(rng, lambda r: generated.audio(int(r.integers(len(generated)))), words)
        floor = noise(rng, len(echo))
        for kind, heard in (
            ("over", cancelled(echo + person + floor, played)),
            ("clear", cancelled(person + noise(rng, len(echo)), played * 0)),
            ("alone", cancelled(echo + floor, played)),
        ):
            for sound in SOUNDS:
                kept[f"{kind}_{sound}"].append(stacks(front.of(heard[sound])))
        lamp = active_level(echo[FIRST * RATE :])
        at_all.append([(start, end, db - lamp) for start, end, db in at])
    TEST.mkdir(parents=True, exist_ok=True)
    np.savez(TEST / f"{part}.npz", at=np.array(at_all), **{k: np.array(v, np.float16) for k, v in kept.items()})


def measure(models: list[str]) -> None:
    parts = [np.load(path) for path in sorted(TEST.glob("*.npz"))]
    beside = np.concatenate([p["at"] for p in parts])[..., 2].ravel()
    groups = [("all", beside < 1e9), ("louder than it", beside >= 0), ("up to 6 dB under", (beside >= -6) & (beside < 0)), ("further under", beside < -6)]
    for given in models:
        sound, rest = given.split(":", 1)
        name, path = rest.split("=", 1)
        model = Model(Path(path))
        best = {"over": [], "clear": []}
        alone = []
        for p in parts:
            for kind in best:
                for x, words in zip(p[f"{kind}_{sound}"], p["at"]):
                    scores = model.scores(x)
                    t = seen_until(np.arange(len(scores)))
                    best[kind] += [scores[(t >= start) & (t < end + 1)].max() for start, end, _ in words]
            alone += [model.scores(x) for x in p[f"alone_{sound}"]]
        over, clear = np.array(best["over"]), np.array(best["clear"])
        minutes = sum(len(s) for s in alone) * 0.08 / 60
        false = lambda bar: sum(len(hearings(s, bar, 1)) for s in alone)  # noqa: E731
        print(f"{name} on `{sound}`, heard at {'/'.join(map(str, BARS))}")
        for label, group in groups:
            print(f"  over the lamp, {label}: {'/'.join(str(int((over[group] >= b).sum())) for b in BARS)} of {int(group.sum())}")
        print(f"  no lamp speaking: {'/'.join(str(int((clear >= b).sum())) for b in BARS)}")
        print(f"  the lamp alone taken for a stop: {'/'.join(str(false(b)) for b in BARS)} in {minutes:.0f} min")
        for most in (2, 5, 12):
            bar = next(b for b in np.arange(0.2, 1.0, 0.005) if false(b) <= most)
            print(f"  at the bar with at most {most} of those ({bar:.2f}): {int((over >= bar).sum())}", flush=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("what", choices=["inputs", "sounds", "measure"])
    p.add_argument("models", nargs="*")
    p.add_argument("--part", default="0/1")
    a = p.parse_args()
    k, n = (int(v) for v in a.part.split("/"))
    if a.what == "measure":
        measure(a.models)
    else:
        {"inputs": inputs, "sounds": sounds}[a.what](k, n)
