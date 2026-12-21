#!/usr/bin/env python3
"""Tests of wake_side.py's counts and wake_day.py's verdict, on made-up journal rows: no lamp, no ssh.

    python3 -I wake-test.py
"""
import contextlib
import importlib.util
import io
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


def window(from_ms, hours, played, heard, false, person=0, shadow=1):
    """One window as wake_side.count returns it."""
    return {"seen_from_ms": from_ms, "seen_to_ms": from_ms + int(hours * H), "played_calls": played,
            "played_heard": heard, "wakes": heard + false + person,
            "wakes_by": {"played": heard, "person": person, "refused": 0, "false": false},
            "shadow_lines": shadow, "pai_name_starts": 0, "false_by_began": {}, "played_missed_near": {},
            "model_sha256_now": "a" * 64}


def counts(rows, played, hours=2, oldest=None, now=None):
    return side.count(side.read_journal(rows), T0, T0 + hours * H, played, oldest, now)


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
        self.assertEqual(c["wakes_by"], {"played": 1, "person": 0, "refused": 0, "false": 0})

    def test_a_wake_outside_the_played_calls_is_a_person_or_false_by_its_shadow(self):
        rows = [wake(T0 + 600_000, 0.951), shadow(T0 + 604_000, 7, 0.951, "greeting_lamp"),
                wake(T0 + 900_000, 0.912), shadow(T0 + 903_000, 9, 0.912, "greeting_lam_or_lamb"),
                wake(T0 + 1_200_000, 0.904), shadow(T0 + 1_202_000, 11, 0.904, "other"),
                wake(T0 + 1_500_000, 0.921), shadow(T0 + 1_501_000, 12, 0.921, "ok_lamp"),
                wake(T0 + 1_800_000, 0.977)]  # no line was judged with it
        c = counts(rows, [])
        # "OK Lamp" holds the name, refused by the rule: counted apart, no false wake of the model.
        self.assertEqual(c["wakes_by"], {"played": 0, "person": 2, "refused": 1, "false": 2})
        self.assertEqual(c["false_by_began"], {"other": 1, "no_line": 1})
        self.assertEqual(c["false_scores"], [0.904, 0.977])
        self.assertEqual(c["shadow_lines"], 4)

    def test_a_shadow_is_matched_by_its_score_and_used_once(self):
        # Two wakes 20 s apart; the only shadow line carries the second's score.
        rows = [wake(T0 + 100_000, 0.931), wake(T0 + 120_000, 0.962),
                shadow(T0 + 125_000, 3, 0.962, "greeting_lamp"),
                shadow(T0 + 126_000, 4, 0.931, "other", band="near")]  # a near band is no wake's
        c = counts(rows, [])
        self.assertEqual(c["wakes_by"], {"played": 0, "person": 1, "refused": 0, "false": 1})
        self.assertEqual(c["false_by_began"], {"no_line": 1})

    def test_only_the_window(self):
        rows = [wake(T0 - 5_000, 0.95), wake(T0 + 2 * H + 1_000, 0.95), wake(T0 + 10_000, 0.95),
                row(T0 + 30_000, "pai-name.service", "Started pai-name.service - the lamp's name.")]
        c = counts(rows, [{"id": "x", "start_ms": T0 - 3_000, "end_ms": T0 - 1_000}])
        self.assertEqual((c["wakes"], c["played_calls"], c["pai_name_starts"]), (1, 0, 1))

    def test_only_what_the_journal_holds(self):
        # The journal begins 90 min into a 2 h window: the calls before it were not seen, not missed.
        played = [{"id": "early", "start_ms": T0 + 10 * 60_000, "end_ms": T0 + 10 * 60_000 + 2_000},
                  {"id": "seen", "start_ms": T0 + 100 * 60_000, "end_ms": T0 + 100 * 60_000 + 2_000}]
        rows = [wake(T0 + 100 * 60_000 + 1_000, 0.95)]
        c = counts(rows, played, oldest=T0 + 90 * 60_000)
        self.assertEqual((c["seen_from_ms"], c["played_calls"], c["played_heard"]), (T0 + 90 * 60_000, 1, 1))
        self.assertEqual(c["played_missed_near"]["none"], 0)

    def test_the_window_ends_before_a_shadow_could_be_missing(self):
        rows = [wake(T0 + 30 * 60_000, 0.95)]  # 30 s before now: its line may not be judged yet
        c = counts(rows, [], now=T0 + 30 * 60_000 + 30_000)
        self.assertEqual((c["seen_to_ms"], c["wakes"]), (T0 + 30 * 60_000 + 30_000 - side.SHADOW_WITHIN_MS, 0))

    def test_a_window_the_journal_does_not_reach(self):
        c = counts([], [], oldest=T0 + 3 * H)
        self.assertEqual(c["seen_from_ms"], c["seen_to_ms"])

    def test_words_never_come_back(self):
        rows = [wake(T0 + 1_000, 0.95), row(T0 + 2_000, "pai-voice.service", "pai-voice second: request 1: secret words")]
        self.assertNotIn("secret", json.dumps(counts(rows, [])))


