#!/usr/bin/env python3
"""learn.py MODEL_DIR ESC_WAVS SPEECH_WAVS OUT.csv -- make crates/ears/src/names.csv again.

MODEL_DIR has yamnet.onnx and yamnet.data. The two folders hold 16 kHz mono 16-bit WAV files: the ESC-50 files of
sounds.csv, and every second file of Mini LibriSpeech's dev-clean-2 in the order of their paths. See README.md."""
import csv
import sys
import warnings
import wave
from pathlib import Path

import numpy as np
import onnxruntime as ort
from sklearn.linear_model import LogisticRegression
from sklearn.preprocessing import StandardScaler

RATE, HOP, PATCH = 16000, 8000, 15872
TOLD = ("knock", "clap", "glass")
KINDS = {"door_wood_knock": "knock", "keyboard_typing": "keys", "mouse_click": "keys", "door_wood_creaks": "creak",
         "clapping": "clap", "glass_breaking": "glass", "footsteps": "steps"}
SHORT = ("door_wood_knock", "coughing", "clapping", "mouse_click", "glass_breaking")  # its loudest moment is its start
PEAKS = (-12, -20, -30, -36)


def mel(hz):
    return 1127 * np.log(1 + hz / 700)


# The front end of crates/ears/src/classes.rs.
_bins, _edges = mel(np.arange(257) * RATE / 512), np.linspace(mel(125), mel(7500), 66)
MEL = np.maximum(0, np.minimum((_bins[:, None] - _edges[None, :-2]) / (_edges[1:-1] - _edges[:-2]),
                               (_edges[None, 2:] - _bins[:, None]) / (_edges[2:] - _edges[1:-1])))
MEL[0] = 0
HANN = np.zeros(512)
HANN[56:456] = .5 - .5 * np.cos(2 * np.pi * np.arange(400) / 400)


