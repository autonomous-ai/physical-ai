#!/usr/bin/env python3
"""Forty made-up calls for `stt_from_the_name.py`, said by the Mac's own voices straight into files: nothing is played, and nobody's voice or room is in them.

    stt_made_calls.py SET_DIR

Eight sentences by each of five voices, 1.5 to 5 s, with a soft hiss under them, as no microphone is without. The manifest has each one's last sound (`speech_end_s`) and when the lamp would be sure of its name
(`name_sure_s`: where the same voice's "Hey Lamp" ends, and 0.25 s more). A voice that isn't there ends it: `say` would take another one without a word.
Such calls are cleaner than those of a lamp across a room. So they say how soon the words are there; that they are as often right as in a room they don't say."""
import array
import random
import subprocess
import sys
import tempfile
import wave
from pathlib import Path

RATE = 16000
VOICES = ("Daniel", "Samantha", "Karen", "Moira", "Rishi")
LINES = ("what time is it?", "set a timer for ten minutes.", "turn your light a little warmer, please.", "how far away is the moon?", "remind me at six to call my brother.",
         "what's the weather like in Leeds tomorrow?", "tell me a short story about a fox and a boat.", "how long do I have to boil an egg if I want it soft?")


def spoken(voice, words, folder):
    """The samples of `words` by `voice`."""
    path = Path(folder) / "one.wav"
    subprocess.run(["say", "-v", voice, "-o", str(path), "--file-format=WAVE", f"--data-format=LEI16@{RATE}", words], check=True)
    with wave.open(str(path), "rb") as clip:
        assert (clip.getframerate(), clip.getnchannels(), clip.getsampwidth()) == (RATE, 1, 2)
        return array.array("h", clip.readframes(clip.getnframes()))


def last_sound(samples):
    """When the last 10 ms begins to be silence, a hundredth of the loudest."""
    step, loudest = RATE // 100, max(map(abs, samples))
    ends = [at + step for at in range(0, len(samples), step) if max(map(abs, samples[at:at + step])) > loudest / 100]
    return ends[-1] / RATE


def main(folder):
    there = {line.split("  ")[0].strip() for line in subprocess.run(["say", "-v", "?"], check=True, capture_output=True, text=True).stdout.splitlines()}
    if missing := [voice for voice in VOICES if voice not in there]:
        raise SystemExit(f"not on this Mac: {', '.join(missing)}")
    folder, hiss = Path(folder), random.Random(1)
    folder.mkdir(parents=True, exist_ok=False)
    rows = ["file\tvoice\tkind\ttext\tspeech_end_s\tname_sure_s"]
    with tempfile.TemporaryDirectory() as spare:
        names = {voice: last_sound(spoken(voice, "Hey Lamp.", spare)) + 0.25 for voice in VOICES}
        # By turns, so that a bad minute of the service meets every voice and every length.
        for at in range(len(LINES) * len(VOICES)):
            voice, words = VOICES[at % len(VOICES)], f"Hey Lamp, {LINES[at % len(LINES)]}"
            samples = spoken(voice, words, spare)
            end = last_sound(samples)
            samples.extend([0] * RATE)
            samples = array.array("h", (max(-32768, min(32767, one + round(hiss.gauss(0, 30)))) for one in samples))
            with wave.open(str(folder / f"{at:02}.wav"), "wb") as out:
                out.setnchannels(1), out.setsampwidth(2), out.setframerate(RATE)
                out.writeframes(samples.tobytes())
            rows.append(f"{at:02}.wav\t{voice}\they\t{words}\t{end:.2f}\t{min(names[voice], end):.2f}")
    (folder / "manifest.tsv").write_text("\n".join(rows) + "\n", encoding="utf-8")
    print(f"{len(rows) - 1} calls in {folder}")


if __name__ == "__main__":
    main(sys.argv[1]) if len(sys.argv) == 2 else sys.exit(__doc__)
