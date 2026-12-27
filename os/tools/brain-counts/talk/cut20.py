"""Measure a possible speaker boundary on synthetic joined audio only."""

import argparse
import hashlib
import itertools
import json
import wave
from pathlib import Path

import noisy12 as kitchen
import numpy as np
import onnxruntime as ort

MODEL = "3dspeaker_speech_campplus_sv_en_voxceleb_16k.onnx"
DIGEST = "357a834f702b80161e5b981182c038e18553c1f2ca752ed6cec2052365d4129b"
RATE, FRAME, SHIFT = 16000, 400, 160
LEAST, ASKED = 24000, 28800
DIFFERENT_BELOW = 0.30


def read(path):
    with wave.open(str(path), "rb") as stream:
        assert stream.getnchannels() == 1 and stream.getsampwidth() == 2
        source = stream.getframerate()
        pcm = np.frombuffer(stream.readframes(stream.getnframes()), dtype="<i2")
    return (
        np.interp(
            np.arange(0, len(pcm), source / RATE), np.arange(len(pcm)), pcm
        ).astype(np.float32)
        / 32768
    )


def mel(hz):
    return 1127 * np.log1p(hz / 700)


class Voices:
    """Mirror the lamp's filter banks and compare two fresh prints in memory."""

    def __init__(self, folder):
        model = folder / MODEL
        with model.open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != DIGEST:
                raise ValueError("Wrong CAM++ weights")
        opts = ort.SessionOptions()
        opts.intra_op_num_threads = opts.inter_op_num_threads = 1
        self.session = ort.InferenceSession(
            str(model), opts, providers=["CPUExecutionProvider"]
        )
        self.window = (np.hanning(FRAME) ** 0.85).astype(np.float32)
        step = (mel(8000) - mel(20)) / 81
        bins = (mel(np.arange(256) * RATE / 512) - mel(20)) / step
        self.filters = np.maximum(0, 1 - abs(bins[:, None] - np.arange(1, 81))).astype(
            np.float32
        )

    def vector(self, pcm):
        x = np.lib.stride_tricks.sliding_window_view(pcm, FRAME)[::SHIFT].copy()
        x -= x.mean(axis=1, keepdims=True)
        x[:, 1:] -= 0.97 * x[:, :-1]
        x[:, 0] *= 0.03
        power = abs(np.fft.rfft(x * self.window, 512, axis=1)[:, :256]) ** 2
        banks = np.log(np.maximum(power @ self.filters, np.finfo(np.float32).eps))
        banks -= banks.mean(axis=0)
        v = self.session.run(None, {"x": banks[None].astype(np.float32)})[0][0]
        return v / np.linalg.norm(v)


