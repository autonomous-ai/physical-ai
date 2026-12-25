"""Forty "stop" lines to play to a lamp while it tells a story, in voices no model was taught.

    python play_set.py OUT

Twenty are people saying the one word (Speech Commands v2, CC BY 4.0), each
another person, from clips `canceller.py sounds` doesn't use. Twenty are
generated (speak.py's held-out Piper speakers), each another voice: ten say
the one word, ten "Hey Lamp, stop" and the like. OUT gets a file for each
line, `NN.wav`, 16 kHz, all equally loud while they speak, and `lines.tsv`:
file, seconds long, where the word starts and ends in it, who says it, words.
"""

from __future__ import annotations

import sys
import wave
from pathlib import Path

import numpy as np
import soundfile as sf
from piper import PiperVoice, SynthesisConfig
from scipy.signal import resample_poly

from align import Aligner, target_ends
from canceller import STREAMS_TEST, WORDS
from mix import RATE, active_level
from speak import VOICE, speakers
from store import Store

LEVEL = -20.0
ROOM = 0.15
IN_A_LINE = ["Hey Lamp, stop.", "Hey Lamp, stop it.", "Okay, stop.", "Lamp, stop.", "Please stop."]


def tested() -> set[tuple[str, int]]:
    """The clips the bench's streams use, drawn as `canceller.py sounds` draws them."""
    pool = [(a, i) for a in ("sc-stop-test", "mswc-stop-test", "mswc-wait-test") for i in range(len(Store(a)))]
    np.random.default_rng(3).shuffle(pool)
    return {(a, int(i)) for a, i in pool[: STREAMS_TEST * WORDS]}


def main() -> None:
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    rng = np.random.default_rng(1225)
    people, used, seen = Store("sc-stop-test"), tested(), set()
    lines = []
    for i in rng.permutation(len(people)):
        meta = people.meta[int(i)]
        if ("sc-stop-test", int(i)) in used or meta["speaker"] in seen:
            continue
        seen.add(meta["speaker"])
        _, start, end = meta["targets"][0]
        lines.append((people.audio(int(i)).astype(np.float32), start, end, "person", "Stop."))
        if len(lines) == 20:
            break
    assert len(lines) == 20, "too few people left"
    voice, aligner = PiperVoice.load(str(VOICE)), Aligner(threads=4)
    for speaker in rng.permutation(speakers("test")):
        n = len(lines) - 20
        if n == 20:
            break
        text = "Stop." if n < 10 else IN_A_LINE[n % len(IN_A_LINE)]
        made = np.concatenate([c.audio_int16_array for c in voice.synthesize(text, SynthesisConfig(speaker_id=int(speaker)))])
        sound = resample_poly(made.astype(np.float32), RATE, voice.config.sample_rate).astype(np.float32)
        words = aligner.words(sound / 32768, text)
        found = target_ends(words, sound / 32768) if words else []
        # A voice whose word can't be placed is passed over for the next.
        if found:
            lines.append((sound, found[0][1], found[0][2], "generated", text))
    assert len(lines) == 40, "too few voices left"
    rows = ["file\tseconds\tword_start\tword_end\twho\twords"]
    for n, k in enumerate(rng.permutation(len(lines))):
        sound, start, end, who, text = lines[k]
        first = max(int((start - ROOM) * RATE), 0) if who == "person" else 0
        last = min(int((end + ROOM) * RATE), len(sound)) if who == "person" else len(sound)
        sound = sound[first:last]
        sound = sound * 10 ** ((LEVEL - active_level(sound)) / 20)
        # One that would clip is made quieter as a whole, never cut.
        sound *= min(1.0, 32000 / np.abs(sound).max())
        sf.write(out / f"{n + 1:02d}.wav", sound.astype(np.int16), RATE, subtype="PCM_16")
        rows.append(f"{n + 1:02d}.wav\t{len(sound) / RATE:.2f}\t{start - first / RATE:.2f}\t{end - first / RATE:.2f}\t{who}\t{text}")
    (out / "lines.tsv").write_text("\n".join(rows) + "\n")


if __name__ == "__main__":
    main()
