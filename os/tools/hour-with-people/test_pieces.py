#!/usr/bin/env python3
"""pieces.py joins the pieces of one recording into one file for the counter."""

import contextlib
import gzip
import io
import json
import os
import tempfile
import unittest

import pieces


def message(topic, seq, at, boot="a"):
    return json.dumps({"header": {"boot": boot, "seq": seq, "topic": topic, "at_us": at * 1000, "at_unix_ms": at}, "payload_b64": "e30="}) + "\n"


class Pieces(unittest.TestCase):
    def join(self, first, second):
        with tempfile.TemporaryDirectory() as at:
            for name, opened, lines in (("one", gzip.open, first), ("two", open, second)):
                os.mkdir(os.path.join(at, name))
                end = ".jsonl.gz" if opened is gzip.open else ".jsonl"
                with opened(os.path.join(at, name, "voice_line" + end), "wt") as to:
                    to.writelines(lines)
            steps, out = os.path.join(at, "steps.json"), os.path.join(at, "out.jsonl")
            with open(steps, "w") as to:
                json.dump({"log": [{"step": 1, "what": "begin", "at": 1_000_000}, {"step": 1, "what": "end", "at": 1_100_000}]}, to)
            told = io.StringIO()
            with contextlib.redirect_stdout(told):
                pieces.main(steps, out, os.path.join(at, "two"), os.path.join(at, "one"))
            with open(out) as rows:
                return [json.loads(row)["header"]["seq"] for row in rows], told.getvalue()

    def test_two_that_overlap_are_one_and_nothing_is_in_it_twice(self):
        said = [message("voice/line", n, 990_000 + n * 20_000) for n in range(8)]
        numbers, told = self.join(said[:5] + ['{"notice":"cut'], said[3:])
        self.assertEqual(numbers, list(range(8)))
        self.assertNotIn("MISSING", told)
        self.assertNotIn("DON'T COVER", told)

    def test_a_topic_that_stops_before_its_piece_is_said(self):
        with tempfile.TemporaryDirectory() as at:
            piece = os.path.join(at, "one")
            os.mkdir(piece)
            for topic, until in (("world/state", 40), ("gate/senses", 120), ("gate/muted", 120), ("voice/line", 5)):
                with open(os.path.join(piece, topic.replace("/", "_") + ".jsonl"), "w") as to:
                    to.writelines(message(topic, n, 1_000_000 + n * 1000) for n in range(until))
            with open(os.path.join(at, "steps.json"), "w") as to:
                json.dump({"log": [{"step": 1, "what": "begin", "at": 1_000_000}]}, to)
            told = io.StringIO()
            with contextlib.redirect_stdout(told):
                pieces.main(os.path.join(at, "steps.json"), os.path.join(at, "out.jsonl"), piece)
            self.assertIn("world/state STOPS in one", told.getvalue())
            self.assertEqual(told.getvalue().count("STOPS"), 1, "nobody spoke for a while: no fault")

    def test_a_hole_between_two_is_said(self):
        said = [message("voice/line", n, 990_000 + n * 20_000) for n in range(8)]
        _, told = self.join(said[:2], said[5:])
        self.assertIn("voice/line: 5 messages, 3 MISSING", told)
        self.assertIn("80.0 s with nothing", told)

    def test_two_programs_on_one_topic_have_numbers_of_their_own(self):
        _, told = self.join([message("voice/line", 5, 990_000), message("voice/line", 900, 1_000_000, "b")],
                            [message("voice/line", 6, 1_100_000), message("voice/line", 901, 1_110_000, "b")])
        self.assertNotIn("MISSING", told)

    def test_an_hour_the_pieces_dont_reach_is_said(self):
        _, told = self.join([message("voice/line", 0, 990_000)], [message("voice/line", 1, 1_050_000)])
        self.assertIn("DON'T COVER", told)


if __name__ == "__main__":
    unittest.main()
