"""Made-up stream starts and completions. No lamp data or service."""
import contextlib
import gzip
import io
import json
from pathlib import Path
import tempfile
import unittest

from prefix_gap import BANDS, band, read, tell


def ask(key, at, word, pictures=None):
    return dict(id=key, at_ms=at, by="stream", what="asked",
                facts=dict(cause="clock", round=1, model="Qwen", pictures=pictures or []),
                words=dict(messages=[dict(role="system", content={"part": "abc"}),
                                     dict(role="user", content=word)]))


def answer(key, at, how="whole"):
    return dict(id=key, at_ms=at, by="stream", what="answered", facts=dict(ended=how, round=1))


class Prefix(unittest.TestCase):
    def measure(self, rows, end=50000):
        rows += [{"what": "part", "is": "abc", "text": "PRIVATE"}, {"at_ms": end}]
        with tempfile.TemporaryDirectory() as folder:
            body = b"".join(json.dumps(r).encode() + b"\n" for r in rows)
            Path(folder, "day.a.jsonl").write_bytes(body)
            Path(folder, "day.b.jsonl.gz").write_bytes(gzip.compress(body))
            return read(folder, 0, end)

    def test_windows_drops_and_parts(self):
        groups, audit = self.measure([
            ask("outside", 50000, "omit"), answer("b", 11000, "failed"),
            ask("b", 10000, "abcd", [25]), ask("a", -5000, "abc"),
            answer("a", 0), ask("c", 16000, "ab"), answer("c", 17000),
            ask("d", 48000, "z")])
        self.assertFalse(audit)
        self.assertEqual(groups["10", "picture"]["prefix"], 10)
        self.assertEqual(groups["unknown", "text"]["prefix"], 9)
        self.assertEqual(groups[">30", "text"]["prefix"], 7)
        self.assertEqual(groups["unknown", "text"]["text_pair_prefix"], 0)
        self.assertEqual(groups[">30", "text"]["text_pair_prefix"], 7)
        self.assertEqual(sum(c["starts"] for c in groups.values()), 3)

    def test_bands(self):
        for i, ms in enumerate([4000, 9999, 10000, 15000, 20000, 30000]):
            self.assertEqual(band(ms, -1000, 0), BANDS[i])
            self.assertEqual(band(ms+1, -1000, 0), BANDS[i+1])
        self.assertEqual(band(1, 0, 2), "unknown")

    def test_exact_ten_and_thirty_are_in_middle_group(self):
        rows = [ask("seed", -1, "secret"), answer("seed", 0)]
        at = 0
        for i in range(100):
            at += (9999, 10000, 30000, 30001)[i % 4]
            rows.extend([ask(str(i), at, "secret"), answer(str(i), at)])
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            tell(*self.measure(rows, end=at + 1))
        for label, n in (("<10", 25), ("10–30", 50), (">30", 25)):
            self.assertIn(f"| {label} | {n} | {n}.00% | 100.00% |", out.getvalue())
        self.assertIn("| ≤10 s | 50.00% |", out.getvalue())
        self.assertIn("| ≤30 s | 75.00% |", out.getvalue())

    def test_missing_message_breaks_chain(self):
        groups, audit = self.measure([ask("a", 0, "first"), ask("b", 100, {"part": "missing"}),
                                      ask("c", 200, "first")])
        self.assertEqual(audit["missing pages"], 1)
        self.assertEqual(groups["unknown", "text"]["pairs"], 0)

    def test_unpaired_counts_zero_and_no_text_leaks(self):
        rows = [r for i in range(100) for r in (ask(str(i), i*200, "secret"), answer(str(i), i*200+1))]
        for extra in ([], [ask("extra", 20000, "secret")]):
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                tell(*self.measure(rows + extra))
            text = output.getvalue()
            self.assertNotIn("PRIVATE", text)
            self.assertNotIn("secret", text)
            self.assertIn("≤4 s | 99.01% | 99.01%" if extra else "No percentage", text)
