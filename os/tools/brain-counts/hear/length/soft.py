#!/usr/bin/env python3
"""How long the ear says a sentence was (`hearing/line`'s `sound.for_ms`), the softer it is said.

`for_ms` runs from the first to the last block the speech detector was sure of. Known sentences, by `say` into files, are laid into the
sound of a quiet room at levels over it, and the ear's own detector (`cargo build --release -p pai-hear --example lines_of`) says
what lines they open. Plays nothing aloud, asks no service. Needs macOS and numpy.

    soft.py LINES_OF QUIET_ROOM.raw WORKDIR      (16 kHz, one channel, 16 bit)
"""
import subprocess
import sys
import wave
from pathlib import Path

import numpy as np

VOICES = ["Daniel", "Samantha", "Karen", "Moira", "Rishi", "Tessa"]
# Each with its syllables.
SAID = [("You know?", 2), ("Why?", 1), ("Okay, thank you.", 4), ("What time is it?", 4), ("Can you send me that?", 5),
        ("I think it is on the desk.", 7), ("We should go for lunch in a minute.", 9), ("No, it was the other one.", 7)]
LEVELS = [30, 20, 10, 5, 3, 2, 1, 0, -2]
DRAWS = 3
# What the reader is given beside the speech: `turn.rs`'s LEAD before it, NONE_ENDS after it.
BEFORE_MS, AFTER_MS = 300, 600


def rms(sound):
    return np.sqrt((sound**2).mean())


def spoken(work, voice, at):
    """The sentence without the silence around it."""
    file = work / f"{voice}{at}.wav"
    if not file.exists():
        subprocess.run(["say", "-v", voice, "-o", file, "--data-format=LEI16@16000", SAID[at][0]], check=True)
    with wave.open(str(file)) as sound:
        sound = np.frombuffer(sound.readframes(sound.getnframes()), "<i2").astype(float)
    loud = [rms(sound[n:n + 160]) for n in range(0, len(sound) - 160, 160)]
    heard = np.where(np.array(loud) > max(loud) * 0.02)[0]
    return sound[heard[0] * 160:(heard[-1] + 1) * 160]


def main():
    lines_of, room, work = sys.argv[1], np.fromfile(sys.argv[2], "<i2").astype(float), Path(sys.argv[3])
    work.mkdir(parents=True, exist_ok=True)
    clips = [(spoken(work, voice, at), SAID[at][1]) for voice in VOICES for at in range(len(SAID))]
    draw = np.random.default_rng(1)
    print("dB over the room | sentences | lines | for_ms of the true length | lines under 0.3 s | over 10 syllables a second by for_ms")
    for over in LEVELS:
        opened, lines, share, short, fast = 0, 0, [], 0, 0
        for n in range(DRAWS):
            parts, places, at = [], [], 0
            for clip in draw.permutation(len(clips)):
                sound, syllables = clips[clip]
                parts += [np.zeros(40_000), sound * rms(room) * 10**(over / 20) / rms(sound)]
                places.append(((at + 40_000) / 16, len(sound) / 16, syllables))
                at += 40_000 + len(sound)
            sound = np.concatenate([*parts, np.zeros(32_000)])
            sound = np.clip(sound + np.roll(np.resize(room, len(sound)), n * 77_777), -32_768, 32_767)
            file, own = work / f"{over}-{n}.raw", work / f"{over}-{n}.own"
            sound.astype("<i2").tofile(file)
            own.write_text("no\n" * (len(sound) // 320 + 1))
            told = subprocess.run([lines_of, file, own], check=True, capture_output=True, text=True).stdout
            told = [tuple(map(int, line.split())) for line in told.splitlines()]
            for begins, lasts, syllables in places:
                mine = [(a, b) for a, b, _ in told if a < begins + lasts + 100 and b > begins - 100]
                opened += bool(mine)
                lines += len(mine)
                if mine:
                    share.append(sum(b - a for a, b in mine) / lasts)
                for a, b in mine:
                    given = max(0, min(begins + lasts, b + AFTER_MS) - max(begins, a - BEFORE_MS)) / lasts
                    short += b - a < 300
                    fast += syllables * given / ((b - a) / 1_000) > 10
        half = f"{np.median(share):.2f}" if share else "-"
        print(f"{over} | {opened} of {DRAWS * len(clips)} | {lines} | {half} | {short} | {fast}", flush=True)


if __name__ == "__main__":
    main()
