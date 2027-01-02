"""How much of the lamp's own voice is left, on a recorded pair.

    python pair.py PAIR_DIR WORK_DIR [--mic mic2] [--from S] [--to S]

PAIR_DIR is what os/tools/echo-pair wrote: story.wav (24 kHz, what the speaker
was given), mic1.pcm and mic2.pcm (16 kHz, before any canceller), times.tsv.

It lines the story up with the microphone, writes WORK_DIR/pair-MIC.mic.pcm,
.ref24.pcm and .ref16.pcm in the form cancel.py reads, and prints, over the
stretch named (where nobody but the lamp speaks):

    late    how late the story arrives, second by second (the clocks' drift, the
            board's steps), and how much of the microphone it explains
    fit     what one fixed filter of 13, 52, 100 and 200 ms can take away at best,
            fitted to the whole stretch, and fitted anew each second
"""

from __future__ import annotations

import argparse
import wave
from pathlib import Path

import numpy as np
from scipy.signal import coherence, resample_poly
from scipy.linalg import solve_toeplitz

RATE = 16_000


def late(mic: np.ndarray, ref: np.ndarray, most: int) -> tuple[int, float]:
    """The lag of the best whitened match, in samples, and how far it stands out."""
    n = 1 << int(np.ceil(np.log2(len(mic) + most)))
    z = np.fft.rfft(mic, n) * np.conj(np.fft.rfft(ref, n))
    c = np.fft.irfft(z / (np.abs(z) + 1e-9), n)[:most]
    k = int(np.abs(c).argmax())
    return k, float(abs(c[k]) / np.abs(c).mean())


def fitted(mic: np.ndarray, ref: np.ndarray, taps: int) -> float:
    """dB of the microphone the best fixed filter of this many taps leaves."""
    n = 1 << int(np.ceil(np.log2(2 * len(mic))))
    r = np.fft.rfft(ref, n)
    auto = np.fft.irfft(np.abs(r) ** 2, n)[:taps]
    cross = np.fft.irfft(np.fft.rfft(mic, n) * np.conj(r), n)[:taps]
    auto[0] *= 1 + 1e-4
    h = solve_toeplitz(auto, cross)
    left = mic - np.fft.irfft(np.fft.rfft(h, n) * r, n)[: len(mic)]
    return float(10 * np.log10((left[taps:] ** 2).mean() / (mic[taps:] ** 2).mean()))


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("pair", type=Path)
    p.add_argument("work", type=Path)
    p.add_argument("--mic", default="mic2")
    p.add_argument("--from", dest="first", type=float, default=2.0)
    p.add_argument("--to", dest="last", type=float, default=19.0)
    a = p.parse_args()
    a.work.mkdir(parents=True, exist_ok=True)
    mic = np.fromfile(a.pair / f"{a.mic}.pcm", "<i2").astype(np.float64)
    with wave.open(str(a.pair / "story.wav")) as w:
        assert w.getframerate() == 24_000
        story = np.frombuffer(w.readframes(w.getnframes()), "<i2").astype(np.float64)
    ref = resample_poly(story, 2, 3)
    # Where the story begins in the recording: over its first 20 s, then 60 ms earlier, as a canceller is given it.
    began, stands = late(mic[: 40 * RATE], ref[: 20 * RATE], 15 * RATE)
    begin = max(0, began - int(0.06 * RATE))
    mic = mic[begin:]
    n = min(len(mic), len(ref) + RATE)
    mic, ref = mic[:n], np.pad(ref, (0, max(0, n - len(ref))))[:n]
    print(f"story begins {began / RATE:.3f} s into the recording ({stands:.0f} times the mean)")
    (a.work / f"{a.mic}.cut").write_text(str(begin))
    save = lambda kind, x: np.clip(np.round(x), -32768, 32767).astype("<i2").tofile(a.work / f"pair-{a.mic}.{kind}.pcm")  # noqa: E731
    save("mic", mic), save("ref16", ref)
    save("ref24", np.pad(story, (0, max(0, n * 3 // 2 - len(story))))[: n * 3 // 2])

    s = slice(int(a.first * RATE), int(a.last * RATE))
    m, r = mic[s], ref[s]
    db = lambda x: 10 * np.log10((x**2).mean() / 32768**2 + 1e-12)  # noqa: E731
    quiet = np.fromfile(a.pair / f"{a.mic}.pcm", "<i2").astype(np.float64)[RATE : max(2 * RATE, begin - RATE // 2)]
    print(f"microphone: {db(m):.1f} dBFS with the lamp speaking, {db(quiet):.1f} before; loudest sample {np.abs(m).max() / 32768:.2f}")
    print("late, ms, second by second:", " ".join(f"{late(mic[k : k + RATE], ref[k : k + RATE], 4000)[0] / 16:.1f}" for k in range(s.start, s.stop - RATE, RATE)))
    lag = late(m, r, 4000)[0]
    f, c = coherence(m[lag:], r[: len(r) - lag], RATE, nperseg=2048)
    print("explained by the story (coherence):", " ".join(f"{lo}-{hi}Hz {c[(f >= lo) & (f < hi)].mean():.2f}" for lo, hi in ((150, 500), (500, 1000), (1000, 2000), (2000, 4000), (4000, 7500))))
    for ms in (13, 52, 100, 200):
        taps = ms * 16 + 60 * 16
        anew = [fitted(mic[k : k + RATE], ref[k : k + RATE], taps) for k in range(s.start, s.stop - RATE, RATE)] if ms <= 52 else []
        print(f"best fixed filter, {ms} ms: {fitted(m, r, taps):.1f} dB" + (f"; fitted anew each second: {np.median(anew):.1f} dB" if anew else ""))


if __name__ == "__main__":
    main()