def quietest(pcm):
    """Pick one gap in a two-sentence test clip. Do not use its labels."""
    if len(pcm) < FRAME:
        return None
    frames = np.lib.stride_tricks.sliding_window_view(pcm, FRAME)[::SHIFT]
    energy = np.maximum(np.mean(frames**2, axis=1), np.finfo(np.float32).eps)
    log = np.log(energy)
    # Two populations of frame energies, learnt independently for each clip.
    lo, hi = log.min(), log.max()
    while lo < hi:
        quiet = log < (lo + hi) / 2
        if quiet.all() or not quiet.any():
            return None
        a, b = log[quiet].mean(), log[~quiet].mean()
        if (a, b) == (lo, hi):
            break
        lo, hi = a, b
    else:
        return None
    # Interior gaps only. Prefer sustained quiet to one quiet frame.
    edges = np.flatnonzero(np.diff(quiet.astype(int))) + 1
    gaps = []
    for i, j in itertools.pairwise(edges):
        if quiet[i]:
            weight = 1 / energy[i:j]
            frame = np.average(np.arange(j - i), weights=weight) + i
            gaps.append((weight.sum(), int(frame * SHIFT + FRAME // 2)))
    return max(gaps)[1] if gaps else None


def compare(voices, pcm):
    """No label, clock, transcript, file name or other clip reaches this step."""
    at = quietest(pcm)
    if at is None:
        return None, None
    left, right = pcm[max(0, at - ASKED) : at], pcm[at : at + ASKED]
    if min(len(left), len(right)) < LEAST:
        return at, None
    return at, float(voices.vector(left) @ voices.vector(right))


def calibrate(voices, folder):
    """Two class means for this synthesizer only. No trial voices or lines."""
    for name, expected in kitchen.SHA256.items():
        with (folder / name).open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != expected:
                raise ValueError(f"Unexpected model file {name}")
    model = kitchen.PiperVoice.load(folder / kitchen.MODEL)

    def example(number, words, first):
        x = kitchen.speech(model, number, words)
        y = np.interp(np.arange(0, len(x), kitchen.RATE / RATE), np.arange(len(x)), x)
        margin = RATE * 3 // 10
        piece = (
            np.pad(y, (margin, 0))[-ASKED:] if first else np.pad(y, (0, margin))[:ASKED]
        )
        return voices.vector(piece.astype(np.float32))

    a, b = [], []
    for speaker in range(20, 60):
        a.append(
            example(
                speaker, "Can you explain what happens to the trees in autumn?", True
            )
        )
        b.append(
            example(speaker, "I think it's on the bookshelf in the living room.", False)
        )
    scores = np.array(a) @ np.array(b).T
    same = scores.diagonal()
    different = scores[~np.eye(len(a), dtype=bool)]
    return float(different.mean()), float(same.mean())


def predict(voices, pcm, means):
    at, score = compare(voices, pcm)
    if score is None:
        return at, score, False, False
    # A fresh pair at the service's existing "different" boundary, then
    # the nearest of the synthetic cohort's two means. Neither mutates history.
    different, same = means
    return (
        at,
        score,
        score < DIFFERENT_BELOW,
        abs(score - different) < abs(score - same),
    )


def split(path, at, folder):
    """Keep the entire source at its native sample rate, once, in order."""
    folder.mkdir(parents=True, exist_ok=True)
    with wave.open(str(path), "rb") as source:
        rate = source.getframerate()
        first = round(at * rate / RATE)
        for side, count in (("first", first), ("second", source.getnframes() - first)):
            data = source.readframes(count)
            with wave.open(str(folder / f"{path.stem}-{side}.wav"), "wb") as target:
                target.setparams((1, 2, rate, 0, "NONE", ""))
                target.writeframes(data)


def report(voices, folder, means, pieces):
    for name in ("voice20", "same20"):
        counts = np.zeros((2, 3), dtype=int)
        short = 0
        for case in json.loads((folder / (name + ".json")).read_text()):
            pcm = read(folder / case["wav"])
            at, score, raw, learned = predict(voices, pcm, means)
            a, b = case["lines"]
            if score is None:
                short += 1
                print(case["id"], "no comparison")
                continue
            ms = at * 1000 / RATE
            off = max(0, a["to"] - ms, ms - b["from"])
            for k, cut in enumerate((raw, learned)):
                if cut:
                    if pieces:
                        split(
                            folder / case["wav"],
                            at,
                            folder / "pieces" / ("raw", "cohort")[k],
                        )
                    counts[k] += [1, off == 0, off <= FRAME * 1000 / RATE]
            print(
                case["id"],
                f"{a['to']}..{b['from']} ms, {ms:.1f} ms, miss {off:.1f} ms, {score:.4f}",
                "raw" if raw else "-",
                "cohort" if learned else "-",
            )
        print(name, "abstained for lack of audio", short)
        for mode, (total, exact, near) in zip(("raw", "cohort"), counts):
            print(
                name,
                mode,
                "cuts",
                total,
                "in gap",
                exact,
                "in or within one frame",
                near,
            )


def noisy(voices, folder, means):
    # Give only the enclosing region of the original mix. The intermediate
    # boundary, background radio and kitchen are untouched.
    cases = json.loads((folder / "noisy12.json").read_text())
    case = next(c for c in cases if c["id"] == "noise-04-plain")
    a, b = [line for line in case["lines"] if line["role"] != "radio"][2:4]
    start, stop = a["from"] - 300, b["to"] + 300
    pcm = read(folder / case["wav"])[start * 16 : stop * 16]
    at, score, raw, learned = predict(voices, pcm, means)
    print(
        case["id"],
        a["to"],
        b["from"],
        None if at is None else start + at / 16,
        score,
        raw,
        learned,
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("speaker_dir", type=Path)
    parser.add_argument("piper_dir", type=Path)
    parser.add_argument("folders", type=Path, nargs="+")
    parser.add_argument(
        "--noisy",
        action="append",
        type=Path,
        help="Directory containing the original noisy12.json and noisy/",
    )
    parser.add_argument(
        "--pieces",
        action="store_true",
        help="Save both halves of each proposed cut under the suite's pieces/ directory",
    )
    args = parser.parse_args()
    voices = Voices(args.speaker_dir)
    means = calibrate(voices, args.piper_dir)
    print("Calibration cosine means, different then same", means)
    for folder in args.folders:
        print(folder)
        report(voices, folder, means, args.pieces)
    for path in args.noisy or []:
        print(path)
        noisy(voices, path, means)
