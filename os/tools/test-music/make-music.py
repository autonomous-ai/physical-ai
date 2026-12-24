#!/usr/bin/env python3
"""A tune the team may play beside a lamp, made from nothing but this file.

  python3 make-music.py OUT.wav

It writes 96 s of piano, bass and light drums at 100 beats a minute (44.1 kHz,
mono, 16-bit), the same bytes on every run with the same numpy. The tune is
original, written here as chords and notes; no recording, sample or sound font
is used, so there is nobody to ask before it is played, recorded or sent.

Piano leads on purpose: through lamp-52e6's microphone a piano held over the
music bar and an upbeat track did not (`skills/music-sway/skill.toml`).
Needs numpy. The WAV is a build artifact and is not committed.
"""
import sys
import wave

import numpy as np

RATE = 44_100
BEAT = 60 / 100
BARS = 40
# One chord a bar: its bass note, then the piano's voicing (MIDI numbers).
VERSE = [(38, (53, 57, 60, 64)), (43, (53, 57, 59, 64)), (36, (52, 55, 59, 62)), (45, (52, 55, 60, 64))]
LIFT = [(41, (52, 57, 60, 64)), (43, (53, 57, 59, 62)), (40, (50, 55, 59, 62)), (45, (52, 55, 59, 60))]
# The melody by bar, as (beat, note, beats held).
TUNES = {
    "a": [[(0, 69, 1), (1.5, 72, .5), (2, 74, 1.5)], [(0, 71, 1.5), (2, 67, 1), (3, 69, 1)],
          [(0, 67, 1), (1, 64, .5), (1.5, 67, 1.5), (3.5, 71, .5)], [(0, 72, 2), (2.5, 69, .5), (3, 67, 1)]],
    "b": [[(0, 76, 1.5), (1.5, 74, .5), (2, 72, 2)], [(0, 74, 1), (1, 71, 1), (2.5, 67, 1.5)],
          [(.5, 71, .5), (1, 74, 1), (2, 79, 1.5), (3.5, 76, .5)], [(0, 76, 1), (1.5, 72, 2), (3.5, 69, .5)]],
}


def hz(note):
    return 440 * 2 ** ((note - 69) / 12)


def piano(note, beats, loud):
    """Partials a little sharp of whole multiples, the high ones gone first, and a soft knock of the hammer."""
    seconds = min(beats * BEAT + 0.9, 3.5)
    t = np.arange(int(seconds * RATE)) / RATE
    f, out = hz(note), np.zeros_like(t)
    for n in range(1, 13):
        partial = n * f * np.sqrt(1 + 0.0004 * n * n)
        if partial > 9_000:
            break
        fade = np.exp(-t * (0.9 + 0.55 * n) * (f / 260) ** 0.4)
        for apart in (-0.0004, 0.0004):
            out += np.sin(2 * np.pi * partial * (1 + apart) * t + n) * fade / n ** 1.25
    out *= np.minimum(1, t / 0.003)
    held = beats * BEAT
    out *= np.where(t < held, 1, np.exp(-(t - held) * 9))
    return loud * out


def bass(note, beats, loud):
    t = np.arange(int(beats * BEAT * RATE)) / RATE
    out = sum(np.sin(2 * np.pi * hz(note) * n * t) * np.exp(-t * (1.6 + n)) / n ** 1.4 for n in range(1, 7))
    return loud * out * np.minimum(1, t / 0.006) * np.minimum(1, (t[-1] - t) / 0.03)


def drum(kind, noise, loud):
    if kind == "kick":
        t = np.arange(int(0.28 * RATE)) / RATE
        return loud * np.sin(2 * np.pi * (48 * t + 5.5 * (1 - np.exp(-t * 32)))) * np.exp(-t * 13)
    length, fade = (0.20, 24) if kind == "brush" else (0.06, 85)
    t = np.arange(int(length * RATE)) / RATE
    hiss = noise.standard_normal(len(t))
    hiss = np.diff(hiss, prepend=0) if kind == "hat" else np.convolve(hiss, np.ones(4) / 4, "same")
    return loud * hiss * np.exp(-t * fade)


def tune():
    noise = np.random.default_rng(12_464)
    out = np.zeros(int((BARS * 4 * BEAT + 4) * RATE))

    def lay(bar, beat, sound):
        at = int((bar * 4 + beat) * BEAT * RATE)
        out[at:at + len(sound)] += sound[:len(out) - at]

    for bar in range(BARS):
        part = bar // 8
        last = bar == BARS - 1
        root, chord = (LIFT if part in (2, 3) and bar % 8 < 4 else VERSE)[bar % 4]
        for beat, held in ((0, 4),) if last else ((0, 1.4), (1.5, 1), (2.5, 1.2)):
            for strum, note in enumerate(chord):
                lay(bar, beat + strum * 0.012, piano(note, held, 0.11))
        if not last:
            for beat, note, held in TUNES["b" if part in (2, 3) else "a"][bar % 4]:
                lay(bar, beat, piano(note, held, 0.26))
        for beat, note, held in ((0, root, 4),) if last else ((0, root, 1.4), (1.5, root, .5), (2, root + 7, 1), (3, root + 12, .9)):
            lay(bar, beat, bass(note, held, 0.24))
        if bar >= 4 and not last:
            for beat in (0, 2, 2.5):
                lay(bar, beat, drum("kick", noise, 0.32))
            for beat in (1, 3):
                lay(bar, beat, drum("brush", noise, 0.10))
            for half in range(8):
                lay(bar, half / 2, drum("hat", noise, 0.018 if half % 2 else 0.010))
    return out


def room(dry):
    """A small room: a short tail of fading noise under the tune."""
    t = np.arange(int(0.9 * RATE)) / RATE
    tail = np.random.default_rng(7).standard_normal(len(t)) * np.exp(-t * 6.5)
    tail = np.convolve(tail, np.ones(6) / 6, "same")
    tail /= np.sqrt(np.sum(tail ** 2))
    size = len(dry) + len(tail)
    return dry + 0.22 * np.fft.irfft(np.fft.rfft(dry, size) * np.fft.rfft(tail, size), size)[:len(dry)]


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    sound = np.tanh(1.3 * room(tune()))
    sound = 0.8 * sound / np.max(np.abs(sound))
    with wave.open(sys.argv[1], "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(RATE)
        out.writeframes((sound * 32_767).astype("<i2").tobytes())
    rms = 20 * np.log10(np.sqrt(np.mean(sound ** 2)))
    print(f"{sys.argv[1]}: {len(sound) / RATE:.1f} s, {rms:.1f} dBFS on average")


if __name__ == "__main__":
    main()
