"""No model or recordings required."""

import io
import unittest
from contextlib import redirect_stdout

from pairs import report, windows
from photos import photos, summarize


def line(first=1, last=40, person=5, text="hello"):
    return {
        "Start_Frame": first,
        "End_Frame": last,
        "Participant_ID": person,
        "Transcription": text,
    }


class Cases(unittest.TestCase):
    def setUp(self):
        self.boxes = {i: {5: {"x1": 50}, 2: {"x1": 10}} for i in range(1, 41)}

    def test_left_right_and_other(self):
        for person, label in [(2, 0), (5, 1), (7, None)]:
            self.assertEqual(
                list(windows(self.boxes, [line(person=person)])),
                [(1, [2, 5], label), (21, [2, 5], label)],
            )

    def test_partial_speech_overlap_or_missing_face(self):
        self.assertFalse(list(windows(self.boxes, [line(last=19)])))
        self.assertFalse(list(windows(self.boxes, [line(text="[L]")])))
        self.assertFalse(list(windows(self.boxes, [line(), line(20, 21, 2)])))
        self.boxes[1].pop(2)
        self.assertEqual(list(windows(self.boxes, [line()])), [(2, [2, 5], 1)])

    def test_tie_double_and_silence_do_not_count_as_correct(self):
        out = io.StringIO()
        with redirect_stdout(out):
            report(
                [
                    {"primary": True, "truth": 0, "mean": [0, 0], "positives": pair}
                    for pair in ([13, 12], [13, 13], [12, 12], [12, 13])
                ]
            )
        for key in ("exact", "both", "neither", "wrong"):
            self.assertIn(f"'{key}': 1", out.getvalue())
        self.assertIn("'rank': 0", out.getvalue())

    def test_missing_is_a_miss_and_bad_order_fails(self):
        labels = list(photos())
        self.assertEqual(len({name for name, _, _ in labels}), 100)
        self.assertEqual(sum(y for _, y, _ in labels), 50)
        rows = [
            {
                "at_unix_ms": i * 2000,
                "xgaze_deg": None,
                "head_iris_deg": 16,
                "fused_deg": 16 if y else 17,
                "blend_deg": 16,
            }
            for i, (_, y, _) in enumerate(labels, start=1)
        ]
        out = io.StringIO()
        with redirect_stdout(out):
            summarize(rows)
        self.assertIn("xgaze_deg 0 /100", out.getvalue())
        self.assertIn("head_iris_deg 50 /100", out.getvalue())
        self.assertIn("fused_deg 100 /100", out.getvalue())
        with self.assertRaises(ValueError):
            summarize(rows[::-1])
        with self.assertRaises(ValueError):
            summarize(rows[:-1])
