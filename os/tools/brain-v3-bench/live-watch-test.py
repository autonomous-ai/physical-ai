#!/usr/bin/env python3
"""Tests for the live watch (live_watch.py, watch_side.py): the counts, the robotic flags, the post,
and that no free words come out. Run: python3 -I os/tools/brain-v3-bench/live-watch-test.py"""
import argparse
import datetime
import importlib.util
import json
import os
import tempfile
import time
import unittest
import unittest.mock

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, name + ".py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


side = load("watch_side")
watch = load("live_watch")
SECRET = "they said their sister is visiting"


def step(cause="clock", *acts):
    return {"cause": cause, "answers": {"listening": SECRET}, "actions": [dict(a) for a in acts]}


def act(kind, what, answers=None):
    a = {"kind": kind, "what": what}
    if answers:
        a["answers"] = answers
    return a


JOURNAL = [
    "pai-thought: step s1: clock, 0 actions, 1800 ms",
    "pai-thought: step s2: change, 2 actions, 2400 ms",
    "pai-thought: step s3: change, 1 actions, 3100 ms",
    "pai-thought: step s4: refused: an action of a kind not on the list",
    "pai-thought: step s5: failed: the model's answer didn't come",
    "pai-thought: step s6: cut by a new moment",
    "pai-thought: step s7: not published: bus",
]


class Counts(unittest.TestCase):
    def test_a_tap_line_is_header_then_payload(self):
        header, payload = side.split_tap('{"topic":"thought/step","seq":3} {"cause":"clock","actions":[]}')
        self.assertEqual(header["topic"], "thought/step")
        self.assertEqual(payload["cause"], "clock")
        self.assertIsNone(side.split_tap("not json"))

    def test_the_window_in_numbers(self):
        steps = [(0, step("clock")),
                 (10, step("change", act("body", "nod"), act("talk", "greet them", answers="line-1"))),
                 (25, step("change", act("light", "Warm."), act("note", SECRET))),
                 (40, step("clock", act("talk", "mention the rain")))]
        outcomes = [(11, {"who": "body", "outcome": "did"}), (26, {"who": "light", "outcome": "did"}),
                    (27, {"who": "light", "outcome": "refused"})]
        moods = [(0, {"asleep": True}), (30, {"asleep": False}), (60, {"asleep": False}), (90, {"asleep": False})]
        w = side.count(steps, outcomes, moods, JOURNAL, 1800, end=120)
        self.assertEqual(w["steps"], 4)
        self.assertEqual(w["steps_per_min"], {"change": round(2 / 30, 2), "clock": round(2 / 30, 2)})
        self.assertEqual(w["acts_per_hour"], {"body": 2.0, "light": 2.0, "note": 2.0, "talk": 4.0})
        self.assertEqual(w["moves"], {"body:nod": 1, "light:warm": 1})
        self.assertEqual(w["talks_per_hour"], {"answering": 2.0, "own": 2.0})
        self.assertEqual((w["rests"], w["rest_share"]), (1, 0.25))
        self.assertEqual(w["outcomes"], {"body:did": 1, "light:did": 1, "light:refused": 1})
        self.assertEqual(w["asleep_share"], 0.25)  # asleep 0-30 s of 0-120 s
        self.assertEqual(w["step_ms"], {"n": 3, "p50": 2400, "p90": 2400, "max": 3100})
        self.assertEqual((w["refused"], w["failed"], w["cut"], w["not_published"]), (1, 1, 1, 1))

    def test_asleep_is_weighed_by_time_not_messages(self):
        # Said only on change: asleep from 0 to 600 s, then awake to the end at 1800 s.
        self.assertEqual(side.asleep_share([(0, {"asleep": True}), (600, {"asleep": False})], 1800), 0.33)
        # Said every second while awake, once while asleep: still a third asleep.
        many = [(0, {"asleep": True})] + [(t, {"asleep": False}) for t in range(600, 1800)]
        self.assertEqual(side.asleep_share(many, 1800), 0.33)
        self.assertIsNone(side.asleep_share([], 1800))

    def test_no_free_words_come_out(self):
        steps = [(0, step("change", act("note", SECRET), act("talk", SECRET), act("body", SECRET)))]
        w = side.count(steps, [], [], [], 1800)
        text = json.dumps(w) + watch.post(dict(w, start_unix=0), "lamp-x")
        self.assertNotIn("sister", text)
        self.assertEqual(w["moves"], {})

    def test_an_empty_window(self):
        w = side.count([], [], [], [], 1800)
        self.assertEqual((w["steps"], w["rest_share"], w["asleep_share"], w["flags"]), (0, None, None, []))
        text = watch.post(dict(w, start_unix=0), "lamp-x")
        self.assertIn("0 steps", text)
        self.assertIn("median -, 90th -, longest - (0 steps)", text)
        self.assertNotIn("None", text)


