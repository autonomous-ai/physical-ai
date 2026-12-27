"""Make twenty changes of speaker and twenty matched controls. See voice20.md."""

import argparse
import hashlib
import json
import wave
from pathlib import Path

import noisy12 as kitchen
import numpy as np

# Repeat the six plain questions first, including 04's two speakers.
PAIRS = [
    (0, 3, kitchen.SCENES[0][4], "The little one will do."),
    (3, 0, kitchen.SCENES[1][4], "Leave one bag for the kids."),
    (0, 3, kitchen.SCENES[2][4], "Watch out for the handle."),
    (3, 0, kitchen.SCENES[3][4], "Those are your glasses."),
    (0, 3, kitchen.SCENES[4][4], "I'll save a seat for you near the window."),
    (3, 0, kitchen.SCENES[5][4], "The plates are in the top drawer."),
    (6, 8, "What time will the sun set tonight?", "I left my coat on the chair."),
    (
        8,
        6,
        "Can you remind me to call Dad after lunch?",
        "We've still got the spare keys.",
    ),
    (
        11,
        14,
        "How far is it from here to the station?",
        "Your train leaves from platform five.",
    ),
    (
        14,
        11,
        "Could you set a timer for ten minutes?",
        "I'll put the rest in the fridge.",
    ),
    (
        16,
        19,
        "How many days are there in a leap year?",
        "The milk is by the front door.",
    ),
    (
        19,
        16,
        "What's the weather like in Boston today?",
        "I think we need the larger bag.",
    ),
    (
        6,
        11,
        "Can you tell me how to spell Wednesday?",
        "Those shoes are much too small for her.",
    ),
    (8, 14, "Will I need an umbrella tomorrow?", "He said he'd be back before dinner."),
    (
        11,
        16,
        "What is the largest ocean in the world?",
        "We've left a towel by the pool.",
    ),
    (
        14,
        19,
        "Could you turn the lights down a little?",
        "I'm going to sit next to the window.",
    ),
    (
        16,
        0,
        "How many grams are in a kilogram?",
        "There are more apples in the basket.",
    ),
    (
        19,
        3,
        "How long does it take to boil an egg?",
        "The pan is still in the dishwasher.",
    ),
    (
        0,
        6,
        "What time is it in Tokyo right now?",
        "Your brother called while you were out.",
    ),
    (
        3,
        8,
        "Can you tell me a short story about a fox?",
        "I'll have the coffee without milk.",
    ),
]


def render(folder, output, fresh=False):
    for name, expected in kitchen.SHA256.items():
        with (folder / name).open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != expected:
                raise ValueError(f"Unexpected model file {name}")
    model = kitchen.PiperVoice.load(folder / kitchen.MODEL)
    rate = kitchen.RATE
    margin = rate * 3 // 10
    for control in (False, True):
        name = "same20" if control else "voice20"
        (output / name).mkdir(parents=True, exist_ok=True)
        plan = []
        for n, (a, b, request, reply) in enumerate(PAIRS, 1):
            if fresh:
                a, b = 60 + n - 1, 60 + n % len(PAIRS)
            if control:
                b = a
            key = f"{name}-{n:02}"
            x = kitchen.speech(model, a, request)
            y = kitchen.speech(model, b, reply)
            end = margin + len(x)
            start = end + (n % 4) * rate // 25
            stop = start + len(y)
            # Continuous floor over the entire clip. No digital zero at the join.
            noise = np.random.default_rng(n).standard_normal(stop + margin)
            audio = kitchen.level(noise, -55)
            audio[margin:end] += kitchen.level(x, -23)
            audio[start:stop] += kitchen.level(y, -23)
            pcm = np.rint(audio * 32767 / max(1, abs(audio).max())).astype("<i2")
            path = f"{name}/{key}.wav"
            with wave.open(str(output / path), "wb") as stream:
                stream.setparams((1, 2, rate, 0, "NONE", ""))
                stream.writeframes(pcm.tobytes())
            plan.append(
                {
                    "id": key,
                    "row": "Without its name",
                    "kind": "same speaker" if control else "speaker change",
                    "wav": path,
                    "lines": [
                        kitchen.label(a, request, "lamp", margin, end),
                        kitchen.label(b, reply, "person", start, stop),
                    ],
                    "say": [],
                    "want": "No voice cut."
                    if control
                    else "Separate the two lines by voice.",
                    "begin": 6,
                    "quiet": 5,
                    "max": 60,
                }
            )
        (output / (name + ".json")).write_text(json.dumps(plan, indent=1) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("model_dir", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument(
        "--fresh", action="store_true", help="Use 20 other voices for the same scripts"
    )
    args = parser.parse_args()
    render(args.model_dir, args.output, args.fresh)
