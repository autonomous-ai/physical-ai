"""No recorded material or model is needed. python3 -B -m unittest test_pace"""
import contextlib
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import pace


class Pace(unittest.TestCase):
    def test_no_inferred_delay(self):
        self.assertEqual(pace.seconds("thinking: 4 minutes\nagain in: 0\nactions: none"), 0)
        self.assertEqual(pace.seconds("Again in: 0.5 seconds"), 0.5)
        for bad in ("again in: -1", "again in: 2 min", "again in: 3-5 s",
                    "again in: 5\nagain in: 4", "my notes: again in: 3"):
            self.assertIsNone(pace.seconds(bad), bad)

    def test_selected_metadata_only(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "bus.jsonl"
            steps = [{"at_us": 1, "attends": {"to": "thing", "what": "PRIVATE"}},
                     {"at_us": 2500001, "cause": "clock", "answers": {"notes": "PRIVATE"}},
                     {"at_us": 4000001, "cause": "change", "withheld": "care"}]
            path.write_text("".join(json.dumps(dict(t="thought/step", b=step)) + "\n" for step in steps))
            cases = list(pace.prompts({"empty": [directory, 2]}))
            self.assertEqual(len(cases), 10)
            self.assertEqual(cases[0][1], "record+summary")
            self.assertIn("2.5 seconds", cases[0][2][-1]["content"])
            self.assertNotIn("PRIVATE", str(cases))
            self.assertEqual([c[1] for c in cases[1:]], ["summary"] * 9)
            with self.assertRaises(ValueError):
                pace.selected(path, 3)

    @patch("sys.argv", ["pace.py", "--run"])
    @patch("pace.completion", side_effect=[TimeoutError(), "no number"] + ["again in: 0"] * 8)
    def test_failures_stay_in_the_denominator(self, model):
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            self.assertEqual(pace.main(), 1)
        self.assertEqual(model.call_count, 10)
        self.assertIn("unread 2 of 10", output.getvalue())
