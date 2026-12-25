#!/usr/bin/env python3
"""The asks of `answers_aloud` (os/crates/sim/examples), said by the computer's own voices.

    python3 os/tools/answers-aloud/clips.py FOLDER

Writes FOLDER/clips.tsv and a WAV for each line, 16 kHz mono: with `espeak-ng` and `sox`, or macOS's `say`. Plays nothing."""

import os
import shutil
import subprocess
import sys

QUESTIONS = ("what day is it today?", "how far away is the moon?", "tell me something about owls.", "why is the sky blue?",
             "how do I boil an egg?", "what should I cook tonight?", "who wrote Hamlet?", "how old is the sun?",
             "what is a good name for a cat?", "can you explain rainbows?")
SAY = ("Daniel", "Samantha", "Karen", "Moira")
ESPEAK = ("en-gb", "en-us", "en-gb+f3", "en-us+f2")


def said(file, words, voice):
    if shutil.which("say"):
        subprocess.run(["say", "-v", SAY[voice], "-o", file, "--file-format=WAVE", "--data-format=LEI16@16000", words], check=True)
        return
    whole = subprocess.run(["espeak-ng", "-v", ESPEAK[voice], "-s", "150", "--stdout", words], check=True, stdout=subprocess.PIPE).stdout
    subprocess.run(["sox", "-", "-r", "16000", "-c", "1", "-b", "16", "-e", "signed-integer", file], input=whole, check=True)


def main(folder):
    os.makedirs(folder, exist_ok=True)
    lines = [("bare", "Hey Lamp.")] * len(SAY)
    lines += [("named", f"Hey Lamp, {words}") for words in QUESTIONS] + [("unnamed", words[0].upper() + words[1:]) for words in QUESTIONS]
    with open(os.path.join(folder, "clips.tsv"), "w") as out:
        for number, (kind, words) in enumerate(lines):
            said(os.path.join(folder, f"{number}.wav"), words, number % len(SAY))
            out.write(f"{kind}\t{number}.wav\t{words}\n")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