class Flags(unittest.TestCase):
    def test_chatter(self):
        steps = [(i * 60, step("clock", act("talk", "a remark"))) for i in range(5)]
        found = side.count(steps, [], [], [], 1800)["flags"]
        self.assertTrue(any(f.startswith("chatter: 10.0 own remarks") for f in found), found)
        self.assertTrue(any(f.startswith("own remarks in two steps in a row: 4") for f in found), found)

    def test_answers_are_not_chatter(self):
        steps = [(i * 60, step("change", act("talk", "answer", answers="line-%d" % i))) for i in range(5)]
        self.assertEqual(side.count(steps, [], [], [], 1800)["flags"], [])
        many = [(i * 45, step("change", act("talk", "answer", answers="line-%d" % i))) for i in range(40)]
        self.assertEqual(side.count(many, [], [], [], 1800)["flags"], [])  # 80 answers an hour: still not chatter

    def test_the_same_act_in_a_row(self):
        steps = [(0, step("change", act("body", "nod"))), (9, step("change", act("body", "nod"))),
                 (21, step("change", act("body", "glance")))]
        found = side.count(steps, [], [], [], 1800)["flags"]
        self.assertIn("the same act in 2 steps in a row: body:nod", found)

    def test_a_stuck_rhythm(self):
        even = [(i * 10.0, step("clock")) for i in range(8)]
        found = side.count(even, [], [], [], 1800)["flags"]
        self.assertTrue(any(f.startswith("a stuck rhythm: clock steps every 10.0 s") for f in found), found)
        alive = [(t, step("clock")) for t in (0, 7, 19, 26, 40, 48, 61, 75)]
        self.assertEqual(side.count(alive, [], [], [], 1800)["flags"], [])


class BodyMoves(unittest.TestCase):
    def test_the_body_moves_are_counted_by_name_with_the_busiest_minute(self):
        outcomes = [(0, {"who": "body", "outcome": "did", "what": "glance"}),
                    (20, {"who": "body", "outcome": "did", "what": "called"}),
                    (50, {"who": "body", "outcome": "did", "what": "glance"}),
                    (55, {"who": "body", "outcome": "dropped", "what": "lean"}),
                    (300, {"who": "body", "outcome": "did", "what": "Some Words here"}),
                    (310, {"who": "voice", "outcome": "did", "what": "glance"})]
        w = side.count([], outcomes, [], [], 1800, end=400)
        self.assertEqual(w["body_moves"], {"glance": 2, "called": 1, "unnamed": 1})
        self.assertEqual(w["body_busiest_minute"], 3)
        text = watch.post(dict(w, start_unix=0), "lamp-x")
        self.assertIn("by name:** glance 2, called 1, unnamed 1. Busiest minute: 3.", text)
        self.assertNotIn("Words", text)


class Follow(unittest.TestCase):
    def test_a_followed_command_is_read_as_it_writes_until_stopped(self):
        lines = []
        proc, reader = side.follow(["sh", "-c", "echo 'pai-thought: step a: clock, 0 actions, 900 ms'; echo two; exec sleep 30"], lines)
        deadline = time.time() + 5
        while len(lines) < 2 and time.time() < deadline:
            time.sleep(0.05)
        proc.terminate()
        proc.wait()
        reader.join(timeout=5)
        self.assertEqual(lines, ["pai-thought: step a: clock, 0 actions, 900 ms", "two"])
        self.assertEqual(side.count([], [], [], lines, 60)["step_ms"]["n"], 1)


class Runs(unittest.TestCase):
    def test_windows_until_the_end_time_each_posted_and_kept(self):
        t = [datetime.datetime(2026, 12, 23, 9, 0).timestamp()]
        calls = []

        def fake_side(ssh, pai_bus, seconds):
            calls.append(seconds)
            start = t[0]
            t[0] += seconds
            return dict(side.count([(0, step("clock"))], [], [], [], seconds), start_unix=start)

        out = tempfile.mkdtemp()
        args = argparse.Namespace(out=out, until="09:30", every=1200, windows=0, ssh="ssh x", pai_bus="pai-bus", lamp="lamp-x")
        orig = watch.until_time
        watch.until_time = lambda hhmm, now=None: datetime.datetime(2026, 12, 23, 9, 30)
        try:
            with unittest.mock.patch("builtins.print"):
                self.assertEqual(watch.cmd_run(args, side_fn=fake_side, clock=lambda: t[0]), 0)
        finally:
            watch.until_time = orig
        self.assertEqual(calls, [1200, 600])
        with open(os.path.join(out, "watch.md")) as f:
            self.assertEqual(f.read().count("**Live watch, lamp-x"), 2)
        self.assertEqual(len([n for n in os.listdir(out) if n.endswith(".json")]), 2)

    def test_a_failed_window_is_said_and_the_watch_goes_on(self):
        t = [0.0]

        def flaky(ssh, pai_bus, seconds):
            t[0] += seconds
            raise RuntimeError("watch_side: exit 1")

        args = argparse.Namespace(out=tempfile.mkdtemp(), until="09:30", every=600, windows=2, ssh="x", pai_bus="p", lamp="l")
        orig = watch.until_time
        watch.until_time = lambda hhmm, now=None: datetime.datetime.fromtimestamp(3600)
        try:
            with unittest.mock.patch("sys.stderr"):
                self.assertEqual(watch.cmd_run(args, side_fn=flaky, clock=lambda: t[0]), 0)
        finally:
            watch.until_time = orig
        self.assertEqual(t[0], 1200)


if __name__ == "__main__":
    unittest.main(verbosity=1)
