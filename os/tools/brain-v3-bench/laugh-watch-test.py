#!/usr/bin/env python3
"""Tests for laugh_watch.py: the tap line is parsed, and the report says counts, kinds and times, never words.

    python3 -B -I os/tools/brain-v3-bench/laugh-watch-test.py
"""
import contextlib
import io
import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import laugh_watch  # noqa: E402


def line(topic, at_us, payload):
    return json.dumps({"topic": topic, "at_us": at_us, "seq": 1}) + " " + (
        payload if isinstance(payload, str) else json.dumps(payload))


class LaughWatch(unittest.TestCase):
    def report(self, lines):
        rows = [(topic,) + laugh_watch.parse(text) for topic, text in lines]
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            laugh_watch.report(rows)
        return out.getvalue()

    def test_a_laugh_heard_told_kept_and_stepped_on_is_reported_without_words(self):
        said = self.report([
            ("ears/classes", line("ears/classes", 1_000_000, {"scores": {"laughter": 0.01}, "own_voice": "unknown"})),
            ("ears/classes", line("ears/classes", 1_500_000, {"scores": {"laughter": 0.12}, "own_voice": "unknown"})),
            ("ears/classes", line("ears/classes", 1_700_000, "<12 bytes>")),
            ("voice/state", line("voice/state", 1_200_000, {"state": "resting"})),
            ("world/events", line("world/events", 1_550_000, {"kind": "laughed", "at_us": 1_550_000})),
            ("world/state", line("world/state", 1_600_000, {"heard": {"laughed_ms_ago": 50},
                                                            "people": [{"words": "SECRET"}]})),
            ("thought/step", line("thought/step", 2_400_000, {"id": "s9", "cause": "change",
                                                              "answers": {"seeing": "he laughed, SECRET"},
                                                              "actions": [{"kind": "body"}]})),
        ])
        self.assertIn("laughter max 0.120, over 0.05 in 1", said)
        self.assertIn("laughed at ['+50 ms']", said)
        self.assertIn("1 with a laugh heard, first at +100 ms (laughed_ms_ago 50)", said)
        self.assertIn("step s9: cause change, +850 ms after laughed", said)
        self.assertIn("an answer names a laugh: yes", said)
        self.assertNotIn("SECRET", said)

    def test_no_laugh_says_so(self):
        said = self.report([
            ("ears/classes", line("ears/classes", 1, {"scores": {"laughter": 0.0}})),
            # Someone spoke, and nobody laughed.
            ("world/state", line("world/state", 2, {"heard": {"spoke_ms_ago": 50}})),
        ])
        self.assertIn("over 0.05 in 0", said)
        self.assertIn("laughed at []", said)
        self.assertIn("0 with a laugh heard", said)


if __name__ == "__main__":
    unittest.main()
