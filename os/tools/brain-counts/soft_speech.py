"""Measure person_sure offline on Mac voices and controls, with the lamp's pinned YAMNet.

python3 soft_speech.py MODEL_DIR ESC16_DIR SCRATCH_DIR [--extra]
The two directories contain yamnet.{onnx,data} and mono 16 kHz ESC-50 WAVs.
SCRATCH_DIR holds only the generated Mac voices. --extra also uses list.csv
next to ESC16_DIR with columns filename, category, fold, source ID.
The motor is an engine, the television is simulated spoken news. All gains
use the loudest 100 ms relative to full scale before room sound is added.
Scores reproduce ears/src/somebody.rs with ONNX Runtime in place of tract.
No recordings leave the machine. No call to a language model. Python 3.12,
numpy, scipy, onnxruntime and the built-in macOS say voices.
"""

import argparse
import csv
import hashlib
import subprocess
import warnings
from pathlib import Path

import numpy as np
import onnxruntime as ort
from scipy import fft, signal
from scipy.io import wavfile
from scipy.special import expit

RATE = 16000
LEVELS = (-24, -36, -48, -54)
VOICES = [
    ("Samantha", "Yes."),
    ("Daniel", "Okay."),
    ("Karen", "Stop."),
    ("Moira", "Can it fly?"),
    ("Rishi", "And tomorrow?"),
]
ESC = [("typing", "1-137-A-32.wav"), ("door", "1-103995-A-30.wav"), ("motor", "2-106014-A-44.wav")]
PINS = {
    "yamnet.onnx": "c7e501792262e7335b309e67ed68f8e99773a869719397b479593a82fa69657d",
    "yamnet.data": "26771b4915f21765ec6605f89cfb6da9121631c2e1c6a1e767d9ef95248cc6bd",
}


def engine(folder):
    for name, digest in PINS.items():
        if hashlib.sha256((folder / name).read_bytes()).hexdigest() != digest:
            raise ValueError(name)
    opt = ort.SessionOptions()
    opt.intra_op_num_threads = opt.inter_op_num_threads = 1
    return ort.InferenceSession(
        str(folder / "yamnet.onnx"), opt, providers=["CPUExecutionProvider"]
    )


def banks():
    # classes.rs Frontend. Triangles are linear in Hz, not in mel.
    m = 2595 * np.log10(1 + np.array([125, 7500]) / 700)
    hz = 700 * (10 ** (np.linspace(*m, 66, dtype="f4") / 2595) - 1)
    f = (np.arange(257, dtype="f4") * (RATE / 512))[:, None]
    a = (f - hz[:-2]) / (hz[1:-1] - hz[:-2])
    b = (hz[2:] - f) / (hz[2:] - hz[1:-1])
    return np.maximum(0, np.minimum(a, b))


BANKS = banks()
WINDOW = np.pad(signal.windows.hann(400, sym=False).astype("f4"), 56)


def scores(model, pcm):
    # somebody.rs surest. 96 frames, 160 samples between starts, 512 per frame.
    length = 15712
    silence = max(0, length - len(pcm))
    x = np.pad(pcm.astype("f4") / 32768, silence)
    step = (silence + 1) // 2 if silence else 8000
    last = len(x) - length
    out = []
    for start in [*range(0, last, step), last]:
        frame = np.lib.stride_tricks.sliding_window_view(x[start : start + length], 512)[::160]
        amplitude = abs(fft.rfft(frame * WINDOW))
        features = np.log(amplitude @ BANKS + 0.001)
        logits = model.run(None, {model.get_inputs()[0].name: features[None, None]})[0][0]
        out.append(expit(logits))
    return np.array(out)


def sure(result):
    return int(result[:, [0, 1, 2, 3, 12]].max() * 100 + 0.5)


def read(source):
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", wavfile.WavFileWarning)
        rate, samples = wavfile.read(source)
    if rate != RATE or samples.ndim != 1 or samples.dtype != np.int16:
        raise ValueError(source)
    return samples.astype(float) / 32768


def say(folder, voice, words):
    key = hashlib.sha256((voice + words).encode()).hexdigest()[:16]
    path = folder / (key + ".wav")
    if not path.exists():
        subprocess.run(
            [
                "say",
                "-v",
                voice,
                "-o",
                str(path),
                "--file-format=WAVE",
                "--data-format=LEI16@16000",
                words,
            ],
            check=True,
        )
    x = read(path)
    first, last = np.flatnonzero(x)[[0, -1]]
    return x[first : last + 1]


def level(x):
    return np.sqrt(np.max(signal.convolve(x * x, np.ones(1600) / 1600, mode="valid")))


