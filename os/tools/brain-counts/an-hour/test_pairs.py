"""The ten returns in a synthetic hour. No lamp, network or model needed."""
from contextlib import redirect_stdout
import gzip
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pairs


class Pairs(unittest.TestCase):
    def record(self, marks=None, compressed=False, step=60_000, **changes):
        cases, bus = [], []
        for n, case in enumerate(pairs.hour.cases_of(pairs.hour.HERE / "an-hour.json"), 1):
            key, at = case["id"], 1_000_000 + n * step
            change = changes.get(str(n))
            if change == "absent":
                continue
            cases.append(dict(id=key, said=[{"from": at, "to": at + 2000}]))
            if change == "unheard":
                continue
            line = dict(line=key, start_us=at * 1000)
            bus.append(dict(t="hearing/line", at=at + 150, b=line))
            bus.append(dict(t="hearing/line", at=at + 2600, b=dict(line, words="PRIVATE_CANARY", sound={"for_ms": 2000})))
            if change == "ring":
                bus.append(dict(t="voice/line", at=at + 2700, b=dict(own="reminder", text="PRIVATE_CANARY")))
            if change == "ignored":
                continue
            bus.append(dict(t="call/verdict", at=at + 2800, b=dict(line=key, settled=True, called={"open": True})))
            if change != "silent":
                answer = "PRIVATE_CANARY"
                if change != "wrong":
                    answer += " " + " ".join(group[0] for group in case.get("holds", []))
                bus.append(dict(t="voice/line", at=at + 3500, b=dict(answers=key, text=answer, cut=change == "cut")))
        with tempfile.TemporaryDirectory() as folder, redirect_stdout(io.StringIO()) as output:
            for name, rows in (("cases", cases), ("bus", bus)):
                path = Path(folder) / (name + ".jsonl")
                with (gzip.open(str(path) + ".gz", "wt") if compressed else path.open("w")) as stream:
                    for row in rows:
                        print(json.dumps(row), file=stream)
            totals = pairs.report(folder, marks or {})
        self.assertEqual(sum(totals.values()), 10)
        self.assertNotIn("PRIVATE_CANARY", output.getvalue())
        return totals, output.getvalue()

    def test_no_words_or_automatic_marks_for_reader(self):
        totals, table = self.record()
        self.assertEqual(totals, {"expected words": 6, "needs reader": 4})
        self.assertIn("hour-02 | hour-31 | 1740 | reply | reply | expected words", table)
        self.assertEqual(self.record(compressed=True), (totals, table))

    def test_keep_exclusions(self):
        totals, _ = self.record(**{"2": "unheard", "34": "absent", "36": "ring", "38": "unheard"})
        for reason in ("no pair", "not played", "rung into", "not heard"):
            self.assertEqual(totals[reason], 1)
        self.assertEqual(self.record(step=25_000)[0], {"too early": 10})

    def test_source_and_return_separate(self):
        totals, table = self.record(**{"11": "wrong", "12": "cut", "43": "ignored", "47": "silent", "31": "wrong"})
        self.assertIn("hour-11 | hour-38 | 1620 | check wording | reply | expected words", table)
        self.assertIn("hour-12 | hour-41 | 1740 | check cut | reply | needs reader", table)
        for reason in ("return not taken", "return without words", "check answer"):
            self.assertEqual(totals[reason], 1)

    def test_reader_and_cut(self):
        totals, table = self.record({"hour-45": True, "hour-50": False}, **{"34": "cut", "21": "silent"})
        self.assertEqual(totals, {"expected words": 5, "needs reader": 3, "reader yes": 1, "reader no": 1})
        self.assertIn("hour-21 | hour-52 | 1860 | no reply | reply | needs reader", table)


if __name__ == "__main__":
    unittest.main()
