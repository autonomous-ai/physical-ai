"""Two requests, one shared answer or two independent ones."""
import io
import json
import tempfile
from pathlib import Path
import unittest
from contextlib import redirect_stdout

from pair_trace import CASES, show, trace_pair
from test_distinct_calls import turn, pair


class PairTraceTest(unittest.TestCase):
    def show(self, events, bus=None):
        c = pair(events, "Hey Lamp what day is it")
        c["said"][0]["words"] = "Hey Lamp look around"
        out = io.StringIO()
        with redirect_stdout(out):
            trace_pair(1, c, bus or {})
        return out.getvalue()

    def test_single_line_in_both_windows(self):
        events = turn("private", 4600)
        events[1]["b"]["words"] = "Hey Lamp what day is it"
        report = self.show(events)
        self.assertEqual(report.count("credited AB"), 1)
        self.assertIn("0/2,4/4", report)
        self.assertIn("said+4700", report)
        self.assertNotIn("private", report)
        self.assertNotIn("Lamp", report)

    def test_separate_lines_and_earlier_observation(self):
        first = turn("hidden", 800)
        first[1]["b"]["words"] = "Look around"
        result = self.show(first + turn("other", 4200), {"hidden": [(7800, "whole")]})
        self.assertIn("credited A T-200", result)
        self.assertIn("2/2,0/4", result)
        self.assertIn("credited AB", result)
        self.assertIn("whole+6800", result)
        self.assertNotIn("hidden", result)

    def test_missing_turn_in_case_does_not_gain_credit(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            with open(root / "cases.jsonl", "w") as stream:
                for i in range(1, 25):
                    c = pair(turn("other", 4500))
                    c["id"] = CASES.get(i, "unused")
                    print(json.dumps(c), file=stream)
            with open(root / "bus.jsonl", "w") as stream:
                for event in turn("missing", 1700) + turn("other", 4500):
                    print(json.dumps(event), file=stream)
            out = io.StringIO()
            with redirect_stdout(out):
                show(root)
            self.assertEqual(out.getvalue().count("credited - T+700"), 3)
            self.assertEqual(out.getvalue().count("credited AB"), 3)
