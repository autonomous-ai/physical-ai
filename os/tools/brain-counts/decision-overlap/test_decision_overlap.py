"""Offline fixtures for the two pai-call clocks."""
import gzip
import io
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from decision_overlap import main, measure, millis, read, stats


def pair(label, a=500, b=650, da=400, db=300, settled=700, result="Yes", called=True):
    def event(at, msg):
        return f"1798592400.{at:03}111 host pai-mind[123]: pai-call: line {label}{msg}\n"
    return (event(a, f" was said to: Lamp (asked, {da} ms)"),
            event(b, f", quiet for 200 ms, finished: {result} (asked, {db} ms), by the sound 87 of 100"),
            event(settled, " settled: " + ("called by ForMe" if called else "not called") + " after 710 ms"))


class Timings(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.file = Path(tmp.name) / "journal"

    def run_rows(self, *parts):
        self.file.write_text("".join(s for part in parts for s in part))
        return measure(read([self.file]), 0, 2000000000000)

    def test_both_orders_and_ties(self):
        _, samples = self.run_rows(pair("a:b"), pair("b", b=450), pair("tie", b=500))
        self.assertEqual(stats(samples["of those, overlapping"]), (3, 3, 1, 1, 1, 150, 50))

    def test_disjoint_and_touching(self):
        _, samples = self.run_rows(pair("a", db=149), pair("b", db=150))
        self.assertEqual(stats(samples["one each"]), (2, 0, 2, 0, 0, 150, "-"))

    def test_settlement_and_finish_must_support_a_wait(self):
        counts, samples = self.run_rows(pair("a", settled=600), pair("b", result="No"),
                                        pair("c", called=False), pair("d")[:2])
        self.assertEqual(counts["settled before both returned"], 1)
        self.assertEqual(counts["other settlement or unfinished"], 2)
        self.assertEqual(counts["no settlement"], 1)
        self.assertEqual(list(samples), ["one each"])

    def test_missing_and_repeated_answers(self):
        counts, samples = self.run_rows(pair("a")[:1], pair("b")[1:], pair("c"), pair("c")[:1],
                                        pair("d", result="NotKnown"), pair("e"),
                                        ["1798592400.2 pai-call: line e: WhomAtAPause(44) is asked no longer (4 ms)\n"])
        self.assertEqual(counts["whom only"], 1)
        self.assertEqual(counts["finished only"], 1)
        self.assertEqual(counts["repeated, cancelled or reused"], 2)
        self.assertEqual(counts["finish unknown"], 1)
        self.assertFalse(samples)

    def test_gzip_overlap_reversed_and_partial_files(self):
        gz = self.file.with_suffix(".gz")
        a,b,c = pair("a")
        self.file.write_text(b + c)
        with gzip.open(gz, "wt") as out:
            out.write(a + b)
        _, samples = measure(read([self.file, gz, self.file]), 0, 2000000000000)
        self.assertEqual(samples["of those, overlapping"], [(150, 150)])

    def test_window(self):
        self.run_rows(pair("a"))
        rows = read([self.file])
        t = millis("1798592400.0")
        self.assertEqual(measure(rows, t+101, t+900)[0]["crosses window"], 1)
        self.assertEqual(measure(rows, t, t+650)[0]["crosses window"], 1)
        self.assertEqual(measure(rows, t+100, t+651)[1]["one each"], [(150, 150)])

    def test_iso_and_unix(self):
        self.assertEqual(millis("2026-12-30T08:00:00.023456+07:00"), millis("2026-12-30T01:00:00.023456Z"))
        self.assertEqual(millis("1970-01-01T07:00:01.234567+07:00"), millis("1.234567"))

    def test_cli_aggregates_only(self):
        self.run_rows(pair("private-id"), ["1798592400.10 pai-mind: private text\n"])
        out = io.StringIO()
        with patch.object(sys, "argv", ["check", "--from", "2026-12-30T00:00",
                                       "--to", "2026-12-31T00:00", str(self.file)]), redirect_stdout(out):
            main()
        self.assertNotIn("private", out.getvalue())
        self.assertIn("of those, overlapping | 1 | 1 | 1 | 0 | 0 | 150 | -", out.getvalue())


if __name__ == "__main__":
    unittest.main()
