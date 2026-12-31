"""Only invented exports. Check that the slow middle file cannot disappear."""
import gzip
import json
import lzma
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from lamp_d4 import timestamp
from qwen_input import records
from qwen_trial import bus


class ExportTest(unittest.TestCase):
    def setUp(self):
        root = tempfile.TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.folder = Path(root.name)
        self.day = self.folder / "day.private-middle.jsonl"

    def invoke(self, name, *args):
        cmd = [sys.executable, "-B", str(Path(__file__).with_name(name + ".py")), *args]
        result = subprocess.run(cmd, capture_output=True, text=True)
        self.assertNotIn("private-", result.stdout + result.stderr)
        return result

    def test_mixed_hour(self):
        at = timestamp("2026-12-31", "09:45")
        for i, (method, pack) in enumerate((("a", bytes), ("private-middle", lzma.compress), ("z", gzip.compress))):
            start = at + i * 10000
            first = 2400 if i == 1 else 100
            step = dict(by="stream", id=f"private-{i}")
            rows = [dict(step, what="asked", at_ms=start, facts=dict(model="qwen", cause="change")),
                    dict(step, what="answered", at_ms=start + 3000,
                         facts=dict(first_ms=first, took_ms=first + 100, ended="whole"))]
            if i == 2:
                rows.append(dict(at_ms=at + 60000))
            (self.folder / f"day.{method}.jsonl").write_bytes(pack(b"\n".join(json.dumps(r).encode() for r in rows)))
        args = ("qwen_hours", self.folder, "2026-12-31", "09:45", "09:46")
        ok = self.invoke(*args)
        self.assertEqual(ok.returncode, 0, ok.stderr)
        self.assertIn("| 3 | 3 | 100 / 2400 | 2 |", ok.stdout)
        self.day.write_bytes(self.day.read_bytes()[:-1])
        bad = self.invoke(*args)
        self.assertNotEqual(bad.returncode, 0)
        self.assertEqual(bad.stdout, "")

    def test_split_members(self):
        row = dict(at_ms=42, words="x" * (2 << 20))
        text = json.dumps(row).encode()
        for pack in (gzip.compress, lzma.compress):
            a, b = pack(text[:10]), pack(text[10:])
            self.day.write_bytes(a + b"\0" * 4 + b)
            self.assertEqual(list(records(self.folder)), [row])

    def test_bad_second_member(self):
        for pack in (gzip.compress, lzma.compress):
            good = pack(b'{"at_ms":0}\n')
            broken = bytearray(good)
            broken[15] ^= 1
            for bad in (broken, good[:-1], b"junk"):
                self.day.write_bytes(good + bad)
                with self.assertRaises(ValueError):
                    list(records(self.folder))
                with self.assertRaises(ValueError):
                    list(bus([self.day]))

    def test_packed_bus_directory(self):
        path = self.folder / "bus.jsonl.xz"
        path.write_bytes(lzma.compress(b'{"at":1,"t":"act/request","b":{}}\n'))
        self.assertEqual(list(bus([self.folder])), [(1, "act/request", {})])
        (self.folder / "rec.jsonl").write_bytes(b"")
        with self.assertRaises(ValueError):
            list(bus([self.folder]))