def controls(directory, folder):
    for kind, name in ESC:
        x = read(directory / name)
        # One second around the largest sample. No selection by classifier.
        start = np.clip(abs(x).argmax() - RATE // 2, 0, len(x) - RATE)
        yield kind, x[start : start + RATE]
    # Speech over a simulated TV speaker. A real voice class, but not a request.
    x = say(folder, "Tessa", "Today in sport, the home team won.")
    x = signal.sosfilt(signal.butter(3, [250, 4500], "bandpass", fs=RATE, output="sos"), x)
    yield "TV", x + 0.40 * np.roll(x, 880) + 0.2 * np.roll(x, 2040)
    # Original synthetic plucked chord for the music control.
    t = np.arange(RATE * 2) / RATE
    y = np.zeros_like(t)
    for i, f in enumerate([196, 246.94, 293.66, 392, 493.88]):
        u = np.maximum(0, t - i * 0.26)
        y += np.sin(2 * np.pi * f * u) * np.exp(-4 * u) * (1 - np.exp(-300 * u))
    yield "music", y


def pieces(directory, folder):
    cases = [(v, say(folder, v, w)) for v, w in VOICES]
    cases.extend(controls(directory, folder))
    for i, (label, x) in enumerate(cases):
        x = np.pad(x / level(x), (4800, 3200))
        # Keep the identical room waveform for all levels of each sound.
        room = np.random.default_rng(411 + i).normal(size=len(x)) * 10 ** (-66 / 20)
        for db in LEVELS:
            samples = room + x * 10 ** (db / 20)
            assert max(abs(samples)) < 1
            yield label, db, np.rint(samples * 32768).astype("<i2")


def compare(m, pcm):
    signal = pcm.astype("f4")
    peak = np.abs(signal).max()
    power = np.float32(np.sum(pcm.astype("i8") ** 2))
    gain = 1
    if power:
        rms = np.sqrt(power / np.float32(len(pcm)))
        gain = min(32768 / peak, np.clip(64 / rms, 1, 2))
    return sure(scores(m, signal)), sure(scores(m, signal * np.float32(gain)))


def extra(m, directory, folder):
    # Same ten voices in three different rooms. Keep the level at -54.
    fresh = [
        ("Daniel", "How much?"),
        ("Samantha", "Thanks."),
        ("Karen", "No, thanks."),
        ("Rishi", "Tomorrow."),
        ("Tessa", "Yes."),
        ("Fred", "Okay."),
        ("Moira", "Will it rain?"),
        ("Flo (English (UK))", "Stop."),
        ("Eddy (English (US))", "Go."),
        ("Grandpa (English (US))", "Soon?"),
    ]
    rng = np.random.default_rng(524)
    for voice, words in fresh:
        x = say(folder, voice, words)
        x = np.pad(x / level(x) * 10 ** (-54 / 20), (4800, 3200))
        room = rng.normal(size=len(x))
        for db in [-66, -60, -56]:
            pcm = np.rint((x + room * 10 ** (db / 20)) * 32768).astype("<i2")
            print("extra", "speech", db, *compare(m, pcm))
    for db in LEVELS:
        pcm = np.rint(rng.normal(size=24000) * 10 ** (db / 20) * 32768).astype("<i2")
        print("extra", "static", db, *compare(m, pcm))
    # Eight other recordings from each of eight non-speech categories.
    with (directory.parent / "list.csv").open() as f:
        rows = list(csv.reader(f))
    for kind in (
        "keyboard_typing",
        "door_wood_knock",
        "door_wood_creaks",
        "mouse_click",
        "engine",
        "vacuum_cleaner",
        "washing_machine",
        "footsteps",
    ):
        names = sorted(
            row[0] for row in rows if row[1] == kind and row[0] not in dict(ESC).values()
        )
        for name in names[:8]:
            x = read(directory / name)
            start = np.clip(abs(x).argmax() - RATE // 2, 0, len(x) - RATE)
            x = x[start : start + RATE]
            x = np.pad(x / level(x), (4800, 3200))
            for db in LEVELS[2:]:
                room = rng.normal(size=len(x)) * 10 ** (-66 / 20)
                pcm = (
                    np.rint((x * 10 ** (db / 20) + room) * 32768).clip(-32768, 32767).astype("<i2")
                )
                print("extra", kind, db, *compare(m, pcm))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("model", type=Path)
    parser.add_argument("esc16", type=Path)
    parser.add_argument("scratch", type=Path)
    parser.add_argument("--extra", action="store_true")
    parser.add_argument(
        "--export-pcm",
        action="store_true",
        help="Save the forty 16 kHz mono S16LE inputs for the Rust somebody_in example",
    )
    args = parser.parse_args()
    args.scratch.mkdir(parents=True, exist_ok=True)
    model = engine(args.model)
    print("case dBFS before after")
    for label, db, pcm in pieces(args.esc16, args.scratch):
        if args.export_pcm:
            with (args.scratch / f"{label}{db}.raw").open("xb") as output:
                output.write(pcm.tobytes())
        print(label, db, *compare(model, pcm))
    if args.extra:
        extra(model, args.esc16, args.scratch)


if __name__ == "__main__":
    main()
