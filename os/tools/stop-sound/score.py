"""What `pai-stop` was given while a stop word was played over the lamp's own voice: numbers only.

    python3 score.py PLAYS.tsv AFTER.jsonl [--before BEFORE.jsonl] [--word WORD.wav] [--clips DIR]

PLAYS.tsv   a line a word: name<TAB>start_us<TAB>duration_us, on the lamp's own clock, the one the
            recording's headers have (`at_us`). Good to 0.2 s, and at least 4 s after
            the word before it, which `found` would be measured against.
AFTER.jsonl `pai-bus record DIR mic2/audio --seconds N`: after the canceller, what `pai-stop` hears.
--before    the same from before the canceller, in the same shape, or a WAV that begins with AFTER.
--word      the sound that was played (16 kHz, one channel, 16 bits; `NAME=FILE` for one word's own,
            may be given often): whether it can be found in each recording.
--clips     each word with 3 s before it and 3 s after it as a WAV, for `pai-name check`, with
            stop.onnx as name.onnx, which prints the highest score.

For each word:
  lost      blocks missing by their count. pai-stop forgets its last 2 s at one, and logs nothing.
  late      blocks sent 0.5 s or more after the one before: it forgets at one as well.
  floor     the middle 100 ms level of the 2 s before the word, dBFS: the lamp's voice as it is left.
  word      the loudest 250 ms from the word's start to 0.5 s after its end, dBFS.
  found     how much stronger the played sound itself is found at the word than anywhere in the
            2.5 s before it, in dB. With a computer's "Stop" laid over a
            computer's story in invented rooms: 2 at most with no word there, 4 to 19 with one as loud
            as the voice or down to 12 dB under it (2 in one of 18), and no telling at 18 dB under.
Reading it: lost or late over 0, the word may have been thrown away. Found before the canceller and
not after, the canceller took it. Found in both, the model missed a word it was given. In neither,
the lamp's own voice covered it at the microphone.
"""

import argparse
import base64
import json
import sys
import wave
from pathlib import Path

import numpy as np

RATE = 16_000
GAP_US = 500_000


def recording(path):
    """The sound with lost blocks as silence, each block's (sample, at_us), and where it broke."""
    if path.endswith(".wav"):
        return wav(path), None, []
    parts, marks, breaks, at, last, last_us = [], [], [], 0, None, None
    for row in map(json.loads, open(path, encoding="utf-8")):
        if "payload_b64" not in row:
            continue
        head, _, samples = base64.b64decode(row["payload_b64"]).partition(b"\n")
        header, at_us = json.loads(head), row["header"]["at_us"]
        if (header["sample_rate"], header["channels"], header["sample_format"]) != (RATE, 1, "S16LE"):
            raise SystemExit(f"{path}: not 16 kHz, one channel, S16LE")
        block = np.frombuffer(samples, "<i2")
        if last is not None and header["sequence"] != last + 1:
            missing = max(header["sequence"] - last - 1, 0)
            breaks.append((at_us, "lost", missing))
            parts.append(np.zeros(missing * len(block), "<i2"))
            at += missing * len(block)
        elif last_us is not None and at_us - last_us >= GAP_US:
            breaks.append((at_us, "late", 1))
        marks.append((at, at_us))
        parts.append(block)
        at += len(block)
        last, last_us = header["sequence"], at_us
    if not parts:
        raise SystemExit(f"{path}: no sound in it")
    return np.concatenate(parts).astype(np.float64), np.array(marks), breaks


def wav(path):
    with wave.open(path) as file:
        if (file.getframerate(), file.getnchannels(), file.getsampwidth()) != (RATE, 1, 2):
            raise SystemExit(f"{path}: not 16 kHz, one channel, 16 bits")
        return np.frombuffer(file.readframes(file.getnframes()), "<i2").astype(np.float64)


