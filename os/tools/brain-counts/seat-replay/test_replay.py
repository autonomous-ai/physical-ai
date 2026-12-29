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


def stream(gaps=None, short_last=False):
    at = 1_798_110_000_000

    def visit(face=None, track=None, ticks=4, event=None, first_ms=250):
        nonlocal at
        for i in range(ticks):
            at += first_ms if i == 0 else 250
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

    if gaps is not None:
        # Start on a tick so only the 0 and 25 ms offsets see the 40 ms gap.
        yield from visit("a", "a", first_ms=0)
        for index in range(gaps):
            short = short_last and index == gaps - 1
            yield from visit(ticks=1 if short else 4)
            yield from visit("b", "b", first_ms=40 if short else 250)
        return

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


def recording(mode):
    yield json.dumps({"recording": {"format": 1, "boot": "test", "recv_us": 1,
                                    "recv_unix_ms": 1_798_110_000_000}}) + "\n"
    topic = "humans/faces/tracked"
    yield json.dumps({"topic": topic, "declaration": {"type": "faces"}}) + "\n"
    yield json.dumps({"topic": topic, "notice": "source_back", "n": 1, "recv_us": 1}) + "\n"
    yield json.dumps({"header": {"topic": "other", "at_unix_ms": 1_798_110_000_000},
                      "gap": 4, "payload_skipped": 42}) + "\n"
    counts = {}
    for at, name, body in stream(9):
        n = counts[name] = counts.get(name, 0) + 1
        row = json.loads(encode(at, name, body, True))
        header = row["header"]
        header.update(seq=n, boot="first", source="test")
        if name == topic:
            if mode in ("lost", "jump") and 5 <= n <= 8:
                continue
            if mode in ("lost", "declared") and n == 9:
                row["gap"] = 4
            if mode == "reordered" and n in (4, 5):
                header["seq"] = 9 - n
            if mode == "duplicate" and n == 5:
                header["seq"] = 4
            if mode in ("boot", "source") and n >= 9:
                header[mode] = "second"
                header["seq"] -= 8
        yield json.dumps(row) + "\n"


class Replay(unittest.TestCase):
    def replay(self, packed, lines):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "bus.jsonl"
            with (gzip.open if packed else open)(path, "wt") as output:
                output.writelines(lines)
            return subprocess.run([sys.executable, "-I", SCRIPT, *OPTIONS, path],
                                  text=True, capture_output=True)

    def test_first_gap(self):
        topic = "humans/faces/tracked"
        for packed in (False, True):
            for mode in ("plain", "escaped", "truncated", "invalid"):
                with self.subTest(packed=packed, mode=mode):
                    lines = []
                    for at, name, body in stream(9):
                        line = encode(at, name, body, packed)
                        if name == topic and not body["faces"] and at <= 1_798_110_002_000:
                            if mode == "escaped":
                                line = line.replace(topic, r"humans\/faces\/tracked")
                            elif mode == "truncated":
                                line = line.split(topic)[0] + "humans/fa\n"
                            elif mode == "invalid":
                                line = encode(at, name, None, packed)
                        lines.append(line)
                    result = self.replay(packed, lines)
                    if mode in ("truncated", "invalid"):
                        self.assertNotEqual(result.returncode, 0)
                        self.assertEqual(result.stdout, "")
                        if mode == "truncated":
                            self.assertIn("Malformed input rows: 4", result.stderr)
                    else:
                        self.assertEqual(result.returncode, 0, result.stderr)
                        self.assertIn("Completeness unknown", result.stderr)
                        self.assertEqual(result.stdout.splitlines()[1].split()[0], "76")
                        self.assert_counts(result, [9] * 4)

    def assert_counts(self, result, openings):
        rows = [list(map(int, row.split())) for row in result.stdout.splitlines()[-4:]]
        self.assertEqual([(r[0], r[4], r[1]) for r in rows],
                         [(25 * i, 1, n) for i, n in enumerate(openings)])

    def test_recorder(self):
        for mode in ("lost", "jump", "declared", "duplicate", "reordered", "boot", "source"):
            with self.subTest(mode=mode):
                result = self.replay(True, recording(mode))
                if mode in ("lost", "jump", "declared", "duplicate"):
                    self.assertNotEqual(result.returncode, 0)
                    self.assertEqual(result.stdout, "")
                    self.assertIn("sequence", result.stderr)
                else:
                    self.assertEqual(result.returncode, 0, result.stderr)
                    self.assert_counts(result, [9] * 4)

    def test_phase_boundary(self):
        for packed in (False, True):
            for short in (False, True):
                with self.subTest(packed=packed, short=short):
                    result = self.replay(packed, (encode(*r, packed) for r in stream(10, short)))
                    self.assertEqual(result.returncode, 0, result.stderr)
                    self.assert_counts(result, [10, 10, 9, 9] if short else [10] * 4)

    def test_both_formats(self):
        for packed in [False, True]:
            with self.subTest(packed=packed):
                result = self.replay(packed, (encode(*r, packed) for r in stream()))
                self.assertEqual(result.returncode, 0, result.stderr)
                rows = [list(map(int, row.split())) for row in result.stdout.splitlines()[-4:]]
                for phase, row in enumerate(rows):
                    self.assertEqual(row, [phase * 25, 40, 10, 19, 11, 10, 1, 2, 0, 0, 10, 1, 0])


if __name__ == "__main__":
    if "--binary" in sys.argv:
        OPTIONS = sys.argv[1:]
        del sys.argv[1:]
    unittest.main()
