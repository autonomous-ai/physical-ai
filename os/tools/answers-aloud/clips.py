#!/usr/bin/env python3
"""The asks of `answers_aloud` (os/crates/sim/examples), said by the computer's own voices.

    python3 os/tools/answers-aloud/clips.py FOLDER

Writes FOLDER/clips.tsv and a WAV for each line, 16 kHz mono: with `espeak-ng` and `sox`, or macOS's `say`. Plays nothing."""

import os
import shutil
import subprocess
import sys
import wave

QUESTIONS = ("what day is it today?", "how far away is the moon?", "tell me something about owls.", "why is the sky blue?",
             "how do I boil an egg?", "what should I cook tonight?", "who wrote Hamlet?", "how old is the sun?",
             "what is a good name for a cat?", "can you explain rainbows?")
SAY = ("Daniel", "Samantha", "Karen", "Moira")
ESPEAK = ("en-gb", "en-us", "en-gb+f3", "en-us+f2")


# What the lamp's own voice sounds like here: no pause at its start, as each sentence takes its beginning.
LAMP = ("Owls fly at night without a sound, since the edges of their feathers are soft. They turn their heads almost all the way round, "
        "as their eyes can't move. Some of them live in old barns, and some in holes in the ground.")


def said(file, words, voice, rate=16000):
    if shutil.which("say"):
        subprocess.run(["say", "-v", SAY[voice], "-o", file, "--file-format=WAVE", f"--data-format=LEI16@{rate}", words], check=True)
        return
    whole = subprocess.run(["espeak-ng", "-v", ESPEAK[voice], "-s", "150", "--stdout", words], check=True, stdout=subprocess.PIPE).stdout
    subprocess.run(["sox", "-", "-r", str(rate), "-c", "1", "-b", "16", "-e", "signed-integer", file], input=whole, check=True)


# Said with a second of quiet in the middle, as people do who think while they speak.
PAUSED = (("Hey Lamp, what should I cook with", "eggs and some cheese?"), ("Hey Lamp, can you tell me how", "a rainbow is made?"),
          ("Hey Lamp, what is the best way to", "get to the moon?"), ("Hey Lamp, I would like to know", "who wrote Hamlet."))


# Said over a story the lamp tells (`--over-a-story`). The hum has no words, so its line is empty.
# A bare "stop" is not here: pai-stop hears it in the sound, and doesn't run beside these.
OVER_IT = (("story", "Hey Lamp, tell me a story.", None), ("stop", "Stop it, please.", None), ("stop", "That's enough, stop.", None),
           ("question", "What day is it today?", None), ("question", "How old is the sun?", None),
           ("hum", "", "Hmm, hmm hmm."), ("hum", "", "Mm-hmm."),
           ("others", "Mom, have you seen my keys?", None), ("others", "Anna, dinner is ready.", None))


def paused(file, first, then, voice):
    sound = []
    for words in (first, then):
        said(file, words, voice)
        with wave.open(file) as one:
            samples = memoryview(one.readframes(one.getnframes())).cast("h")
        loud = [n for n, sample in enumerate(samples) if abs(sample) > 300]
        sound.append(bytes(samples[loud[0]:loud[-1] + 1].cast("B")))
    with wave.open(file, "wb") as out:
        out.setparams((1, 2, 16000, 0, "NONE", ""))
        out.writeframes((bytes(2 * 16000)).join(sound))


def main(folder):
    os.makedirs(folder, exist_ok=True)
    said(os.path.join(folder, "lamp.wav"), LAMP, 1, 24000)
    lines = [("bare", "Hey Lamp.")] * len(SAY)
    lines += [("named", f"Hey Lamp, {words}") for words in QUESTIONS] + [("unnamed", words[0].upper() + words[1:]) for words in QUESTIONS]
    with open(os.path.join(folder, "clips.tsv"), "w") as out:
        for number, (kind, words) in enumerate(lines):
            said(os.path.join(folder, f"{number}.wav"), words, number % len(SAY))
            out.write(f"{kind}\t{number}.wav\t{words}\n")
        for number, (kind, words, sound) in enumerate(OVER_IT):
            said(os.path.join(folder, f"over-{number}.wav"), sound or words, number % len(SAY))
            out.write(f"{kind}\tover-{number}.wav\t{words}\n")
        for number, (first, then) in enumerate(PAUSED):
            paused(os.path.join(folder, f"paused-{number}.wav"), first, then, number)
            out.write(f"paused\tpaused-{number}.wav\t{first} {then}\n")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
