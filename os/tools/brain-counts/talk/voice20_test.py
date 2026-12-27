"""Check both generated suites and replay the noisy kitchen with a matched control."""

import argparse
import json
import wave
from collections import Counter
from pathlib import Path
from unittest.mock import patch

import cut20
import noisy12 as kitchen
import numpy as np


def check(folder):
    readers = set()
    plans = [
        json.loads((folder / (key + ".json")).read_text())
        for key in ("voice20", "same20")
    ]
    assert all(len(plan) == len({c["id"] for c in plan}) == 20 for plan in plans)
    gaps = Counter()
    for pair, control in zip(*plans, strict=True):
        a, b = pair["lines"]
        x, y = control["lines"]
        assert a == x and b["words"] == y["words"] and b["from"] == y["from"]
        assert a["role"] == "lamp" and b["role"] == "person"
        assert a["voice"] != b["voice"] and x["voice"] == y["voice"]
        assert a["from"] < a["to"] <= b["from"] < b["to"]
        readers.update([a["voice"], b["voice"]])
        gaps[b["from"] - a["to"]] += 1
        for case in (pair, control):
            pcm = cut20.read(folder / case["wav"])
            assert 0 < abs(pcm).max() <= 1
            assert len(pcm) // 16 >= case["lines"][-1]["to"]
            at = cut20.quietest(pcm)
            assert at is not None and 0 < at < len(pcm)
    assert gaps == {0: 5, 40: 5, 80: 5, 120: 5}
    assert readers.isdisjoint(f"libritts-{i}" for i in range(20, 60))
    return readers


def check_parts(root):
    """Reassemble each generated cut and check it against the source."""

    def samples(path):
        with wave.open(str(path), "rb") as f:
            assert f.getframerate() == kitchen.RATE
            return f.readframes(f.getnframes())

    for mode in ("raw", "cohort"):
        folder = root / "pieces" / mode
        files = list(folder.glob("*.wav"))
        if not files:
            continue
        ids = {file.stem.rsplit("-", 1)[0] for file in files}
        for key in ids:
            left, right = (
                samples(folder / f"{key}-{side}.wav") for side in ("first", "second")
            )
            assert left and right
            assert left + right == samples(root / key.split("-")[0] / f"{key}.wav")
        print(root, mode, len(ids), "splits match their source")


def negative():
    assert cut20.quietest(np.zeros(100, dtype=np.float32)) is None
    assert cut20.quietest(np.zeros(cut20.ASKED, dtype=np.float32)) is None
    # A strong gap with short sides is not evidence of a voice change.
    pcm = np.repeat(np.array([0, 1, 0, 1, 0], dtype=np.float32), cut20.FRAME)
    at, score = cut20.compare(None, pcm)
    assert at is not None and score is None


def noisy_control(folder, output):
    """Swap only the next person's voice. Leave the preceding exchange alone."""
    model = kitchen.PiperVoice.load(folder / kitchen.MODEL)
    scene = kitchen.SCENES[3]
    speech = kitchen.speech

    def substitute(model, number, words):
        return speech(model, kitchen.B if words == scene[6] else number, words)

    with patch.object(kitchen, "speech", substitute):
        control, samples = next(kitchen.pair(model, 4, scene))
    (target,) = (line for line in control["lines"] if line["role"] == "lamp")
    later = next(line for line in control["lines"] if line["from"] >= target["to"])
    later["voice"] = target["voice"]
    control["wav"] = "control.wav"
    output.mkdir(parents=True, exist_ok=True)
    with wave.open(str(output / control["wav"]), "wb") as f:
        f.setparams((1, 2, kitchen.RATE, 0, "NONE", ""))
        f.writeframes(samples.tobytes())
    (output / "noisy12.json").write_text(json.dumps([control], indent=1) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suite", type=Path)
    parser.add_argument("fresh", type=Path)
    parser.add_argument("piper_dir", type=Path)
    parser.add_argument("control", type=Path)
    args = parser.parse_args()
    negative()
    first, second = check(args.suite), check(args.fresh)
    assert len(second) == 20 and first.isdisjoint(second)
    for folder in (args.suite, args.fresh):
        check_parts(folder)
    noisy_control(args.piper_dir, args.control)
    print("80 clips checked. Noisy control rendered.")
