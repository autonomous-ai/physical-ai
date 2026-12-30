"""Synthetic records only. No device, network or saved lamp data."""
import contextlib
import gzip
import io
import json
from pathlib import Path
import tempfile
import unittest

import picture_meter as meter


def ask(key, at, size=90, cause="change", model="Qwen", turn=1):
    return {"by": "stream", "what": "asked", "id": key, "at_ms": at,
            "words": {"text": "PRIVATE"}, "facts": {"cause": cause, "model": model,
            "round": turn, "pictures_kb": size}}


def encode(rows):
    return b"".join(json.dumps(row).encode() + b"\n" for row in rows)


class TestPictureMeter(unittest.TestCase):
    def sample(self, rows, end=3_600_000, extra=b""):
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, "day.one.jsonl").write_bytes(encode(rows) + extra)
            return meter.read_record(tmp, 0, end)

    def test_cross_midnight(self):
        self.assertEqual(meter.time_ms("2026-12-31T00:01") - meter.time_ms("2026-12-30T23:59"), 120000)
        self.assertEqual(meter.time_ms("1970-01-01T07:00"), 0)

    def test_overlap_gzip_and_partial_replies(self):
        rows = [ask("a", 0, 102, "clock"), ask("b", 300, 40), ask("c", 1000),
                ask("d", 130, 0, "skills"), ask("d", 131, None, "skills", turn=2),
                ask("e", 10, 0, "once"), ask("f", 200, 99, model="other"),
                {"by": "stream", "what": "answered", "id": "a", "at_ms": 800, "facts": {"ended": "failed"}}]
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, "day.1.jsonl").write_bytes(encode(rows[:2]))
            Path(tmp, "day.2.jsonl.gz").write_bytes(gzip.compress(encode(rows[4:])) +
                                                    gzip.compress(encode(rows[:4][::-1])))
            s = meter.read_record(tmp, 0, 1000)
        self.assertTrue(s.usable())
        self.assertEqual((s.asks[meter.STEP], s.sizes[meter.STEP]), (2, 142))
        self.assertEqual(s.causes, dict(change=1, clock=1, skills=1, once=1))
        self.assertEqual(s.audit, {"duplicates": 2, "other rounds": 1, "other model": 1})

    def test_savings_are_hours_not_raw_totals(self):
        a = self.sample([ask("PRIVATE", 0, 100), ask("b", 3_600_000)])
        b = self.sample([ask("PRIVATE", 0, 60), ask("b", 1_800_000)], 1_800_000)
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            meter.compare([("old", a), ("new", b)])
        self.assertIn("-20.0%", output.getvalue())
        self.assertNotIn("PRIVATE", output.getvalue())

    def test_bad_input_never_claims_savings(self):
        base = self.sample([ask("a", 0), ask("z", 3_600_000)])
        for broken in (self.sample([ask("a", 0)]),
                       self.sample([ask("a", 0), ask("z", 3_600_000)], extra=b"not json"),
                       self.sample([ask("a", 0), ask("a", 0, 3), ask("z", 3_600_000)]),
                       self.sample([ask("a", 0, None), ask("z", 3_600_000)]),
                       self.sample([ask("a", 0, -1), ask("z", 3_600_000)]),
                       self.sample([ask("a", 0, cause="PRIVATE"), ask("z", 3_600_000)]),
                       self.sample([ask("a", 0, model=None), ask("z", 3_600_000)]),
                       self.sample([{"at_ms": 0}, {"at_ms": 3_600_000}])):
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                meter.compare([("old", base), ("new", broken)])
            self.assertNotIn("%", output.getvalue())
            self.assertNotIn("PRIVATE", output.getvalue())

    def test_image_bound(self):
        self.assertEqual(meter.image_bound("where a thing is", 130, 0), (130, "upper"))
        for kind in ("what it sees", "a moment kept", "a step"):
            self.assertEqual(meter.image_bound(kind, 50, 200), (200, "upper"))
            self.assertEqual(meter.image_bound(kind, 50, 200, 0), (0, "exact"))
        self.assertEqual(meter.image_bound("new kind", 80, 90), (None, "unknown"))


if __name__ == "__main__":
    unittest.main()
