#!/usr/bin/env python3
"""count.py on a recording made here."""
import base64
import importlib.util
import json
import pathlib
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("count", HERE / "count.py")
count = importlib.util.module_from_spec(spec)
spec.loader.exec_module(count)
S = 1_000_000


def row(topic, at, payload):
    return json.dumps({"header": {"topic": topic, "at_us": int(at * S)}, "payload_b64": base64.b64encode(json.dumps(payload).encode()).decode()})


def state(at, kind=None, strength="small", since=0):
    return row("expression/state", at, {"mood": {"felt": {"kind": kind, "strength": strength, "since_us": int(since * S)} if kind else None}})


def feel(at, what):
    return row("act/request", at, {"id": f"t{at}", "from": "thought", "action": {"kind": "feel", "what": what, "args": {"why": "SECRET WORDS"}}})


def move(at, since, kind, what):
    return row("act/request", at, {"id": f"feeling-{int(since * S)}", "from": "expression", "action": {"kind": kind, "what": what}})


def end(at, since, outcome, why=None):
    return row("robot/outcome", at, {"ask": f"feeling-{int(since * S)}", "outcome": outcome, "why": why})


class Count(unittest.TestCase):
    def told(self, *rows):
        with tempfile.TemporaryDirectory() as folder:
            path = pathlib.Path(folder, "rec.jsonl")
            path.write_text("\n".join(("not a message", '{"header": null}', *rows)) + "\n")
            return "\n".join(count.table(*count.gather(count.read(path))))

    def test_each_feeling_with_its_strength_its_time_and_what_became_of_its_move(self):
        told = self.told(
            feel(1, "calm"), state(0), state(10, "happy", "big", 10), move(10, 10, "act", "delight"), end(16, 10, "did"), feel(12, "happy"),
            feel(14, "calm"), state(40, "happy", "big", 10), state(41, "happy", "small", 41), state(61, "happy", "small", 41),
            feel(61, "sad"), state(62, "sad", "medium", 62), move(62, 62, "body", "look_down"), end(63, 62, "cut", "outranked"), state(100, "sad", "medium", 62),
            state(120))
        self.assertIn("2 minutes: 3 feelings, felt 73% of the time.", told)
        self.assertIn("| happy | 2 | 1 / 0 / 1 | 30 | 1 | 0 | 1 |", told)
        self.assertIn("| sad | 1 | 0 / 1 / 0 | 38 | 0 | 1 | 0 |", told)
        self.assertIn("The same feeling twice in a row: 1 of 2.", told)
        self.assertIn("Moves not made whole: look_down: cut outranked.", told)
        self.assertIn("The thinking named a feeling 4 times:", told)
        for said in ("calm, nothing felt 1", "calm, something felt 1", "the one it felt 1", "another 1"):
            self.assertIn(said, told)
        self.assertNotIn("SECRET", told)

    def test_nothing_felt_and_nothing_said(self):
        self.assertIn("0 feelings, felt 0% of the time.", self.told(state(0), state(60)))
        self.assertIn("nothing to count", self.told())


if __name__ == "__main__":
    unittest.main()
