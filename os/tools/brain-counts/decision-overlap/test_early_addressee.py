"""Synthetic journal tests for the first partial and ordinary addressee results."""
import gzip
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from early_addressee import measure


def row(ms, key, words=5, to="Person"):
    head = f"1798592400.{ms:03}001 host pai-mind[10]: pai-call: line {key}"
    if words is None:
        return f"{head} was said to: {to} (asked, 138 ms)\n"
    return (f"{head}, {words} words so far, seems for the lamp: false "
            f"(asked, 123 ms), said to: {to}\n")


class FirstOther(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.journal = Path(tmp.name) / "list"

    def cli(self):
        return subprocess.check_output([sys.executable, "-IB", str(Path(__file__).with_name(
            "early_addressee.py")), str(self.journal)], text=True)

    def test_five_and_more_first_eligible_only(self):
        self.journal.write_text(row(110, "a", 4) + row(120, "a", 5, "Nobody") +
                                row(240, "a", 6) + row(500, "a", 9) +
                                row(340, "a", None, "Lamp") + row(600, "a", None))
        self.assertEqual(measure([self.journal]), (1, 0, [100]))

    def test_destinations(self):
        kinds = ["Person", "Phone", "Themselves", "Pet", "Radio", "Nobody", "Own"]
        self.journal.write_text("".join(row(280, k, 5, k) for k in kinds))
        self.assertEqual(measure([self.journal]), (5, 5, []))
        self.assertIn("No paired lines", self.cli())

    def test_unmatched_and_failed(self):
        self.journal.write_text(row(110, "a") + row(120, "b", None) +
                                "1798592400.222 pai-call: line a: no answer (nothing written) after 100 ms\n")
        self.assertEqual(measure([self.journal]), (1, 1, []))

    def test_overlapping_exports_out_of_order(self):
        self.journal.write_text(row(320, "a:1", None) + row(520, "a:1", 7))
        other = self.journal.with_suffix(".gz")
        with gzip.open(other, "wt") as out:
            out.write(row(320, "a:1", None) + row(210, "a:1"))
        self.assertEqual(measure([other, self.journal, other]), (1, 0, [110]))

    def test_cli_aggregate_only(self):
        self.journal.write_text(row(120, "private") + row(220, "private", None) +
                                row(120, "b") + row(221, "b", None) +
                                row(320, "c") + row(180, "c", None) +
                                row(280, "d") + row(280, "d", None) +
                                row(250, "e") + "unrelated private text\n")
        output = self.cli()
        self.assertNotIn("private", output)
        self.assertIn("5 | 1 | 4", output)
        self.assertIn("2 | 1 | 1 | 100.5 | 140", output)

    def test_legacy_boolean_does_not_establish_destination(self):
        self.journal.write_text(row(200, "a").replace(", said to: Person", ""))
        with self.assertRaisesRegex(SystemExit, "Missing addressee"):
            measure([self.journal])


if __name__ == "__main__":
    unittest.main()
