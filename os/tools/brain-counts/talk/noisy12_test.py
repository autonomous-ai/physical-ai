"""Check a rendered night-run folder. Only the Python standard library is needed."""

import json
import sys
import wave
from array import array
from collections import Counter
from pathlib import Path


def read_case(folder, case):
    path = folder / case["wav"]
    assert path == folder / "noisy" / (case["id"] + ".wav")
    with wave.open(str(path), "rb") as wav:
        assert (wav.getnchannels(), wav.getsampwidth(), wav.getframerate()) == (
            1,
            2,
            22050,
        )
        size = wav.getnframes()
        audio = array("h", wav.readframes(size))
    if sys.byteorder == "big":
        audio.byteswap()
    assert len(audio) == size
    assert 0 < max(map(abs, audio)) <= 29000
    lines = case["lines"]
    assert case["say"] == [] and len(lines) == 6
    assert len({line["voice"] for line in lines}) == 3
    assert lines == sorted(lines, key=lambda line: line["from"])
    for line in lines:
        assert 0 <= line["from"] < line["to"] <= size * 1000 // 22050
    person = [line for line in lines if line["role"] == "person"]
    (target,) = [line for line in lines if line["role"] == "lamp"]
    (radio,) = [line for line in lines if line["role"] == "radio"]
    assert len(person) == 4
    assert person[1]["to"] < target["from"] < target["to"] < person[2]["from"]
    assert radio["from"] <= case["request_ms"] < target["to"] <= radio["to"]
    assert target["words"].startswith("Hey Lamp, ") == case["called"]
    assert size < (case["max"] - case["begin"] - case["quiet"]) * 22050
    return audio, target


def check(folder):
    plan = json.loads((folder / "noisy12.json").read_text())
    assert len(plan) == len({c["id"] for c in plan}) == 12
    assert sum(c["called"] for c in plan[:6]) == 3
    assert Counter(c["request_over_noise_db"] for c in plan) == {8: 4, 12: 4, 16: 4}
    samples = 0
    for one, two in zip(plan[:6], plan[6:], strict=True):
        assert one["called"] != two["called"]
        plain, called = (one, two) if two["called"] else (two, one)
        assert plain["id"].removesuffix("-plain") == called["id"].removesuffix(
            "-called"
        )
        x, a = read_case(folder, plain)
        y, b = read_case(folder, called)
        assert a["words"] == b["words"].removeprefix("Hey Lamp, ")
        assert a["from"] == plain["request_ms"] == called["request_ms"]
        assert a["to"] == b["to"] and a["voice"] == b["voice"]
        assert plain["want"] == called["want"]
        lo = b["from"] * 22050 // 1000
        hi = a["from"] * 22050 // 1000
        assert x[:lo] == y[:lo] and x[hi:] == y[hi:]
        assert x[lo:hi] != y[lo:hi]
        samples += len(x) + len(y)
    print(f"12 clips, 6 matched pairs, {samples / 22050:.2f} s")


if __name__ == "__main__":
    check(Path(sys.argv[1]))
