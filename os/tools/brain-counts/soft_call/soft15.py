#!/usr/bin/env python3
"""soft15.py FOLDER makes soft15.json and soft15/*.wav for the Mac list runner.

Use its WAV path (as in noisy12), at the usual fixed speaker setting. Never
normalize the files. One native 'say' rendering per voice supplies all three
levels. Request 60 seconds of quiet even when there was no answer. Keep its
cases.jsonl for the input times, including completely missed plays.
"""
from array import array
import json
import math
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import wave

VOICES = ("Samantha", "Daniel", "Karen", "Moira", "Rishi")
QUESTION = "Hey Lamp, what time is it?"
RATE = 22050


def order():
    # Rotate the level order across voices and spread each voice over three rounds.
    for round_id in range(3):
        for n, voice in enumerate(VOICES):
            loss = (0, 10, 20)[(n + round_id) % 3]
            yield f"soft15-{n+1}-{loss:02}", voice, loss


def render(path, voice):
    subprocess.run(["say", "-v", voice, "-o", str(path), "--file-format=WAVE",
                    "--data-format=LEI16@22050", QUESTION], check=True)
    with wave.open(str(path), "rb") as source:
        if (source.getnchannels(), source.getsampwidth(), source.getframerate()) != (1, 2, RATE):
            raise ValueError("Expected mono 16-bit PCM at 22050 Hz")
        samples = array("h", source.readframes(source.getnframes()))
    if not any(samples):
        raise ValueError("Empty voice")
    return samples


def make(folder):
    root = folder / "soft15"
    plan = folder / "soft15.json"
    if plan.exists() or root.exists():
        raise SystemExit("Choose a folder without an existing soft15 list.")
    root.mkdir(parents=True)
    # The normal voice is unchanged. Add the same 800 ms lead as namelook72.
    clips = {}
    with TemporaryDirectory() as work:
        for voice in VOICES:
            clips[voice] = render(Path(work) / (voice + ".wav"), voice)
    if len({x.tobytes() for x in clips.values()}) != len(VOICES):
        raise ValueError("Need five distinct installed voices")
    cases = []
    for key, voice, loss in order():
        raw = clips[voice]
        gain = 10 ** (-loss / 20)
        pcm = array("h", (round(s * gain) for s in raw))
        actual = 10 * math.log10(sum(s*s for s in pcm) / sum(s*s for s in raw))
        if abs(actual + loss) > 0.01:
            raise ValueError("PCM level differs from plan")
        filename = f"soft15/{key}.wav"
        with wave.open(str(folder / filename), "wb") as target:
            target.setparams((1, 2, RATE, 0, "NONE", ""))
            target.writeframes(bytes(2 * RATE * 8 // 10) + pcm.tobytes())
        cases.append({
            "id": key, "row": "It hears right", "kind": f"normal minus {loss} dB",
            "want": "the time question heard and answered", "voice": voice,
            "wav": filename, "say": [], "begin": 60, "quiet": 60, "max": 90,
            "lines": [{"from": 800, "to": 800 + round(1000 * len(pcm) / RATE),
                       "voice": voice, "words": QUESTION, "role": "person"}],
        })
    plan.write_text(json.dumps(cases, indent=2) + "\n")
    print(plan, len(cases), "calls, levels verified within 0.01 dB")


if __name__ == "__main__":
    make(Path(sys.argv[1]))
