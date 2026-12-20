#!/usr/bin/env python3
"""Tests for the A/B bench, on a recorded round (fixtures/round): a `pai-bus record-all`
file and the voice's and pai-actions' journal rows, as the lamp gives them.

    python3 -I os/tools/brain-v3-bench/bench-test.py
"""
import base64
import importlib.util
import json
import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
ROUND = os.path.join(HERE, "fixtures", "round")


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


side = load("lamp_side", "lamp_side.py")
bench = load("bench", "bench.py")


def the_round():
    with open(os.path.join(HERE, "lines.json")) as f:
        spec = json.load(f)["lines"]
    with open(os.path.join(ROUND, "played.json")) as f:
        played = json.load(f)
    with open(os.path.join(ROUND, "recording.jsonl")) as rec, open(os.path.join(ROUND, "journal.jsonl")) as jr:
        return side.analyze(rec, jr.read().splitlines(), played, spec)


class RecordedRound(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.out = the_round()
        cls.by = {line["id"]: line for line in cls.out["lines"]}

    def test_a_line_cut_off_by_the_recorder_stopping_is_counted_not_read(self):
        self.assertEqual(self.out["unreadable"], 1)

    def test_the_time_is_played_and_names_the_hour(self):
        r = self.by["time"]
        self.assertEqual((r["request"], r["outcome"], r["turn_end_ms"], r["first_sound_ms"]), (11, "played", 250, 1450))
        self.assertIs(r["said_ok"], True)
        self.assertEqual(r["heard_pct"], 100)

    def test_words_with_no_request_are_taken_in_the_line_window(self):
        # A mind's words reach voice/said without the request: the window before the next line holds them.
        r = self.by["posture"]
        self.assertEqual((r["request"], r["said_n"], r["said_ok"]), (12, 1, True))
        self.assertEqual(r["heard_pct"], 67)  # "folded" was heard as something else
        self.assertEqual(r["first_sound_ms"], 1380)

    def test_the_light_change_is_read_on_light_state(self):
        r = self.by["light"]
        self.assertEqual((r["act"], r["act_done"], r["outcome"]), ("light", True, "played"))
        self.assertIsNone(r["said_ok"])  # nothing expected of its words

    def test_a_held_answer_is_held_and_the_look_is_done(self):
        r = self.by["look"]
        self.assertEqual((r["outcome"], r["first_sound_ms"], r["act_done"]), ("held", None, True))

    def test_a_cut_wrong_answer_is_cut_and_said_wrong(self):
        r = self.by["fact"]
        self.assertEqual((r["outcome"], r["cut_words"], r["said_ok"], r["first_sound_ms"]), ("cut", "3/8", False, 1300))

    def test_the_reminder_is_set_comes_due_and_is_said_once(self):
        r = self.by["reminder"]
        self.assertEqual((r["reminder_set"], r["due"], r["said_after_due"], r["said_once_lines"]), (True, True, 1, 1))
        self.assertIs(r["act_done"], True)

    def test_a_line_nobody_took_is_not_taken(self):
        r = self.by["extra"]
        self.assertEqual((r["outcome"], r["request"], r["first_sound_ms"]), ("not taken", None, None))

    def test_no_words_leave_the_lamp(self):
        text = json.dumps(self.out).lower()
        for said in ("sydney", "standing tall", "o'clock", "time to stretch", "what time is it", "or old", "one minute, then"):
            self.assertNotIn(said, text)

    def test_the_table_sets_a_against_b(self):
        with tempfile.TemporaryDirectory() as d:
            for n, arm in ((1, "A"), (2, "B"), (3, "A")):
                out = dict(self.out, arm=arm, round=n)
                if n == 2:
                    out = {"arm": "B", "round": 2, "void": "the lamp can't hear"}
                with open(os.path.join(d, "r%d-%s.json" % (n, arm)), "w") as f:
                    json.dump(out, f)
            t = bench.table(d)
        self.assertIn("| line | A1 | B1 | A2 |", t)
        self.assertIn("| time | 1.45 s, said ✓ | VOID: the lamp can't hear | 1.45 s, said ✓ |", t)
        self.assertIn("cut 3/8, **said ✗**", t)
        self.assertIn("reminder set, said once", t)
        self.assertIn("| extra | not taken |", t)
        self.assertIn("- **A:** first sound median 1.39 s over 10 answers; said as expected 4 of 6; acts done 6 of 6; not taken 2, held 2, cut 2.", t)


def rec(*msgs):
    lines = [json.dumps({"recording": {"format": 1, "boot": None, "recv_us": 0, "recv_unix_ms": 1000000}})]
    for n, (ms, topic, payload) in enumerate(msgs, 1):
        lines.append(json.dumps({"n": n, "recv_us": (ms - 1000000) * 1000, "header": {"topic": topic},
                                 "payload_b64": base64.b64encode(json.dumps(payload).encode()).decode()}))
    return lines


class BrainV3Acts(unittest.TestCase):
    """B's acts are read from robot/outcome, the contract's topic, with no voice call to show them."""

    def setUp(self):
        with open(os.path.join(HERE, "lines.json")) as f:
            self.spec = json.load(f)["lines"]

    def test_a_look_and_a_reminder_done_by_the_mind_s_asks(self):
        played = [{"id": "look", "start_ms": 1001000, "end_ms": 1002000, "said": "Hey Lamp, look at me."},
                  {"id": "reminder", "start_ms": 1010000, "end_ms": 1012000, "said": "Hey Lamp, remind me in one minute to stretch."}]
        r = rec((1003000, "robot/outcome", {"ask": "d-1-a1", "who": "body", "what": "move.look_at", "outcome": "did"}),
                (1003500, "robot/outcome", {"ask": "d-1-s1", "who": "voice", "what": "say", "outcome": "cut", "by": "pai-voice"}),
                (1013000, "robot/outcome", {"ask": "d-2-a1", "who": "actions", "what": "set_reminder", "outcome": "did"}),
                (1073000, "schedule/due", {"id": 3}),
                (1075000, "voice/said", {"text": "Time to stretch.", "finished": True}))
        out = side.analyze(r, [], played, self.spec)["lines"]
        self.assertEqual((out[0]["act_done"], out[0]["act_by"]), (True, "robot/outcome"))
        self.assertEqual(out[0]["outcomes"], {"body.move.look_at:did": 1, "voice.say:cut": 1})
        self.assertEqual((out[1]["reminder_set"], out[1]["due"], out[1]["said_after_due"]), (True, True, 1))

    def test_a_look_dropped_is_not_done(self):
        played = [{"id": "look", "start_ms": 1001000, "end_ms": 1002000, "said": "Hey Lamp, look at me."}]
        r = rec((1003000, "robot/outcome", {"ask": "d-1-a1", "who": "body", "what": "move.look_at", "outcome": "dropped"}))
        self.assertIs(side.analyze(r, [], played, self.spec)["lines"][0]["act_done"], False)


class Checks(unittest.TestCase):
    def test_the_call_word_replaces_hey_lamp(self):
        self.assertEqual(bench.with_call("Hey Lamp, look at me.", "Hey Nova"), "Hey Nova, look at me.")
        self.assertEqual(bench.with_call("Hey Lamp, look at me.", None), "Hey Lamp, look at me.")

    def test_the_hour_by_digits_by_word_or_the_next_hour(self):
        at = 1797760800000  # 17:00 at +0700
        self.assertTrue(side.names_the_hour("It's 5:00 pm", at, 420))
        self.assertTrue(side.names_the_hour("it is 17:02", at, 420))
        self.assertTrue(side.names_the_hour("ten to five", at - 600000, 420))
        self.assertTrue(side.names_the_hour("Five o'clock", at, 420))
        self.assertFalse(side.names_the_hour("It's 9:15", at, 420))
        self.assertFalse(side.names_the_hour("ten to six", at - 600000, 420))
        self.assertFalse(side.names_the_hour("I can't tell", at, 420))

    def test_heard_share_leaves_the_call_out(self):
        self.assertEqual(side.heard_share("Hey Lamp, look at me.", "look at me"), 100)
        self.assertIsNone(side.heard_share("Hey Lamp", "hey lamp"))

    def test_lamp_side_writes_only_under_its_home(self):
        self.assertFalse(side.under_home("/tmp/x.jsonl"))
        self.assertFalse(side.under_home("/var/lib/pai-bench/../pai-tasks/x"))
        self.assertTrue(side.under_home("/var/lib/pai-bench/20261220/r1-A.jsonl"))

    def test_the_lamps_offset_is_read_as_minutes(self):
        self.assertEqual(bench.tz_minutes("+0700"), 420)
        self.assertEqual(bench.tz_minutes("-0330"), -210)


if __name__ == "__main__":
    unittest.main(verbosity=2)
