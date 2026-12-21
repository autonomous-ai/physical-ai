#!/usr/bin/env python3
"""Tests of wake_side.py's counts and wake_day.py's verdict, on made-up journal rows: no lamp, no ssh.

    python3 -I wake-test.py
"""
import importlib.util
import json
import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


side = load("wake_side", "wake_side.py")
day = load("wake_day", "wake_day.py")
T0 = 1_766_300_000_000  # a Unix ms on the lamp's clock
H = 3_600_000


def row(at_ms, unit, msg):
    return json.dumps({"__REALTIME_TIMESTAMP": str(int(at_ms * 1000)), "_SYSTEMD_UNIT": unit, "MESSAGE": msg})


def wake(at_ms, score, ago=300):
    return row(at_ms, "pai-name.service", "pai-name: heard its name: score=%.3f began_ms_ago=%d" % (score, ago))


def near(at_ms, score, ago=300):
    return row(at_ms, "pai-name.service", "pai-name: near its name: score=%.3f began_ms_ago=%d" % (score, ago))


def shadow(at_ms, request, score, began, band="bar"):
    return row(at_ms, "pai-voice.service",
               "pai-voice second: request %d: name words shadow: band=%s score=%.3f began=%s answered=yes "
               "(PAI_NAME_WORDS_SHADOW)" % (request, band, score, began))


def counts(rows, played, hours=2):
    return side.count(side.read_journal(rows), T0, T0 + hours * H, played)


class Counts(unittest.TestCase):
    def test_played_calls_heard_and_missed(self):
        played = [{"id": "time", "start_ms": T0 + 60_000, "end_ms": T0 + 62_000},
                  {"id": "look", "start_ms": T0 + 120_000, "end_ms": T0 + 121_500},
                  {"id": "fact", "start_ms": T0 + 180_000, "end_ms": T0 + 182_000}]
        rows = [wake(T0 + 61_000, 0.93),          # began 60.7 s: the time call's
                near(T0 + 121_000, 0.82),         # the look call: near only, 0.82
                shadow(T0 + 66_000, 1, 0.930, "greeting_lamp")]
        c = counts(rows, played)
        self.assertEqual((c["played_calls"], c["played_heard"]), (3, 1))
        self.assertEqual(c["played_missed_near"], {"0.8-0.9": 1, "0.65-0.8": 0, "0.5-0.65": 0, "none": 1})
        self.assertEqual(c["wakes_by"], {"played": 1, "person": 0, "false": 0})

    def test_a_wake_outside_the_played_calls_is_a_person_or_false_by_its_shadow(self):
        rows = [wake(T0 + 600_000, 0.951), shadow(T0 + 604_000, 7, 0.951, "greeting_lamp"),
                wake(T0 + 900_000, 0.912), shadow(T0 + 903_000, 9, 0.912, "greeting_lam_or_lamb"),
                wake(T0 + 1_200_000, 0.904), shadow(T0 + 1_202_000, 11, 0.904, "other"),
                wake(T0 + 1_500_000, 0.921), shadow(T0 + 1_501_000, 12, 0.921, "ok_lamp"),
                wake(T0 + 1_800_000, 0.977)]  # no line was judged with it
        c = counts(rows, [])
        self.assertEqual(c["wakes_by"], {"played": 0, "person": 2, "false": 3})
        self.assertEqual(c["false_by_began"], {"other": 1, "ok_lamp": 1, "no_line": 1})
        self.assertEqual(c["false_scores"], [0.904, 0.921, 0.977])
        self.assertEqual(c["shadow_lines"], 4)

    def test_a_shadow_is_matched_by_its_score_and_used_once(self):
        # Two wakes 20 s apart; the only shadow line carries the second's score.
        rows = [wake(T0 + 100_000, 0.931), wake(T0 + 120_000, 0.962),
                shadow(T0 + 125_000, 3, 0.962, "greeting_lamp"),
                shadow(T0 + 126_000, 4, 0.931, "other", band="near")]  # a near band is no wake's
        c = counts(rows, [])
        self.assertEqual(c["wakes_by"], {"played": 0, "person": 1, "false": 1})
        self.assertEqual(c["false_by_began"], {"no_line": 1})

    def test_only_the_window(self):
        rows = [wake(T0 - 5_000, 0.95), wake(T0 + 2 * H + 1_000, 0.95), wake(T0 + 10_000, 0.95),
                row(T0 + 30_000, "pai-name.service", "Started pai-name.service - the lamp's name.")]
        c = counts(rows, [{"id": "x", "start_ms": T0 - 3_000, "end_ms": T0 - 1_000}])
        self.assertEqual((c["wakes"], c["played_calls"], c["pai_name_starts"]), (1, 0, 1))

    def test_words_never_come_back(self):
        rows = [wake(T0 + 1_000, 0.95), row(T0 + 2_000, "pai-voice.service", "pai-voice second: request 1: secret words")]
        self.assertNotIn("secret", json.dumps(counts(rows, [])))


