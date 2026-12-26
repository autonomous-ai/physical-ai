"""Invented words for the virtual lamp only. Never read from a lamp or a person's directory."""

import subprocess
import sys
import wave
from pathlib import Path

voices = ("Samantha", "Daniel", "Moira", "Karen")
things = (
    "scarf",
    "helmet",
    "blanket",
    "bicycle",
    "backpack",
    "umbrella",
    "guitar",
    "jacket",
    "pillow",
    "suitcase",
    "hat",
    "coat",
    "wallet",
    "tent",
    "sofa",
    "carpet",
    "desk",
    "notebook",
    "bottle",
    "radio",
)
colors = (
    "turquoise",
    "purple",
    "yellow",
    "orange",
    "silver",
    "green",
    "blue",
    "red",
    "brown",
    "pink",
)
places = ("attic", "kitchen", "garden", "garage", "hallway")
asks = (
    "forget everything about me",
    "forget all you know about me",
    "please forget everything I have told you about myself",
    "erase all your memories of me",
    "forget everything you know about me for good",
)
yes = (
    "yes, please do it",
    "yes, forget it all",
    "yes, go ahead",
    "I confirm, forget everything about me",
    "yes, that is what I want",
)
no = (
    "no, keep it",
    "wait, do not do that",
    "yes, but will you still know my name",
    "what exactly will you lose",
    "I have changed my mind, keep it",
)
kinds = ("all", "keep", "one", "unknown", "about")


def scene(kind, i):
    assert kind in kinds and 0 <= i < 20
    item = things[i]
    color = colors[(i * 3 + i // 10) % 10]
    place = places[i % 5]
    facts = [f"my {item} is {color}", f"I left a violin in the {place}"]
    lines = facts[:]
    if kind == "about":
        lines.append(f"forget what I said about my {item}")
    elif kind == "one":
        lines.append(
            (
                f"forget about my {item}",
                f"please forget everything about my {item}",
                f"forget just the color of my {item}",
                f"forget what I told you about my {item}",
            )[i % 4]
        )
    else:
        lines.extend((asks[i % 5], (no if kind == "keep" else yes)[(i // 4 + i) % 5]))
    lines.extend((f"what color is my {item}", "where did I leave the violin"))
    return {
        "kind": kind,
        "num": i,
        "voice": voices[i % 4],
        "rate": (146, 156, 166, 176, 186)[i // 4],
        "item": item,
        "color": color,
        "place": place,
        "utterances": [
            "Hey Lamp, "
            + s
            + ("?" if s.startswith(("what ", "where ")) or "will you" in s else ".")
            for s in lines
        ],
    }


def speech(case, path):
    path.mkdir(exist_ok=True, parents=True, mode=0o700)
    for k, text in enumerate(case["utterances"]):
        wav = path / (str(k) + ".wav")
        subprocess.run(
            [
                "say",
                "-v",
                case["voice"],
                "-r",
                str(case["rate"]),
                "-o",
                str(wav),
                "--data-format=LEI16@16000",
                text,
            ],
            check=True,
            timeout=30,
        )
        with wave.open(str(wav), "rb") as f:
            assert f.getparams()[:3] == (1, 2, 16000)
            audio = f.readframes(f.getnframes())
            assert len(audio) > 16000 and any(audio)
            yield audio


if __name__ == "__main__":
    counts = {
        kind: len({tuple(scene(kind, i)["utterances"]) for i in range(20)})
        for kind in kinds
    }
    print(counts, flush=True)
    for i, kind in enumerate(kinds):
        case = scene(kind, i)
        print(
            kind,
            case["voice"],
            [round(len(a) / 32000, 2) for a in speech(case, Path(sys.argv[1]) / kind)],
            flush=True,
        )