class Verdict(unittest.TestCase):
    def c(self, hours, played, heard, false, person=0, shadow=1):
        return day.total([window(T0, hours, played, heard, false, person, shadow)])

    def test_go_after_a_day(self):
        v = day.verdict(self.c(25, 400, 390, 1))
        self.assertEqual(v["verdict"], "go")
        self.assertEqual((v["heard_share"], v["false_a_day"]), (0.975, 0.96))

    def test_not_yet_inside_a_day(self):
        self.assertTrue(day.verdict(self.c(5, 90, 88, 1))["verdict"].startswith("not yet: 5.0 h seen of 24"))

    def test_no_go_on_misses_or_a_second_false_wake_inside_the_day(self):
        self.assertIn("heard 80 of 90, under 95%", day.verdict(self.c(5, 90, 80, 0))["verdict"])
        self.assertIn("2 false wakes in 5.0 h seen", day.verdict(self.c(5, 90, 88, 2))["verdict"])
        self.assertIn("a day", day.verdict(self.c(48, 700, 690, 3))["verdict"])  # 1.5 a day over two days
        self.assertEqual(day.verdict(self.c(48, 700, 690, 2))["verdict"], "go")

    def test_bounds(self):
        v = day.verdict(self.c(24, 100, 100, 0))
        self.assertEqual(v["heard_share_95_low"], 0.963)
        self.assertEqual(v["false_a_day_95_high"], 3.0)  # 0 seen in a day: up to 3.0 a day at 95%

    def test_warns_without_the_shadow(self):
        self.assertIn("PAI_NAME_WORDS_SHADOW=on", day.verdict(self.c(5, 90, 88, 1, shadow=0))["warnings"][0])

    def test_windows_sum_and_gaps_are_said(self):
        t = day.total([window(T0, 10, 150, 147, 0), window(T0 + 12 * H, 13, 200, 196, 1)])
        v = day.verdict(t)
        self.assertEqual((v["hours_seen"], v["calls_played"], v["calls_heard"], v["false_wakes"]), (23.0, 350, 343, 1))
        self.assertTrue(v["verdict"].startswith("not yet: 23.0 h seen"))
        self.assertTrue(any("2.0 h between" in w for w in v["warnings"]))

    def test_two_models_in_one_tally_are_said(self):
        t = day.total([window(T0, 1, 3, 3, 0), dict(window(T0 + H, 1, 3, 3, 0), model_sha256_now="b" * 64)])
        self.assertTrue(any("more than one model" in w for w in day.verdict(t)["warnings"]))


class Tally(unittest.TestCase):
    def test_each_run_reads_on_from_the_last_window(self):
        asked = []

        def read(args, from_ms, to_ms):
            asked.append((from_ms, to_ms))
            return window(from_ms, (to_ms - from_ms) / H, 3, 3, 0)

        with tempfile.TemporaryDirectory() as out:
            tally = os.path.join(out, "tally.jsonl")
            argv = ["--lamp", "x", "--live", out, "--from", str(T0 // 1000), "--tally", tally, "--json"]
            now = T0 + H + day.LAG_MS
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(day.main(argv, now_ms=now, read=read), 0)
                self.assertEqual(day.main(argv, now_ms=now + H, read=read), 0)
                self.assertEqual(day.main(argv, now_ms=now + H, read=read), 0)  # nothing new: no read
            self.assertEqual(asked, [(T0, T0 + H), (T0 + H, T0 + 2 * H)])
            self.assertEqual(len(day.read_tally(tally)), 2)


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
