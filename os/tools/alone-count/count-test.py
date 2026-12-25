#!/usr/bin/env python3
"""count.py on recordings made here."""
import base64
import contextlib
import importlib.util
import io
import json
import math
import pathlib
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("count", HERE / "count.py")
count = importlib.util.module_from_spec(spec)
spec.loader.exec_module(count)
START = 1_798_203_600    # 20:00 at UTC+7


def row(topic, at, payload):
    # Its writer's own clock is no use here: every program has one of its own.
    return json.dumps({"header": {"topic": topic, "at_us": 7, "at_unix_ms": int((START + at) * 1000)},
                       "payload_b64": base64.b64encode(json.dumps(payload).encode()).decode()})


def ask(at, ident, who, kind, what, **more):
    return row("act/request", at, {"id": ident, "from": who, "action": {"kind": kind, "what": what, "args": {"why": "SECRET WORDS"}}, **more})


def end(at, ident, outcome, why=None):
    return row("robot/outcome", at, {"ask": ident, "what": "x", "outcome": outcome, "why": why})


def pose(at, pitch, arm=0):
    return row("body/joint_states", at, {"position": [0, math.radians(arm), math.radians(-arm), 0, math.radians(pitch)]})


def felt(at, since):
    return row("expression/state", at, {"mood": {"felt": {"kind": "curious", "since_us": since}}})


class Count(unittest.TestCase):
    def hour(self, *rows):
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "a.jsonl").write_text("\n".join((json.dumps({"recording": {}}), *rows)), encoding="utf-8")
            return count.hour(count.read([folder]), (3.0, 9.0))

    def test_what_it_asked_by_itself_and_how_each_went(self):
        one = self.hour(
            ask(1, "a", "thought", "act", "peek"), end(3, "a", "did"),
            ask(4, "b", "thought", "act", "lean"), row("act/turns", 4, {"id": "b", "turn": "passed", "why": "busy"}),
            ask(5, "c", "expression", "act", "sad"), end(6, "c", "cut", "replaced"),
            ask(7, "d", "mind", "act", "nod", asked_by="line-1"), end(8, "d", "did"),
            ask(9, "e", "computer", "body", "look"), ask(10, "f", "thought", "feel", "calm"),
            ask(11, "g", "expression", "light", "warm"), ask(12, "g", "expression", "light", "warm"))
        self.assertEqual({who: dict(went) for who, went in one["acts"].items()},
                         {"thought": {"did": 1, "dropped": 1}, "expression": {"cut": 1, "no end seen": 1}})
        self.assertEqual((dict(one["done"]), one["people"]), ({"peek": 1}, 2))
        self.assertEqual(set(one["whys"]), {("lean", "dropped", "busy"), ("sad", "cut", "replaced")})

    def test_its_breath_is_nothing_to_see_and_a_move_a_light_or_a_hole_ends_the_stretch(self):
        breath = [pose(t, t % 2, 7 * (t % 2)) for t in range(0, 101)]
        self.assertEqual(self.hour(*breath)["still"], (100.0, START))
        self.assertEqual(self.hour(*breath, pose(40.5, 9))["still"][0], 59.0)
        self.assertEqual(self.hour(*breath, pose(40.5, 0, 12))["still"][0], 59.0)
        self.assertAlmostEqual(self.hour(*breath)["breath"], 7.0)
        light = [row("light/drawn", 0, {"on": False}), row("light/drawn", 70, {"on": True})]
        self.assertEqual(self.hour(*breath, *light)["still"][0], 69.0)
        breathing = [row("light/show", t, {"request": {"pattern": {"kind": "breathe"}}}) for t in range(0, 91)]
        self.assertEqual(self.hour(*breath, *breathing)["still"][0], 10.0)
        self.assertEqual(self.hour(*breath[:31], *breath[60:])["still"][0], 40.0)

    def test_a_feeling_is_seen_by_its_whole_move_or_its_light(self):
        lit = {"request": {"claim": {"source": "expression-feeling"}}}
        one = self.hour(*[felt(t, 1) for t in range(0, 5)], *[felt(t, 2) for t in range(10, 15)], *[felt(t, 3) for t in range(20, 25)],
                        end(4, "feeling-1", "did"), end(14, "feeling-2", "dropped", "busy"),
                        *[row("light/show", t, lit if 21 <= t < 24 else {}) for t in range(0, 26)])
        self.assertEqual((one["felt"], one["moved"], one["lit"], one["seen"]), (3, 1, 1, 2))

    def test_the_time_it_slept_is_told_apart_from_the_time_it_thought(self):
        said = [row("mind/state", t, {"thinking": True} if t < 60 else {"thinking": False, "why": "asleep"}) for t in range(0, 181)]
        self.assertEqual(dict(self.hour(*said)["thinking"]), {"thinking": 60.0, "asleep": 120.0})

    def test_the_hours_are_apart_by_the_rooms_clock_and_no_word_is_printed(self):
        with tempfile.TemporaryDirectory() as folder:
            path = pathlib.Path(folder, "a.jsonl")
            path.write_text("\n".join((ask(1, "a", "thought", "act", "peek"), ask(2, "t", "mind", "talk", "SECRET WORDS"), pose(3, 0), pose(3700, 0))), encoding="utf-8")
            said = io.StringIO()
            with contextlib.redirect_stdout(said):
                count.main([str(path)])
        self.assertIn("| 20:00 |", said.getvalue())
        self.assertIn("| 21:00 |", said.getvalue())
        self.assertIn("mind: no end seen 1", said.getvalue())
        self.assertNotIn("SECRET", said.getvalue())


if __name__ == "__main__":
    unittest.main()