def level(sound, ms):
    """The level of each `ms` of it, in dBFS."""
    size = RATE * ms // 1000
    whole = sound[: len(sound) // size * size].reshape(-1, size)
    return 20 * np.log10(np.sqrt((whole**2).mean(axis=1)) / 32768 + 1e-6)


def match(sound, word):
    """How strongly the played word is in each place of the sound: a matched search, every pitch weighed alike."""
    size = 1 << int(np.ceil(np.log2(len(sound) + len(word))))
    here, played = np.fft.rfft(sound, size), np.fft.rfft(word, size)
    pitch = np.fft.rfftfreq(size, 1 / RATE)
    # Weighed by the sound's own spectrum, smoothed, so the lamp's voice counts least where it is loudest.
    wide = max(int(50 * size / RATE), 1)
    own = np.convolve(np.abs(here) ** 2, np.ones(wide) / wide, "same") + 1e-9
    found = np.fft.irfft(np.where((pitch > 200) & (pitch < 6000), here * np.conj(played) / own, 0), size)
    found = found[: len(sound)] ** 2
    # An echoing room spreads it over some 20 ms.
    return np.convolve(found, np.ones(RATE // 50), "same")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("plays")
    p.add_argument("after")
    p.add_argument("--before")
    p.add_argument("--word", action="append", default=[])
    p.add_argument("--clips")
    a = p.parse_args()
    words = dict(w.split("=", 1) if "=" in w else ("", w) for w in a.word)
    words = {name: wav(path) for name, path in words.items()}
    sides = [("after", *recording(a.after))]
    if a.before:
        sound, marks, breaks = recording(a.before)
        sides.insert(0, ("before", sound, sides[0][2] if marks is None else marks, breaks))
    print("word\tside\tlost\tlate\tfloor\tword\tfound")
    for row in open(a.plays, encoding="utf-8"):
        if not row.strip() or row.startswith("#"):
            continue
        name, start_us, for_us = row.rstrip("\n").split("\t")[:3]
        start_us, for_us = int(start_us), int(for_us)
        for side, sound, marks, breaks in sides:
            near = int(np.searchsorted(marks[:, 1], start_us, "right")) - 1
            if near < 0 or start_us > marks[-1, 1]:
                print(f"{name}\t{side}\tnot in the recording")
                continue
            start = int(marks[near, 0] + (start_us - marks[near, 1]) * RATE // 1_000_000)
            end = start + for_us * RATE // 1_000_000
            # pai-stop looks back 2 s: what broke there counts too.
            hit = [b for b in breaks if start_us - 2_000_000 <= b[0] <= start_us + for_us + 500_000]
            lost, late = (sum(b[2] for b in hit if b[1] == kind) for kind in ("lost", "late"))
            before, word = sound[max(start - 2 * RATE, 0) : start], sound[start : end + RATE // 2]
            floor = f"{np.median(level(before, 100)):.1f}" if len(before) >= RATE // 10 else "-"
            top = f"{level(word, 250).max():.1f}" if len(word) >= RATE // 4 else "-"
            found = "-"
            played = words.get(name, words.get(""))
            if played is not None:
                first = max(start - 3 * RATE, 0)
                strong = match(sound[first : end + RATE], played)
                near, apart = strong[max(start - RATE // 4 - first, 0) :], strong[: max(start - RATE // 2 - first, 0)]
                if len(apart) >= RATE and len(near):
                    found = f"{10 * np.log10(near.max() / apart.max()):.1f}"
            print(f"{name}\t{side}\t{lost}\t{late}\t{floor}\t{top}\t{found}")
            if a.clips:
                Path(a.clips).mkdir(parents=True, exist_ok=True)
                clip = sound[max(start - 3 * RATE, 0) : end + 3 * RATE].astype("<i2")
                with wave.open(str(Path(a.clips) / f"{name}-{side}.wav"), "wb") as out:
                    out.setparams((1, 2, RATE, 0, "NONE", ""))
                    out.writeframes(clip.tobytes())


if __name__ == "__main__":
    sys.exit(main())