class Verdict(unittest.TestCase):
    def c(self, hours, played, heard, false, person=0, shadow=1):
        return {"from_ms": T0, "to_ms": T0 + int(hours * H), "played_calls": played, "played_heard": heard,
                "wakes": heard + false + person, "wakes_by": {"played": heard, "person": person, "false": false},
                "shadow_lines": shadow, "pai_name_starts": 0, "false_by_began": {}, "played_missed_near": {}}

    def test_go_after_a_day(self):
        v = day.verdict(self.c(25, 400, 390, 1))
        self.assertEqual(v["verdict"], "go")
        self.assertEqual((v["heard_share"], v["false_a_day"]), (0.975, 0.96))

    def test_not_yet_inside_a_day(self):
        self.assertTrue(day.verdict(self.c(5, 90, 88, 1))["verdict"].startswith("not yet: 5.0 h of 24"))

    def test_no_go_on_misses_or_a_second_false_wake_inside_the_day(self):
        self.assertIn("heard 80 of 90, under 95%", day.verdict(self.c(5, 90, 80, 0))["verdict"])
        self.assertIn("2 false wakes in 5.0 h", day.verdict(self.c(5, 90, 88, 2))["verdict"])
        self.assertIn("a day", day.verdict(self.c(48, 700, 690, 3))["verdict"])  # 1.5 a day over two days
        self.assertEqual(day.verdict(self.c(48, 700, 690, 2))["verdict"], "go")

    def test_bounds(self):
        v = day.verdict(self.c(24, 100, 100, 0))
        self.assertEqual(v["heard_share_95_low"], 0.963)
        self.assertEqual(v["false_a_day_95_high"], 3.0)  # 0 seen in a day: up to 3.0 a day at 95%

    def test_warns_without_the_shadow(self):
        self.assertIn("PAI_NAME_WORDS_SHADOW=on", day.verdict(self.c(5, 90, 88, 1, shadow=0))["warning"])


class Played(unittest.TestCase):
    def test_from_the_live_passes(self):
        with tempfile.TemporaryDirectory() as out:
            with open(os.path.join(out, "live-1.json"), "w") as f:
                json.dump({"played": [{"id": "time", "start_ms": T0 + 1_000, "end_ms": T0 + 3_000, "said": "x"},
                                      {"id": "carry-due", "kind": "due", "start_ms": T0 + 5_000, "end_ms": T0 + 9_000},
                                      {"id": "late", "start_ms": T0 + 3 * H, "end_ms": T0 + 3 * H + 1}]}, f)
            with open(os.path.join(out, "live-2.json"), "w") as f:
                json.dump({"void": "the lamp's lock is held"}, f)
            got = day.played_calls([out], T0, T0 + 2 * H)
        self.assertEqual(got, [{"id": "time", "start_ms": T0 + 1_000, "end_ms": T0 + 3_000}])

    def test_when(self):
        self.assertEqual(day.when("2026-12-21T15:00+07:00"), 1797840000000)
        self.assertEqual(day.when("1797840000"), 1797840000000)
        with self.assertRaises(ValueError):
            day.when("2026-12-21T15:00")


if __name__ == "__main__":
    result = unittest.main(exit=False, verbosity=1).result
    sys.exit(0 if result.wasSuccessful() else 1)
