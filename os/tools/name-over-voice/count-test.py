#!/usr/bin/env python3
"""python3 -B count-test.py: a made-up list with two calls, one of them missed, and three names nobody said."""
import contextlib
import io
import json
import os
import tempfile
import unittest

import count

S = 1_000_000


def run(rows, cases):
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w", encoding="utf-8") as out:
            out.writelines(json.dumps({"at": at // 1000, "t": topic, "by": by, "b": body}) + "\n" for at, topic, by, body in sorted(rows, key=lambda row: row[0]))
        with open(os.path.join(folder, "cases.jsonl"), "w", encoding="utf-8") as out:
            out.writelines(json.dumps(case) + "\n" for case in cases)
        told = io.StringIO()
        with contextlib.redirect_stdout(told):
            count.main([folder])
        return told.getvalue()


class Counts(unittest.TestCase):
    def test_calls_and_names_nobody_said(self):
        played = [(at, "speaker/played", "sound", {"start_us": at, "end_us": at + S // 50, "level": 0.5}) for at in range(10 * S, 100 * S, S // 50)]
        name = lambda at, score, hearing: (at, "name/heard", "name", {"score": score, "ago_ms": 0, "hearing": hearing})
        rows = played + [
            (1 * S, "call/verdict", "call", {"line": "l-0", "called": {"open": False}, "at_us": 1 * S}),
            name(21 * S, 0.6, 1), name(21 * S + 1000, 0.95, 1),
            name(60 * S, 0.62, 2), name(70 * S, 0.95, 3), name(80 * S, 0.55, 4),
            (70 * S + 1000, "act/request", "expression", {"id": "called-1", "from": "expression", "cause": "called", "action": {"kind": "light", "what": "warm"}, "at_us": 70 * S + 1000}),
            (79 * S, "hearing/turn", "hear", {"line": "l-9", "state": "speaking", "since_us": 79 * S}),
            (119 * S, "voice/state", "speak", {"state": "resting"}),
        ]
        cases = [{"id": f"c{n}", "said": [{"words": "Hey Lamp, what time is it?", "from": at * 1000, "to": at * 1000 + 1500}]} for n, at in ((1, 20), (2, 40))]
        told = run(rows, cases)
        self.assertIn("calls over its own voice: 2; heard at 0.5: 1, at 0.8: 1, at 0.85: 1, at 0.9: 1", told)
        self.assertIn("call c2", told)
        self.assertIn("names nobody said at 0.5: 3, at 0.8: 1, at 0.85: 1, at 0.9: 1", told)
        self.assertIn("asked for by it: light", told)
        self.assertIn("a line was open", told)
        self.assertRegex(told, r" 1  nothing")
        self.assertNotIn("what time", told)


if __name__ == "__main__":
    unittest.main()