class Sounds:
    def __init__(self, model):
        self.model = ort.InferenceSession(str(model / "yamnet.onnx"))
        self.name = self.model.get_inputs()[0].name
        self.g = np.random.default_rng(11)
        self.rows = []

    def ask(self, x):
        x = np.pad(x, 256, "reflect")
        frames = np.stack([x[i * 160:i * 160 + 512] * HANN for i in range(1 + (len(x) - 512) // 160)])
        features = np.log(abs(np.fft.rfft(frames)) @ MEL + .001)[:96].astype("f4")
        return self.model.run(None, {self.name: features[None, None]})[0][0]

    def room(self, n, db):
        f = np.fft.rfftfreq(n, 1 / RATE)
        x = np.fft.irfft(np.fft.rfft(self.g.normal(size=n)) / np.maximum(f, 60) ** self.g.uniform(0, 1.2), n)
        return x / np.sqrt((x ** 2).mean()) * 10 ** (db / 20)

    def echo(self, x):
        n = int(self.g.uniform(.15, .6) * RATE)
        h = self.g.normal(size=n) * np.exp(-6.9 * np.arange(n) / n) * self.g.uniform(.05, .35)
        h[0] = 1
        m = len(x) + n
        return np.fft.irfft(np.fft.rfft(x, m) * np.fft.rfft(h, m), m)

    def add(self, y, i, kind, fold, clip, peak, learnt=True):
        x = y[i * HOP:i * HOP + PATCH]
        both = np.r_[self.ask(x), self.ask(np.clip(x * 10, -1, 1))].astype("f2")  # names.rs, LOUDER
        self.rows.append((both, kind, fold, clip, peak, learnt))

    def clip(self, x, category, fold, clip):
        r = rms(x)
        if r.max() < 1e-4:
            return
        at = max(0, int(r.argmax()) * 320 - 3200 - (0 if category in SHORT else 8000))
        dry = x[at:at + 40000]
        for peak in PEAKS:
            x = self.echo(dry) if self.g.random() < .5 else dry
            r = rms(x)
            quiet = self.g.uniform(-57, -49)
            y = self.room(len(x) + 40000, quiet)
            at = int(self.g.integers(16000, 24000))
            alone = np.zeros(len(y))
            alone[at:at + len(x)] = x * 10 ** (peak / 20) / r.max()
            y += alone
            # Every second of it, as the lamp hears it: not the one with its loudest moment alone.
            for i in range((len(y) - PATCH) // HOP + 1):
                over = 20 * np.log10(rms(alone[i * HOP:i * HOP + PATCH]).max() + 1e-9) - quiet
                self.add(y, i, KINDS.get(category, "other") if over > -6 else "room", fold, clip, peak, abs(over) > 6)

    def talk(self, x, fold, clip):
        x = self.echo(x) if self.g.random() < .6 else x
        peak = float(self.g.choice(PEAKS))
        y = self.room(len(x), self.g.uniform(-57, -49)) + x * 10 ** (peak / 20) / rms(x).max()
        for i in range(0, (len(y) - PATCH) // HOP + 1, 2):
            self.add(y, i, "talk", fold, clip, peak)


def rms(x):
    return np.sqrt((x[:len(x) // 320 * 320].reshape(-1, 320) ** 2).mean(1))


def read(path):
    with wave.open(str(path)) as f:
        assert (f.getframerate(), f.getnchannels(), f.getsampwidth()) == (RATE, 1, 2), path
        return np.frombuffer(f.readframes(f.getnframes()), "<i2") / 32768


def learn(x, kinds):
    """The 200 inputs that weigh most, and a layer over them. A rare kind counts for more, by the root of how rare."""
    names, n = np.unique(kinds, return_counts=True)
    weigh = {a: (n.mean() / b) ** .5 for a, b in zip(names, n)}
    scale = StandardScaler().fit(x)
    z = scale.transform(x)
    first = LogisticRegression(C=.01, max_iter=400, class_weight=weigh).fit(z, kinds)
    keep = np.sort(np.argsort(-np.abs(first.coef_).max(0))[:200])
    layer = LogisticRegression(C=.03, max_iter=800, class_weight=weigh).fit(z[:, keep], kinds)
    weights = layer.coef_ / scale.scale_[keep]
    return layer.classes_, keep, weights, layer.intercept_ - (weights * scale.mean_[keep]).sum(1)


def count(said, kinds, clip, peak):
    """Sound by sound, its seconds in order: what the lamp would tell of each."""
    of = {}
    for kind, c, p, s in zip(kinds, clip, peak, said):
        one = of.setdefault((c, p), ["room", []])
        one[0] = kind if kind != "room" else one[0]
        one[1].append(s)
    for p in PEAKS:
        for k in sorted(set(kinds) - {"room", "talk"}):
            told = [[s for j, s in enumerate(a) if s in TOLD and (j == 0 or s != a[j - 1])]
                    for (_, q), (kind, a) in of.items() if q == p and kind == k]
            first, some, two = (sum(map(f, told)) for f in (lambda t: t[:1] == [k], bool, lambda t: len(set(t)) > 1))
            print(f"{p} dBFS {k}: {len(told)} sounds, {first} by its name first, {some} by any name, {two} by two")
    for k in ("room", "talk"):
        print(f"{k}: {np.isin(said[kinds == k], TOLD).sum()} of {(kinds == k).sum()} half seconds have a name")


def main(model, esc, speech, out):
    sounds = Sounds(Path(model))
    with open(Path(__file__).with_name("sounds.csv")) as f:
        for clip, row in enumerate(csv.DictReader(f)):
            sounds.clip(read(Path(esc) / row["file"]), row["kind"], int(row["fold"]), clip)
    talk = sorted(Path(speech).glob("*.wav"))
    who = sorted({f.stem.split("-")[0] for f in talk})
    for i, f in enumerate(talk):
        sounds.talk(read(f), who.index(f.stem.split("-")[0]) % 5 + 1, 10000 + i)
    x, kinds, fold, clip, peak, learnt = map(np.array, zip(*sounds.rows))
    x = np.clip(x.astype("f4"), -25, 10)
    said = np.empty(len(kinds), dtype=object)
    for f in range(1, 6):  # each fold's recordings and speakers are named by a layer that never heard them
        names, keep, weights, begin = learn(x[learnt & (fold != f)], kinds[learnt & (fold != f)])
        said[fold == f] = names[(x[fold == f][:, keep] @ weights.T + begin).argmax(1)]
    count(said, kinds, clip, peak)
    names, keep, weights, begin = learn(x[learnt], kinds[learnt])
    with open(out, "w") as f:
        f.write("input," + ",".join(names) + "\nbegin," + ",".join(f"{b:.4f}" for b in begin) + "\n")
        for i, one in enumerate(keep):
            f.write(f"{one}," + ",".join(f"{w:.5f}" for w in weights[:, i]) + "\n")


if __name__ == "__main__":
    if len(sys.argv) != 5:
        sys.exit(__doc__)
    warnings.filterwarnings("ignore")
    main(*sys.argv[1:])
