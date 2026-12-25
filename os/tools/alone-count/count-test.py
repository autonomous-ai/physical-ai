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

    def test_the_minutes_it_was_talked_to_are_apart(self):
        voice = [row("voice/state", at, {"state": "speaking" if 130 <= at < 150 else "resting"}) for at in range(0, 300)]
        rows = [pose(at, 0) for at in range(0, 300)] + voice + [
            ask(119, "a", "thought", "act", "peek"), end(121, "a", "did"),      # asked in peace, its end told in the talk's minute
            ask(140, "b", "thought", "act", "nod"), end(141, "b", "did"), ask(200, "c", "thought", "act", "lean")]
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "a.jsonl").write_text("\n".join(rows), encoding="utf-8")
            rested, talked = count.parts(count.read([folder]), (3.0, 9.0))
        self.assertEqual((rested[0], talked[0]), (4, 1))
        self.assertEqual({who: dict(went) for who, went in rested[1]["acts"].items()}, {"thought": {"did": 1, "no end seen": 1}})
        self.assertEqual({who: dict(went) for who, went in talked[1]["acts"].items()}, {"thought": {"did": 1}})
        # Two minutes before the talk and two after are no stretch of four.
        self.assertEqual((round(rested[1]["still"][0]), round(talked[1]["still"][0])), (119, 59))

    def test_thirty_steps_in_peace_are_one_test_of_the_row(self):
        def steps(acts, start=0, thought=str, went="did"):
            rows = []
            for n in range(30):
                at, does = start + 3 * n, acts.get(n, ())
                rows.append(row("thought/step", at, {"id": f"s{at}", "answers": {"thought": thought(n)},
                                                     "actions": [{"kind": k, "what": w} for k, w in does] + [{"kind": "note", "what": "x"}]}))
                for k, w in does:
                    rows += [ask(at, f"s{at}-{w}", "thought", k, w, cause=f"s{at}"), end(at + 1, f"s{at}-{w}", went)]
            return rows

        def told(rows, someone=False):
            with tempfile.TemporaryDirectory() as folder:
                pathlib.Path(folder, "a.jsonl").write_text("\n".join([row("room/presence", -1, {"someone_now": someone}), *rows]), encoding="utf-8")
                return [(which, wrong) for which, _, wrong in count.trials(count.read([folder]))]
        two = {4: [("act", "peek")], 15: [("body", "look")]}
        self.assertEqual(told(steps(two)), [("alone", [])])
        self.assertEqual(told(steps(two), True), [("beside somebody", [])])
        self.assertEqual(told(steps({}), True), [("beside somebody", [])])
        self.assertEqual(told(steps({})), [("alone", ["fewer than two different acts done"])])
        self.assertEqual(told(steps(two, went="failed")), [("alone", ["fewer than two different acts done"])])
        self.assertEqual(told(steps(two | {20: [("talk", "hello")]})), [("alone", ["it speaks"])])
        self.assertEqual(told(steps(two | {n: [("act", "peek")] for n in (4, 5, 6)})), [("alone", ["one act three times in a row"])])
        self.assertEqual(told(steps(two | {1: [("act", "a")], 9: [("act", "b")]}), True), [("beside somebody", ["too many acts"])])
        self.assertEqual(told(steps(two, thought=lambda n: "same" if n < 16 else str(n))), [("alone", ["one thought for more than half the time"])])
        # A word said in the middle, or a night's sleep, ends the stretch: no test of it is left.
        self.assertEqual(told([*steps(two), row("voice/state", 40, {"state": "listening"})]), [])
        self.assertEqual([len(told([*steps(two), *steps(two, start)])) for start in (90, 500)], [2, 2])

    def test_an_hour_all_in_peace_has_one_row(self):
        said = io.StringIO()
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(said):
            pathlib.Path(folder, "a.jsonl").write_text("\n".join([pose(0, 0), pose(1, 0), row("voice/state", 1, {"state": "resting"})]), encoding="utf-8")
            count.main([folder])
        self.assertIn("20:00, with its voice at rest | 1 |", said.getvalue())
        self.assertNotIn("20:00, with talk", said.getvalue())

    def test_the_hours_are_apart_by_the_rooms_clock_and_no_word_is_printed(self):
        words = "SECRET WORDS"
        kinds = ("talk", "task", "note", "timer", "look_up", "find", "act", "body", "light", "skill", words)
        # Each done, so that its `what` would come out in "Done", and each dropped, so that it would in "Not done"; one word in small
        # letters, which looks like a name, under the kinds that write words.
        secret = [line for n, kind in enumerate(kinds) for line in (
            ask(2, f"d{n}", "mind", kind, words), end(3, f"d{n}", "did"), ask(2, f"n{n}", "mind", kind, words), end(3, f"n{n}", "dropped", words))]
        secret += [line for n, kind in enumerate(kinds[:6]) for line in (ask(2, f"w{n}", "thought", kind, "secret"), end(3, f"w{n}", "did"))]
        secret += [ask(2, "f", words, "act", "nod"), row("act/turns", 2, {"id": "f", "turn": "passed", "why": words}),
                   row("mind/state", 2, {"thinking": False, "why": words}), row("mind/state", 3, {"thinking": True}),
                   row("body/posture", 2, {"stand": words}), row("body/posture", 3, {"stand": words}),
                   row("expression/state", 2, {"mood": {"felt": {"kind": words, "since_us": 5}}}), end(3, "x", words)]
        with tempfile.TemporaryDirectory() as folder:
            path = pathlib.Path(folder, "a.jsonl")
            path.write_text("\n".join((ask(1, "a", "thought", "act", "peek"), *secret, pose(3, 0), pose(3700, 0))), encoding="utf-8")
            said = io.StringIO()
            with contextlib.redirect_stdout(said):
                count.main([str(path)])
        self.assertIn("| 20:00 |", said.getvalue())
        self.assertIn("| 21:00 |", said.getvalue())
        self.assertIn("task 2", said.getvalue())
        self.assertNotIn("secret", said.getvalue().lower())


if __name__ == "__main__":
    unittest.main()
