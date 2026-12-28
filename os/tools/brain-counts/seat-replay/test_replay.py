"""A controlled bus stream, through the program's gate, clock and sitting."""
import base64
import gzip
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).with_name("replay.py")
OPTIONS = []


def stream():
    at = 1_798_110_000_000

    def visit(face=None, track=None, ticks=4, event=None):
        nonlocal at
        for i in range(ticks):
            at += 250
            faces = [{"id": face, "xmin": .3, "xmax": .5, "ymin": .3, "ymax": .6,
                      "confidence": .95}] if face else []
            people = [{"track": track, "ids": [face], "near": True}] if track else []
            yield at, "room/presence", {"someone": True, "nobody_s": 0}
            look = {"faces": faces}
            if face == "f2":
                look["unlike"] = {"f2": ["f1"]}
            if face and face.startswith("p") and track == "a":
                look["again"] = {face: "f1"}
            yield at, "humans/faces/tracked", look
            yield at, "world/state", {"people": people}
            if event and i == 1:
                yield at, event, {"sitting_s": 30}

    yield from visit("f1", "a")
    for i in range(10):
        yield from visit()
        yield from visit("f1", "a")                 # resumed
        yield from visit()
        yield from visit("f2", "b")                 # new once, then saved
        yield from visit()
        yield from visit("f1", "a")                 # saved
        yield from visit()
        yield from visit(f"p{i}", f"p{i}")          # new provisional
        yield from visit(f"p{i}", "a")              # restored while open
    yield from visit(event="room/stood_up")
    yield from visit("f3", "c")
    yield from visit(event="memory/forgot")
    yield from visit("f4", "d")
    yield from visit(ticks=490)                      # expired
    yield from visit("f5", "e")


def encode(at, topic, body, packed):
    if packed:
        header = {"topic": topic, "at_unix_ms": at, "at_us": at * 1000}
        payload = base64.b64encode(json.dumps(body).encode()).decode()
        row = {"header": header, "payload_b64": payload}
    else:
        row = {"t": topic, "at": at, "b": body}
    return json.dumps(row) + "\n"


class Replay(unittest.TestCase):
    def test_both_formats(self):
        for packed in [False, True]:
            with self.subTest(packed=packed), tempfile.TemporaryDirectory() as folder:
                path = Path(folder) / "bus.jsonl"
                with (gzip.open if packed else open)(path, "wt") as output:
                    output.writelines(encode(*r, packed) for r in stream())
                result = subprocess.check_output([sys.executable, "-I", SCRIPT, *OPTIONS, path], text=True)
                rows = [list(map(int, row.split())) for row in result.splitlines()[-4:]]
                for phase, row in enumerate(rows):
                    self.assertEqual(row, [phase * 25, 40, 10, 19, 11, 10, 1, 2, 0, 0, 10, 1, 0])


if __name__ == "__main__":
    if "--binary" in sys.argv:
        OPTIONS = sys.argv[1:]
        del sys.argv[1:]
    unittest.main()
