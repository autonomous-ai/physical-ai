#!/usr/bin/env python3
"""Compare the delivery of the same words, on the recording Mac only.

    python3 -B -I feeling_pairs.py check REFERENCES
    python3 -B -I feeling_pairs.py read REFERENCES CLIPS PLAIN

REFERENCES/{1,2,3} each hold plain.wav, repeat.wav and one WAV for
each of STYLES. See feeling_pairs.md. No evaluation replies in controls.
CLIPS and PLAIN hold feeling-01.wav through feeling-10.wav, paired by
words, voice, model, volume, rate and phrase split. No answer key or
other reader's marks are inputs. Only after the controls pass may this
read the ten. Plain is a measured result. Uncertainty is always '?'.
"""
import argparse
import hashlib
import wave
from pathlib import Path

import numpy as np

# Keep distinct acoustic centers. Only the held-out control groups directions.
CONTROL_GROUP = {
    "happy": "glad", "excited": "glad",
    "amused": "amused", "playful": "amused",
    "sad": "sad",
}
STYLES = tuple(CONTROL_GROUP)
RATE = 24_000
FRAME, STEP = 1200, 240       # 50 ms and 10 ms at the speaker
MIN_LAG, MAX_LAG = RATE // 450, RATE // 65


def samples(path):
    with wave.open(str(path), "rb") as f:
        if (f.getnchannels(), f.getframerate(), f.getsampwidth()) != (1, RATE, 2):
            raise ValueError
        n = f.getnframes()
        raw = f.readframes(n)
    if len(raw) != n * 2:
        raise ValueError
    return np.frombuffer(raw, dtype="<i2").astype(float) / 32768


def periods(frames):
    """First strong local minimum of normalized squared difference, in samples."""
    # Use the same number of sample pairs at each lag. FFT gives the cross term.
    width = FRAME - MAX_LAG
    powers = np.pad((frames ** 2).cumsum(axis=1), ((0, 0), (1, 0)))
    shifted = powers[:, width:] - powers[:, :MAX_LAG + 1]
    a = np.fft.rfft(frames[:, :width], n=2048)
    b = np.fft.rfft(frames, n=2048)
    cross = np.fft.irfft(a.conj() * b, n=2048)[:, :MAX_LAG + 1]
    diff = np.maximum(0, shifted[:, :1] + shifted - 2 * cross)
    norm = np.ones_like(diff)
    norm[:, 1:] = diff[:, 1:] * np.arange(1, MAX_LAG + 1) / np.maximum(
        diff[:, 1:].cumsum(axis=1), 1e-12)
    lo, mid, hi = norm[:, :-2], norm[:, 1:-1], norm[:, 2:]
    trough = (mid < 0.15) & (mid < lo) & (mid <= hi)
    trough[:, :MIN_LAG - 1] = False
    i = np.flatnonzero(trough.any(axis=1))
    j = trough[i].argmax(axis=1)
    shift = (lo[i, j] - hi[i, j]) / (2 * (lo[i, j] + hi[i, j] - 2 * mid[i, j]))
    return j + 1 + shift


def features(x):
    """Pitch, pitch span, inverse duration and digital level on a log scale."""
    x = np.trim_zeros(x)
    if len(x) < FRAME:
        raise ValueError
    x = x - np.median(x)
    # Trim on a separate 10 ms grid before estimating pitch. Otherwise
    # silence pads the first/last 50 ms frames and changes the pitch range.
    short = np.pad(x, (0, -len(x) % STEP)).reshape(-1, STEP)
    power = np.mean(short ** 2, axis=1)
    if power.max() <= 0:
        raise ValueError
    floor = power.max() * 1e-4
    heard = np.flatnonzero(power >= floor)
    span = x[heard[0]*STEP:(heard[-1]+1)*STEP]
    if len(span) < FRAME:
        raise ValueError
    frames = np.lib.stride_tricks.sliding_window_view(span, FRAME)[::STEP]
    active = np.flatnonzero(np.mean(frames ** 2, axis=1) >= floor)
    if len(active) < 10:
        raise ValueError
    lags = np.concatenate([periods(frames[active[i:i+128]]) for i in range(0, len(active), 128)])
    if len(lags) < 10:
        raise ValueError
    low, pitch, high = np.percentile(12 * np.log2(RATE / lags), [10, 50, 90])
    return np.array([pitch, high - low, -np.log(len(span)), 10*np.log10(np.mean(span ** 2))])


def delta(directed, plain):
    return difference(features(samples(directed)), features(samples(plain)))


def difference(directed, plain):
    # With identical words a shorter utterance is faster. Keep internal pauses.
    change = directed - plain
    change[2] = 100 * np.expm1(change[2])
    return change


def label(change, references):
    """Nearest average control in standardized coordinates, including plain."""
    scale = np.std(references.reshape(-1, 4), axis=0)
    if np.any(scale <= 0):
        return "?"
    centers = np.vstack([references.mean(axis=0), np.zeros(4)])
    dist = np.linalg.norm((centers - change) / scale, axis=1)
    closest = np.flatnonzero(np.isclose(dist, dist.min()))
    if len(closest) != 1:
        return "?"
    return (STYLES + ("plain",))[closest[0]]


def control(refs, repeats):
    right = plain = 0
    for i, row in enumerate(refs):
        training = np.delete(refs, i, axis=0)
        for value, expected in zip(row, STYLES):
            predicted = label(value, training)
            right += CONTROL_GROUP.get(predicted) == CONTROL_GROUP[expected]
        plain += label(repeats[i], training) == "plain"
    return right, plain


def measured(path, seen):
    """Check and measure the same samples. Ignore metadata and zero padding."""
    try:
        sound = np.trim_zeros(samples(path))
        if not len(sound):
            return None
        key = hashlib.sha256(sound.tobytes()).digest()
        if key in seen:
            raise SystemExit("Repeated sound. No prediction.")
        seen.add(key)
        return features(sound)
    except (OSError, ValueError, EOFError, wave.Error):
        return None


def measure(folder, clips=None, plain=None):
    seen = set()
    controls = []
    for n in range(1, 4):
        group = folder / str(n)
        base, *takes = [measured(group / (name + ".wav"), seen)
                        for name in ("plain", *STYLES, "repeat")]
        if base is None or any(take is None for take in takes):
            raise SystemExit("Incomplete controls. No prediction.")
        controls.append([difference(take, base) for take in takes])
    rows = np.array(controls)
    refs = rows[:, :-1]
    right, neutral = control(refs, rows[:, -1])
    print(f"controls {right}/15 directed, {neutral}/3 plain")
    if right < 14 or neutral != 3:
        raise SystemExit("Control missed. No prediction.")
    if clips is None:
        return
    cases = [f"feeling-{n:02}" for n in range(1, 11)]
    pairs = [(measured(clips / (case + ".wav"), seen), measured(plain / (case + ".wav"), seen))
             for case in cases]
    print("case pitch_st range_st speed_pct level_dB estimate")
    for case, (take, base) in zip(cases, pairs):
        if take is None or base is None:
            print(case, "? ? ? ? ?")
            continue
        change = difference(take, base)
        print(case, *(f"{d:+.2f}" for d in change), label(change, refs))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_subparsers(dest="mode", required=True)
    for mode in ("check", "read"):
        sub = modes.add_parser(mode)
        sub.add_argument("references", type=Path)
        if mode == "read":
            sub.add_argument("clips", type=Path)
            sub.add_argument("plain", type=Path)
    args = parser.parse_args()
    if args.mode == "check":
        measure(args.references)
    else:
        measure(args.references, args.clips, args.plain)
