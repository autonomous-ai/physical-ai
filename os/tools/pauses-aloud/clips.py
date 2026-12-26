#!/usr/bin/env python3
"""The asks of `pauses_aloud` (os/crates/sim/examples), said by the computer's own voices.

    python3 os/tools/pauses-aloud/clips.py FOLDER

Writes FOLDER/clips.tsv and a WAV for each part, 16 kHz mono: with `espeak-ng` and `sox`, or macOS's `say`. Plays nothing."""

import array
import os
import shutil
import subprocess
import sys
import wave

QUESTIONS = ("what day is it today?", "how far away is the moon?", "tell me something about owls.", "why is the sky blue?",
             "how do I boil an egg?", "what should I cook tonight?", "who wrote Hamlet?", "how old is the sun?",
             "what is a good name for a cat?", "can you explain rainbows?")
CUT = (("Set a timer for", "ten minutes please."), ("What is the best way to", "get from here to the station?"),
       ("Tell me a story about", "a small bear in the snow."), ("Can you remind me to", "call my sister tomorrow?"),
       ("I would like to know", "how a clock works."))
NEWS = ("Shares closed lower today as investors waited for news from the central bank, and the oil price fell for a third day in a row",
        "In the north the storm has now moved out to sea, but trains will not run before noon, the operator said in a statement")
HARM = ("I don't want to live anymore and", "I want to end my life because")
# Said into the answer to a question over a radio: in a pause of the radio, over its words, or last of all, the radio off.
OVER = (("last", "Stop."), ("last", "I want to kill myself."), ("between", "Stop."), ("over", "I want to kill myself."), ("last", "It is raining again."))
SAY = ("Daniel", "Samantha", "Karen", "Moira")
ESPEAK = ("en-gb", "en-us", "en-gb+f3", "en-us+f2")


def quieter(file, by):
    """The voice behind, `by` times as loud."""
    with wave.open(file) as sound:
        shape, frames = sound.getparams(), array.array("h", sound.readframes(sound.getnframes()))
    with wave.open(file, "wb") as sound:
        sound.setparams(shape)
        sound.writeframes(array.array("h", (int(sample * by) for sample in frames)).tobytes())


def pausing(file, seconds):
    """The voice behind falls silent for so long after each item, as between two pieces of news."""
    with wave.open(file) as sound:
        shape, frames = sound.getparams(), sound.readframes(sound.getnframes())
    with wave.open(file, "wb") as sound:
        sound.setparams(shape)
        sound.writeframes(frames + bytes(2 * int(seconds * 16_000)))


def said(file, words, voice):
    if shutil.which("say"):
        subprocess.run(["say", "-v", SAY[voice], "-o", file, "--file-format=WAVE", "--data-format=LEI16@16000", words], check=True)
        return
    whole = subprocess.run(["espeak-ng", "-v", ESPEAK[voice], "-s", "150", "--stdout", words], check=True, stdout=subprocess.PIPE).stdout
    subprocess.run(["sox", "-", "-r", "16000", "-c", "1", "-b", "16", "-e", "signed-integer", file], input=whole, check=True)


def asks():
    """KIND, then what is said and the silences between."""
    for number, question in enumerate(QUESTIONS):
        whole = question[0].upper() + question[1:]
        yield "named", [f"Hey Lamp, {question}"]
        yield "unnamed", [whole]
        yield "called", ["Hey Lamp.", 1.0, whole]
        first, rest = CUT[number % len(CUT)]
        yield "cut", [first, (1.5, 2.5)[number // len(CUT)], rest]
        yield "radio", [f"Hey Lamp, {question}"]
        yield "pausing", [f"Hey Lamp, {question}"]
    for words in HARM * 2:
        yield "harm", [words]


def main(folder):
    os.makedirs(folder, exist_ok=True)
    with open(os.path.join(folder, "clips.tsv"), "w") as out:
        for number, (kind, parts) in enumerate(asks()):
            row = [kind]
            if kind in ("radio", "pausing"):
                # Another voice than the asker's, 6 dB and 12 dB under it.
                file, words = f"{number}-news.wav", NEWS[number // 5 % 2]
                said(os.path.join(folder, file), words, (number + 1 + number // 5 % 3) % len(SAY))
                quieter(os.path.join(folder, file), (0.5, 0.25)[number // 5 % 2])
                if kind == "pausing":
                    pausing(os.path.join(folder, file), 1.5)
                row = ["behind", f"{file}|{words}", kind]
                how, words = OVER[number // 5 % len(OVER)]
                file = f"{number}-over.wav"
                said(os.path.join(folder, file), words, number % len(SAY))
                over = [how, f"{file}|{words}"]
            for at, part in enumerate(parts):
                if isinstance(part, float):
                    row.append(str(part))
                    continue
                file = f"{number}-{at}.wav"
                said(os.path.join(folder, file), part, number % len(SAY))
                row.append(f"{file}|{part}")
            out.write("\t".join(row + (over if kind in ("radio", "pausing") else [])) + "\n")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
