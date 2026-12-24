#!/usr/bin/env python3
"""Tests of wake_side.py's counts and wake_day.py's verdict, on made-up journal rows: no lamp, no ssh.

    python3 -I wake-test.py
"""
import contextlib
import datetime
import importlib.util
import io
import json
import base64
import os
import sys
import tempfile
import unittest
import wave
from unittest import mock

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


def counts(rows, played, hours=2):
    return side.count(side.events(side.read_journal(rows)), T0, T0 + hours * H, played)


def read_of(rows, from_ms, read_ms, units_from=None, model="a" * 64):
    """One read as wake_side.py rows prints it."""
    r = side.events([e for e in side.read_journal(rows) if e[0] < read_ms], from_ms)
    r.update({"from_ms": from_ms, "read_ms": read_ms, "units_from_ms": units_from, "model_sha256_now": model})
    return json.loads(json.dumps(r))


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

    def test_rows_are_only_times_scores_and_classes(self):
        rows = [wake(T0 + 1_000, 0.95), near(T0 + 2_000, 0.7), shadow(T0 + 3_000, 1, 0.95, "greeting_lamp"),
                row(T0 + 500, "pai-name.service", "pai-name: heard its name: score=0.990 began_ms_ago=100"),
                row(T0 + 4_000, "pai-voice.service", "pai-voice second: request 1: secret words")]
        r = read_of(rows, T0 + 900, T0 + 5_000)
        self.assertEqual(r["wakes"], [[T0 + 700, 0.95]])  # the row logged before FROM is left out
        self.assertEqual(r["nears"], [[T0 + 1_700, 0.7]])
        self.assertEqual(r["shadows"], [[T0 + 3_000, "bar", 0.95, "greeting_lamp"]])
        self.assertNotIn("secret", json.dumps(r))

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


def live(out, *passes):
    """The live test's saved passes, each a list of (id, start_ms, end_ms)."""
    for n, calls in enumerate(passes, 1):
        with open(os.path.join(out, "live-%d.json" % n), "w") as f:
            json.dump({"played": [{"id": i, "start_ms": a, "end_ms": b} for i, a, b in calls]}, f)


class Judge(unittest.TestCase):
    def test_reads_every_5_minutes_cover_the_hours_and_judge_up_to_the_saved_pass(self):
        m = 60_000
        call = lambda t: ("time", T0 + t * m, T0 + t * m + 2_000)
        rows = [wake(T0 + 10 * m + 1_000, 0.95), wake(T0 + 50 * m + 1_000, 0.93),
                wake(T0 + 70 * m, 0.96), shadow(T0 + 70 * m + 4_000, 3, 0.96, "other")]
        reads = [read_of(rows, T0 + i * 5 * m, T0 + (i + 1) * 5 * m, units_from=T0 - H) for i in range(20)]
        with tempfile.TemporaryDirectory() as out:
            live(out, [call(10), call(30)], [call(50)], [call(90)])
            # The pass with the call at 90 min isn't saved yet: judged to 80 min.
            ws = day.judge(reads, [out], T0, 2 ** 62, T0 + 80 * m)
        self.assertEqual([(w["seen_from_ms"], w["seen_to_ms"]) for w in ws], [(T0, T0 + 80 * m)])
        w = ws[0]
        self.assertEqual((w["played_calls"], w["played_heard"], w["wakes_by"]["false"]), (3, 2, 1))

    def test_a_read_after_the_journal_rotated_leaves_a_gap_not_misses(self):
        m = 60_000
        reads = [read_of([], T0, T0 + 30 * m, units_from=T0 - H),
                 # The next read asks from 30 min, but the units' rows now begin at 70 min.
                 read_of([], T0 + 30 * m, T0 + 100 * m, units_from=T0 + 70 * m)]
        with tempfile.TemporaryDirectory() as out:
            live(out, [("time", T0 + 50 * m, T0 + 50 * m + 2_000)])
            ws = day.judge(reads, [out], T0, 2 ** 62, T0 + 200 * m)
        self.assertEqual([(w["seen_from_ms"], w["seen_to_ms"]) for w in ws],
                         [(T0, T0 + 29 * m), (T0 + 70 * m, T0 + 99 * m)])
        self.assertEqual(sum(w["played_calls"] for w in ws), 0)  # the call at 50 min wasn't seen
        v = day.verdict(day.total(ws))
        self.assertTrue(any("not seen" in x for x in v["warnings"]))

    def test_nothing_is_judged_before_a_pass_is_saved(self):
        reads = [read_of([], T0, T0 + H)]
        self.assertEqual(day.judge(reads, [], T0, 2 ** 62, None), [])

    def test_a_model_change_inside_a_span_is_said(self):
        reads = [read_of([], T0, T0 + H), read_of([], T0 + H, T0 + 2 * H, model="b" * 64)]
        with tempfile.TemporaryDirectory() as out:
            ws = day.judge(reads, [out], T0, 2 ** 62, T0 + 3 * H)
        self.assertTrue(any("more than one model" in x for x in day.verdict(day.total(ws))["warnings"]))


class Void(unittest.TestCase):
    def test_a_voided_pass_s_time_is_left_out(self):
        m = 60_000
        # A pass voided after it played: its call at 30 min was kept nowhere, and woke the lamp.
        rows = [wake(T0 + 30 * m + 1_000, 0.95), shadow(T0 + 30 * m + 4_000, 1, 0.95, "other")]
        reads = [read_of(rows, T0, T0 + 70 * m, units_from=T0 - H)]
        with tempfile.TemporaryDirectory() as out:
            live(out, [("time", T0 + 10 * m, T0 + 10 * m + 2_000)])
            ws = day.judge(reads, [out], T0, 2 ** 62, T0 + 60 * m, voids=[(T0 + 28 * m, T0 + 35 * m)])
        self.assertEqual([(w["seen_from_ms"], w["seen_to_ms"]) for w in ws], [(T0, T0 + 28 * m), (T0 + 35 * m, T0 + 60 * m)])
        v = day.verdict(day.total(ws))
        self.assertEqual((v["hours_seen"], v["false_wakes"], v["calls_played"]), (round(53 / 60, 2), 0, 1))
        self.assertIn("0.1 h of voided live passes were left out", v["warnings"])
        self.assertFalse(any("not seen" in x for x in v["warnings"]))

    def test_void_spans_from_live_tsv_and_the_json_s_time(self):
        with tempfile.TemporaryDirectory() as out:
            start = datetime.datetime(2026, 12, 21, 10, 18, 0)
            with open(os.path.join(out, "live.tsv"), "w") as f:
                f.write("start\tpass\n2026-12-21 10:18:00\t27\tB\tVOID\n2026-12-21 10:38:00\t28\tB\tPASS\n")
            with open(os.path.join(out, "live.tsv"), "a") as f:
                f.write("2026-12-21 10:58:00\t29\tB\tCHECK\n")
            for n, result in ((27, {"void": "the pass failed: RuntimeError: the recorder stopped"}), (28, {"played": []}),
                              (29, {"lines": []})):  # 29: a bench from before #12142, no play times kept
                path = os.path.join(out, "live-%d.json" % n)
                with open(path, "w") as f:
                    json.dump(result, f)
                os.utime(path, (start.timestamp() + 420 + (n - 27) * 1200,) * 2)
            got = day.void_spans([out])
        self.assertEqual(got, [(int(start.timestamp() * 1000), int((start.timestamp() + 420) * 1000)),
                               (int((start.timestamp() + 2400) * 1000), int((start.timestamp() + 420 + 2 * 1200) * 1000))])


ex = load("wake_exclude", "wake_exclude.py")


def line(at_ms, request, called):
    rows = [row(at_ms, "pai-voice.service",
                "pai-voice second: request %d heard 6 words, the last 300 ms after the line ended" % request)]
    if called:
        rows.append(row(at_ms + 800, "pai-voice.service",
                        "pai-voice second: request %d: its answer is played: a detector wake, direct greeting, "
                        "tap or computer turn called the lamp" % request))
    return rows


class Exclude(unittest.TestCase):
    def test_the_stretches_that_may_hold_a_call(self):
        m = 60_000
        rows = ([wake(T0 + 5 * m + 300, 0.95, ago=300), near(T0 + 5 * m + 9_000, 0.6, ago=300)]
                + line(T0 + 20 * m, 7, True) + line(T0 + 25 * m, 8, False))
        reads = [read_of(rows, T0, T0 + 40 * m, units_from=T0 - H)]
        self.assertEqual(reads[0]["lines_called"], [[T0 + 20 * m + 800, 7]])
        with tempfile.TemporaryDirectory() as out:
            live(out, [("time", T0 + 30 * m, T0 + 30 * m + 2_000)])
            merged, counts = ex.stretches(reads, [out], T0, T0 + 60 * m, voids=[])
        self.assertEqual(counts, {"heard": 1, "near": 1, "called": 1, "played": 1, "not_read": 1})
        self.assertEqual([(a - T0, b - T0) for a, b, _ in merged], [
            (5 * m - 10_000, 5 * m + 8_700 + 10_000),         # the wake and the near, merged
            (20 * m - 40_000, 20 * m + 800 + 10_000),         # the called line; the line not called isn't left out
            (30 * m - 10_000, 30 * m + 2_000 + 10_000),       # the played call
            (40 * m, 60 * m)])                                # no read covered it
        s = ex.summary(merged, counts, T0, T0 + 60 * m)
        self.assertEqual((s["stretches"], s["minutes_left_out"]), (4, round((28_700 + 50_800 + 22_000 + 20 * m) / m, 1)))

    def test_near_hearings_padded_less_or_left_in(self):
        rows = [wake(T0 + 60_000, 0.95, ago=0), near(T0 + 120_000, 0.6, ago=0)]
        reads = [read_of(rows, T0, T0 + 600_000, units_from=T0 - H)]
        merged, _ = ex.stretches(reads, [], T0, T0 + 300_000, voids=[], near_pad_s=3)
        self.assertEqual([(a - T0, b - T0) for a, b, _ in merged], [(50_000, 70_000), (117_000, 123_000)])
        merged, counts = ex.stretches(reads, [], T0, T0 + 300_000, voids=[], near_pad_s=None)
        self.assertEqual(([(a - T0, b - T0) for a, b, _ in merged], counts), ([(50_000, 70_000)], {"heard": 1}))

    def test_a_call_pairs_with_its_own_line_after_a_restart(self):
        m = 60_000
        rows = line(T0, 3, False) + line(T0 + 10 * m, 3, True)  # request 3 again, after a restart
        ev = side.events(side.read_journal(rows))
        self.assertEqual(ex.called_lines(ev), [(T0 + 10 * m - 40_000, T0 + 10 * m + 800 + 10_000)])

    def test_the_name_alone_is_a_call(self):
        rows = line(T0, 4, False) + [row(T0 + 500, "pai-voice.service",
                                         "pai-voice second: request 4: only the lamp's name: its answer waits 4700 ms "
                                         "for the line after it (PAI_SECOND_NAME_CARRIES)")]
        ev = side.events(side.read_journal(rows))
        self.assertEqual(ex.called_lines(ev), [(T0 - 40_000, T0 + 500 + 10_000)])

    def test_a_call_found_partway_into_a_line(self):
        rows = [row(T0, "pai-voice.service",
                    "pai-voice: request 9: a call came 6200 ms into the line: said on voice/state (PAI_SIMPLE_CALL, #8875)")]
        rows += line(T0 + 9_000, 9, False)  # its words came back 9 s later
        ev = side.events(side.read_journal(rows))
        self.assertEqual(ev["calls_partway"], [[T0, 9, 6200]])
        self.assertEqual(ex.called_lines(ev), [(T0 - 6_200 - 10_000, T0 + 9_000 + 10_000)])
        # Words that never came back: LINE_BEFORE_S after the call.
        ev = side.events(side.read_journal(rows[:1]))
        self.assertEqual(ex.called_lines(ev), [(T0 - 6_200 - 10_000, T0 + 40_000)])


pos = load("wake_positives", "wake_positives.py")


def speech(at_ms, request, first_ms, dropped=0):
    return row(at_ms, "pai-voice.service",
               "pai-voice: request %d: its line's speech at the confirming moment: spans_ms_before=%d-%d,900-300 "
               "speech_ms=2100 dropped=%d end_sent_early=false at_us=99 (shadow, #9697)"
               % (request, first_ms, first_ms - 800, dropped))


class Positives(unittest.TestCase):
    def test_a_line_s_start_is_kept(self):
        r = read_of([speech(T0 + 10_000, 7, 4_200)], T0, T0 + 60_000)
        self.assertEqual(r["line_starts"], [[T0 + 5_800, 7, 2100, 0]])

    def test_real_calls_by_how_the_name_model_heard_them(self):
        m = 60_000
        rows = []
        # Request 1: began at 1 min, heard at the bar. Request 2: began at 3 min, only near. Request 3: missed.
        for req, began, hearing in ((1, 1 * m, wake(T0 + 1 * m + 900, 0.95, ago=0)),
                                    (2, 3 * m, near(T0 + 3 * m + 1_200, 0.56, ago=0)), (3, 5 * m, None)):
            rows.append(speech(T0 + began + 4_000, req, 4_000))
            rows += line(T0 + began + 6_000, req, True)
            if hearing:
                rows.append(hearing)
        # A hearing 3 s into request 3's line is past the call's first 2.5 s: request 3 is still missed.
        rows.append(wake(T0 + 5 * m + 3_000, 0.97, ago=0))
        # Request 4 was called, but its line's start was never logged; request 5 a call found 1.5 s into its line.
        rows += line(T0 + 7 * m, 4, True)
        rows.append(row(T0 + 9 * m, "pai-voice.service",
                        "pai-voice: request 5: a call came 1500 ms into the line: said on voice/state (PAI_SIMPLE_CALL, #8875)"))
        rows += line(T0 + 9 * m + 2_000, 5, True)  # the same call, listed once
        reads = [read_of(rows, T0, T0 + 10 * m, units_from=T0 - H)]
        with tempfile.TemporaryDirectory() as out:
            found = pos.calls(reads, [out], T0, T0 + 10 * m)
        got = [(c["source"], c["class"], c["start_ms"] and c["start_ms"] - T0, c["score"]) for c in found]
        self.assertEqual(got, [("person", "bar", 1 * m, 0.95), ("person", "near", 3 * m, 0.56), ("person", "missed", 5 * m, None),
                               ("person", "no_start", None, None), ("partway", "missed", 9 * m - 2_500, None)])
        self.assertEqual(pos.counts(found), {"person": {"bar": 1, "near": 1, "missed": 1, "no_start": 1}, "partway": {"missed": 1}})

    def test_a_call_well_into_a_line_is_its_own_hearing_and_restarts_keep_requests_apart(self):
        m = 60_000
        call = "pai-voice: request %d: a call came %d ms into the line: said on voice/state (PAI_SIMPLE_CALL, #8875)"
        # Request 4: the call came 6 s into a line; its hearing at the bar began 5.2 s into it.
        rows = [wake(T0 + 1 * m + 5_200, 0.96, ago=0), row(T0 + 1 * m + 6_000, "pai-voice.service", call % (4, 6_000))]
        rows += line(T0 + 1 * m + 8_000, 4, True)
        # The voice restarts, and a person's later request 4 is a call of its own, at the bar.
        rows += [speech(T0 + 8 * m + 3_000, 4, 3_000), wake(T0 + 8 * m + 600, 0.93, ago=0)] + line(T0 + 8 * m + 5_000, 4, True)
        reads = [read_of(rows, T0, T0 + 10 * m, units_from=T0 - H)]
        with tempfile.TemporaryDirectory() as out:
            found = pos.calls(reads, [out], T0, T0 + 10 * m)
        got = [(c["source"], c["class"], c["start_ms"] - T0, c["score"]) for c in found]
        self.assertEqual(got, [("partway", "bar", 1 * m + 5_200, 0.96), ("person", "bar", 8 * m, 0.93)])
        self.assertEqual(found[0]["line_start_ms"] - T0, 1 * m)

    def test_a_played_call_is_listed_once_and_a_pass_s_calls_are_the_bench_s(self):
        m = 60_000
        rows = [speech(T0 + 1 * m + 4_000, 1, 4_000)] + line(T0 + 1 * m + 6_000, 1, True)
        rows += [speech(T0 + 5 * m + 4_000, 2, 4_000)] + line(T0 + 5 * m + 6_000, 2, True)
        reads = [read_of(rows, T0, T0 + 10 * m, units_from=T0 - H)]
        with tempfile.TemporaryDirectory() as out:
            live(out, [("time", T0 + 1 * m, T0 + 1 * m + 2_000)])
            with mock.patch.object(pos.wake_day, "void_spans", return_value=[(T0 + 4 * m, T0 + 6 * m)]):
                found = pos.calls(reads, [out], T0, T0 + 10 * m)
        self.assertEqual([(c["source"], c["start_ms"] - T0) for c in found], [("played", 1 * m), ("pass", 5 * m)])


class Tally(unittest.TestCase):
    def test_each_run_reads_on_from_the_last_read(self):
        asked = []

        def read(args, from_ms):
            asked.append(from_ms)
            return read_of([], from_ms, from_ms + 5 * 60_000)

        with tempfile.TemporaryDirectory() as out:
            tally = os.path.join(out, "tally.jsonl")
            argv = ["--lamp", "x", "--live", out, "--from", str(T0 // 1000), "--tally", tally, "--json"]
            with contextlib.redirect_stdout(io.StringIO()):
                for _ in range(3):
                    self.assertEqual(day.main(argv, read=read, saved=lambda f: T0 + H), 0)
                self.assertEqual(day.main(argv + ["--no-read"], read=read, saved=lambda f: T0 + H), 0)
            self.assertEqual(asked, [T0, T0 + 5 * 60_000, T0 + 10 * 60_000])
            self.assertEqual(len(day.read_tally(tally)), 3)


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


win = load("wake_windows", "wake_windows.py")


def block(at_ms, seq, samples, rate=16_000):
    """One `pai-bus record` row of mic2/audio: its header's time, and a payload of a JSON head and samples."""
    head = json.dumps({"sample_rate": rate, "channels": 1, "sample_format": "S16LE", "sequence": seq}).encode()
    payload = head + b"\n" + b"".join(int(v).to_bytes(2, "little", signed=True) for v in samples)
    return json.dumps({"header": {"at_unix_ms": at_ms}, "payload_b64": base64.b64encode(payload).decode()})


class Windows(unittest.TestCase):
    def test_a_recording_s_blocks_are_cut_at_their_own_times_and_a_gap_is_silence(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "mic2_audio.jsonl")
            with open(path, "w") as f:
                # 10 ms blocks (160 samples) stamped at their end: 1000-1010 ms of 1s, 1010-1020 of 2s,
                # 1020-1030 lost, 1030-1040 of 3s; a header line and a block at 8 kHz are skipped.
                f.write(json.dumps({"topic": "mic2/audio"}) + "\n")
                for at, seq, v in ((T0 + 1010, 1, 1), (T0 + 1020, 2, 2), (T0 + 1040, 4, 3)):
                    f.write(block(at, seq, [v] * 160) + "\n")
                f.write(block(T0 + 1050, 5, [9] * 80, rate=8_000) + "\n")
            found = win.blocks(path)
        self.assertEqual([seq for _, seq, _ in found], [1, 2, 4])
        data, lost = win.cut(found, T0 + 1005, T0 + 1035)
        values = [int.from_bytes(data[i:i + 2], "little", signed=True) for i in range(0, len(data), 2)]
        self.assertEqual(len(values), 480)
        self.assertEqual((values[0], values[79], values[80], values[239], values[240], values[399], values[400]),
                         (1, 1, 2, 2, 0, 0, 3))
        self.assertEqual(lost, 10)
        # Two overlapping segments hold the same blocks: each is placed once, and lost time isn't counted short.
        twice = win.merged(found, found[1:])
        self.assertEqual([seq for _, seq, _ in twice], [1, 2, 4])
        self.assertEqual(win.cut(twice, T0 + 1005, T0 + 1035)[1], 10)
        self.assertEqual(win.cut(found + found, T0 + 1005, T0 + 1035)[1], 10)

    def test_each_hearing_s_window_is_labelled_by_the_voice_s_line(self):
        s = 1000
        rows = [wake(T0 + 10 * s, 0.95, ago=0), near(T0 + 11 * s, 0.6, ago=0),       # one window, two hearings
                near(T0 + 60 * s, 0.55, ago=0), wake(T0 + 120 * s, 0.93, ago=0), near(T0 + 200 * s, 0.7, ago=0),
                near(T0 + 400 * s, 0.8, ago=0)]                                      # outside the span asked for
        rows += line(T0 + 14 * s, 7, True)                                           # the first: let out as a call
        rows.append(row(T0 + 64 * s, "pai-voice.service",
                        'pai-voice second: request 8: its answer is held back: not "Hey Lamp", and no conversation '
                        'going on (PAI_SIMPLE_CALL)'))                               # the second: not called
        rows.append(row(T0 + 126 * s, "pai-voice.service",
                        "pai-voice: request 9: a call came 4000 ms into the line: said on voice/state (PAI_SIMPLE_CALL, #8875)"))
        rows += line(T0 + 230 * s, 10, True)                                         # 30 s after: too late for 200 s
        rows.append(near(T0 + 250 * s, 0.52, ago=0))
        rows.append(row(T0 + 252 * s, "pai-voice.service",
                        "pai-voice second: request 11: its answer is held back: no words heard in it (PAI_SIMPLE_CALL)"))
        parsed = side.read_journal(rows)
        ev = win.not_called(parsed, side.events(parsed))
        got = win.windows(ev, T0, T0 + 300 * s)
        self.assertEqual([(w["began_ms"] - T0, w["label"], w["request"], w["hearings"]) for w in got],
                         [(10 * s, "called", 7, ["heard:0.950", "near:0.600"]), (60 * s, "not_called", 8, ["near:0.550"]),
                          (120 * s, "called", 9, ["heard:0.930"]), (200 * s, "no_line", None, ["near:0.700"]),
                          (250 * s, "no_words", 11, ["near:0.520"])])
        self.assertEqual((got[0]["start_ms"] - T0, got[0]["end_ms"] - T0), (8_500, 14_000))

    def test_take_writes_each_window_and_its_row_and_no_words(self):
        s = 1000
        rows = [wake(T0 + 2 * s, 0.97, ago=0)] + line(T0 + 5 * s, 3, True)
        found = [(T0 + k * 10.0, k, (100).to_bytes(2, "little", signed=True) * 160) for k in range(1, 801)]
        with tempfile.TemporaryDirectory() as d:
            got = win.take(d, rows, found, T0, T0 + 6 * s)
            with wave.open(os.path.join(d, got[0][-1])) as f:
                frames = (f.getnframes(), f.getframerate(), f.getnchannels())
        self.assertEqual(got, [[str(T0 + 500), str(T0 + 5_000), "called", str(T0 + 2_000), "heard", "0.970", "3",
                                "heard:0.970", "0", "w-%d.wav" % (T0 + 2_000)]])
        self.assertEqual(frames, (72_000, 16_000, 1))
        self.assertEqual(len(got[0]), len(win.HEAD))


FAKE_BUS = """#!/usr/bin/env python3
import os, sys, time
d = sys.argv[2]
os.makedirs(d, exist_ok=True)
open(os.path.join(d, "mic2_audio.jsonl"), "w").close()
time.sleep(float(sys.argv[sys.argv.index("--seconds") + 1]))
"""


class WindowsRun(unittest.TestCase):
    """main() with a stand-in pai-bus that records nothing and a journal with nothing in it."""

    def run_main(self, out, take=None, hours_s=2.5):
        self.procs = procs = []
        real_popen = win.subprocess.Popen

        def popen(*a, **k):
            procs.append(real_popen(*a, **k))
            return procs[-1]
        bus = os.path.join(os.path.dirname(out), "bus")
        with open(bus, "w") as f:
            f.write(FAKE_BUS)
        os.chmod(bus, 0o755)
        saved = (win.LINE_AFTER_S, win.JOURNAL_LAG_S, win.OVERLAP_S)
        win.LINE_AFTER_S, win.JOURNAL_LAG_S, win.OVERLAP_S = 0.1, 0.1, 1
        try:
            with mock.patch.object(win.subprocess, "Popen", popen), mock.patch.object(win, "journal", lambda a, b: []), \
                    mock.patch.object(win, "take", take or (lambda *a: [])):
                win.main(["--out", out, "--hours", str(hours_s / 3600), "--segment-s", "1", "--pai-bus", bus])
        finally:
            win.LINE_AFTER_S, win.JOURNAL_LAG_S, win.OVERLAP_S = saved
            self.stopped = all(p.poll() is not None for p in procs)
            for p in procs:
                if p.poll() is None:
                    p.kill()
                    p.wait()
        return procs

    def test_a_stop_part_way_stops_the_recorders_and_leaves_no_sound_behind(self):
        with tempfile.TemporaryDirectory() as d:
            out = os.path.join(d, "out")

            def fail(*a):
                raise RuntimeError("an unreadable row")
            with self.assertRaises(RuntimeError):
                self.run_main(out, take=fail)
            self.assertTrue(self.procs and self.stopped)  # every recorder it started had ended when main returned
            self.assertFalse(os.path.exists(os.path.join(out, ".segments")))

    def test_a_run_s_files_are_its_own_and_a_leftover_is_removed(self):
        with tempfile.TemporaryDirectory() as d:
            out = os.path.join(d, "out")
            os.makedirs(os.path.join(out, ".segments", "s000003"))
            self.run_main(out)
            self.assertTrue(self.procs and self.stopped)
            self.assertEqual(sorted(os.listdir(out)), ["starts.tsv", "windows.tsv"])  # no sound came: no part
            self.assertEqual(os.stat(out).st_mode & 0o777, 0o700)
            for f in ("starts.tsv", "windows.tsv"):
                self.assertEqual(os.stat(os.path.join(out, f)).st_mode & 0o777, 0o600)
            os.chmod(out, 0o770)
            with self.assertRaises(SystemExit):
                win.main(["--out", out, "--hours", "0"])

    def test_a_low_disk_ends_the_run_early_and_cleanly(self):
        with tempfile.TemporaryDirectory() as d:
            out = os.path.join(d, "out")
            low = mock.Mock(return_value=mock.Mock(free=10 << 20))
            with mock.patch.object(win.shutil, "disk_usage", low), \
                    contextlib.redirect_stderr(io.StringIO()) as said:
                self.run_main(out, hours_s=6.5)
            self.assertTrue(self.procs and self.stopped)
            # 6.5 s of 1 s segments is 7; the first cut, once two have ended, stops the rest.
            self.assertLessEqual(len(self.procs), 4)
            self.assertIn("10 MB free, under 2048", said.getvalue())
            self.assertEqual(sorted(os.listdir(out)), ["starts.tsv", "windows.tsv"])

    def test_a_window_already_there_is_kept_and_not_listed_twice(self):
        s = 1000
        rows = [wake(T0 + 2 * s, 0.97, ago=0)]
        found = [(T0 + k * 10.0, k, b"\x00\x00" * 160) for k in range(1, 801)]
        with tempfile.TemporaryDirectory() as d:
            self.assertEqual(len(win.take(d, rows, found, T0, T0 + 6 * s)), 1)
            self.assertEqual(os.stat(os.path.join(d, "w-%d.wav" % (T0 + 2 * s))).st_mode & 0o777, 0o600)
            self.assertEqual(win.take(d, rows, found, T0, T0 + 6 * s), [])


class Parts(unittest.TestCase):
    """The room's sound kept whole, for the wake gate's office hours (the PM's 09:06 on #12238)."""

    def test_spans_become_unbroken_parts_listed_as_the_gate_reads_them(self):
        def span(a_s, b_s, value=7):  # 10 ms blocks stamped at their end, from a_s to b_s seconds after T0
            return [(T0 + k * 10.0, k, value.to_bytes(2, "little", signed=True) * 160)
                    for k in range(int(a_s * 100) + 1, int(b_s * 100) + 1)]
        with tempfile.TemporaryDirectory() as d:
            parts = win.Parts(d, 0, part_s=2)
            # Spans of 1 s: two make a part. Then the recording breaks from 3 s to 4 s, and the last span
            # asked for runs past the sound there is.
            for a, b, found in ((0, 1, span(0, 1)), (1, 2, span(0.5, 2)), (2, 3, span(1.5, 3)),
                                (4, 5, span(4, 5)), (5, 7, span(5, 6))):
                self.assertTrue(parts.add(found, T0 + a * 1000, T0 + b * 1000))
            parts.close()
            with open(os.path.join(d, "starts.tsv")) as f:
                listed = [line.split("\t") for line in f.read().splitlines()]
            self.assertEqual(listed[0][0], "# file")
            self.assertEqual([r[:3] for r in listed[1:]],
                             [["part-%d.wav" % T0, str(T0), str(T0 + 2000)],
                              ["part-%d.wav" % (T0 + 2000), str(T0 + 2000), str(T0 + 3000)],
                              ["part-%d.wav" % (T0 + 4000), str(T0 + 4000), str(T0 + 6000)]])
            self.assertEqual({r[3] for r in listed[1:]}, {"0"})
            for name, seconds in (("part-%d.wav" % T0, 2), ("part-%d.wav" % (T0 + 4000), 2)):
                with wave.open(os.path.join(d, name)) as f:
                    self.assertEqual((f.getnframes(), f.getframerate()), (seconds * 16_000, 16_000))
                self.assertEqual(os.stat(os.path.join(d, name)).st_mode & 0o777, 0o600)
            # The gate reads them as office sound: the first and last frame of each part.
            self.assertEqual(gate.office_spans(d)["part-%d.wav" % (T0 + 4000)], (T0 + 4000, T0 + 6000))

    def test_no_part_is_begun_on_a_low_disk(self):
        with tempfile.TemporaryDirectory() as d, contextlib.redirect_stderr(io.StringIO()):
            parts = win.Parts(d, 1 << 60)
            self.assertFalse(parts.add([(T0 + 10.0, 1, b"\x00\x00" * 160)], T0, T0 + 10))
            parts.close()
            self.assertEqual(os.listdir(d), ["starts.tsv"])


inputs = load("wake_inputs", "wake_inputs.py")
WHEAD = "start_ms\tend_ms\tlabel\tbegan_ms\tkind\tscore\trequest\thearings\tlost_ms\tfile\n"


def windows_tsv(*rows):
    """windows.tsv as wake_windows.py writes it: (began_ms, label, kind, request)."""
    return WHEAD + "".join("%d\t%d\t%s\t%d\t%s\t0.700\t%s\tx\t0\tw-%d.wav\n" % (b - 1500, b + 3000, label, b, kind,
                                                                                    "" if req is None else req, b)
                           for b, label, kind, req in rows)


def live_out(out, passes):
    """The live test's live.tsv and live-N.json: (n, start, [request, ...], [(played start, end), ...] or None)."""
    with open(os.path.join(out, "live.tsv"), "w") as f:
        f.write("start\tpass\tarm\n")
        for n, start, requests, played in passes:
            f.write("%s\t%d\tB\n" % (datetime.datetime.fromtimestamp(start / 1000).strftime("%Y-%m-%d %H:%M:%S"), n))
            d = {"lines": [{"id": "l%d" % r, "request": r} for r in requests]}
            if played is not None:
                d["played"] = [{"id": "x", "start_ms": a, "end_ms": z} for a, z in played]
            with open(os.path.join(out, "live-%d.json" % n), "w") as j:
                json.dump(d, j)


class Inputs(unittest.TestCase):
    def test_bench_calls_are_told_apart_by_request_and_people_s_sorted_by_the_voice(self):
        m = 60_000
        with tempfile.TemporaryDirectory() as out:
            # Pass 1 at 0 min with lines 10, 12 and 15, no play times; pass 2 at 40 min with play times.
            live_out(out, [(1, T0, [10, 12, 15], None), (2, T0 + 40 * m, [3, 4], [(T0 + 41 * m, T0 + 41 * m + 2_000)])])
            live = inputs.passes([out])
        rows = [(T0 + 1 * m, "not_called", "near", 10),       # a bench line the voice didn't call: still a positive
                (T0 + 2 * m, "called", "heard", 11),          # between the pass's own lines: unsure
                (T0 + 3 * m, "no_line", "near", None),        # no line, in a pass with no play times: unsure
                (T0 + 20 * m, "called", "heard", 12),         # request 12 again after a restart, past the pass: a person
                (T0 + 25 * m, "not_called", "near", 30),      # a person's miss, then their second try 20 s later
                (T0 + 25 * m + 20_000, "called", "heard", 31),
                (T0 + 30 * m, "no_words", "near", 40),        # the room
                (T0 + 41 * m + 500, "not_called", "near", 7),  # within a played line: the bench's, by its time
                (T0 + 45 * m, "no_line", "near", None)]       # in a timed pass, outside its plays: a person's
        got = inputs.sort(inputs.read_windows(windows_tsv(*rows)), live)
        self.assertEqual([(w["source"], w["list"]) for w in got],
                         [("bench", "positives"), ("in_pass", "unsure"), ("in_pass", "unsure"), ("person", "positives"),
                          ("person", "unsure"), ("person", "positives"), ("person", "negatives"), ("bench", "positives"),
                          ("person", "negatives")])
        c = inputs.counts(got)
        self.assertEqual((c["windows"], c["lists"], c["positives_only_near_the_bar"]),
                         (9, {"positives": 4, "negatives": 2, "unsure": 3}, 2))

    def test_the_lists_are_written_only_to_a_private_folder_and_a_dry_run_writes_nothing(self):
        with tempfile.TemporaryDirectory() as d:
            src, live, dest = (os.path.join(d, x) for x in ("src", "live", "dest"))
            os.mkdir(src)
            os.mkdir(live)
            with open(os.path.join(src, "windows.tsv"), "w") as f:
                f.write(windows_tsv((T0, "called", "heard", 5), (T0 + 60_000, "no_line", "near", None)))
            for b in (T0, T0 + 60_000):
                open(os.path.join(src, "w-%d.wav" % b), "wb").close()
            open(os.path.join(src, "notes.txt"), "w").close()
            with contextlib.redirect_stdout(io.StringIO()) as printed:
                inputs.main(["--windows", src, "--live", live, "--dry-run"])
            self.assertFalse(os.path.exists(dest))
            self.assertEqual(json.loads(printed.getvalue())["lists"], {"positives": 1, "negatives": 1, "unsure": 0})
            with contextlib.redirect_stdout(io.StringIO()):
                inputs.main(["--windows", src, "--live", live, "--dest", dest])
            self.assertEqual(sorted(os.listdir(dest)), sorted(["negatives.tsv", "positives.tsv", "unsure.tsv", "windows.tsv",
                                                               "w-%d.wav" % T0, "w-%d.wav" % (T0 + 60_000)]))
            self.assertEqual(os.stat(dest).st_mode & 0o777, 0o700)
            self.assertTrue(all(os.stat(os.path.join(dest, f)).st_mode & 0o777 == 0o600 for f in os.listdir(dest)))
            with open(os.path.join(dest, "positives.tsv")) as f:
                self.assertEqual(f.read().splitlines()[1].split("\t")[:6],
                                 ["w-%d.wav" % T0, str(T0), "heard", "0.700", "called", "person"])
            os.chmod(dest, 0o770)
            with self.assertRaises(SystemExit):
                inputs.main(["--windows", src, "--live", live, "--dest", dest])

    def test_a_copy_from_the_lamp_is_streamed_and_its_folder_quoted(self):
        # A stand-in ssh that runs the command here, and a sudo that drops -n: the folder has a space in its name.
        with tempfile.TemporaryDirectory() as d:
            remote, dest, live, bin_ = (os.path.join(d, x) for x in ("pai wake", "dest", "live", "bin"))
            for x in (remote, live, bin_):
                os.mkdir(x)
            with open(os.path.join(remote, "windows.tsv"), "w") as f:
                f.write(windows_tsv((T0, "called", "heard", 5)))
            with open(os.path.join(remote, "w-%d.wav" % T0), "wb") as f:
                f.write(b"RIFF")
            open(os.path.join(remote, "segment.jsonl"), "w").close()
            # The room's sound kept whole comes over with the windows, for the gate's office hours.
            with open(os.path.join(remote, "part-%d.wav" % T0), "wb") as f:
                f.write(b"PART")
            with open(os.path.join(remote, "starts.tsv"), "w") as f:
                f.write("# file\tfirst_ms\tlast_ms\tlost_ms\npart-%d.wav\t%d\t%d\t0\n" % (T0, T0, T0 + 1_200_000))
            for name, body in (("ssh", '#!/bin/sh\nPATH="%s:$PATH" exec sh -c "$1"\n' % bin_),
                               ("sudo", '#!/bin/sh\n[ "$1" = -n ] && shift\nexec "$@"\n')):
                with open(os.path.join(bin_, name), "w") as f:
                    f.write(body)
                os.chmod(os.path.join(bin_, name), 0o755)
            ssh = os.path.join(bin_, "ssh")
            with contextlib.redirect_stdout(io.StringIO()) as printed:
                inputs.main(["--lamp-ssh", ssh, "--remote-dir", remote, "--live", live, "--dry-run"])
            self.assertEqual(json.loads(printed.getvalue())["lists"]["positives"], 1)
            with contextlib.redirect_stdout(io.StringIO()):
                inputs.main(["--lamp-ssh", ssh, "--remote-dir", remote, "--live", live, "--dest", dest])
            self.assertEqual(sorted(os.listdir(dest)), sorted(["negatives.tsv", "positives.tsv", "unsure.tsv", "windows.tsv",
                                                               "w-%d.wav" % T0, "part-%d.wav" % T0, "starts.tsv"]))
            with open(os.path.join(dest, "w-%d.wav" % T0), "rb") as f:
                self.assertEqual(f.read(), b"RIFF")
            self.assertEqual(gate.office_spans(dest), {"part-%d.wav" % T0: (T0, T0 + 1_200_000)})
            with self.assertRaises(SystemExit):
                inputs.main(["--lamp-ssh", ssh, "--remote-dir", os.path.join(d, "missing"), "--live", live, "--dest", dest])

    def test_a_tar_is_read_from_a_pipe(self):
        import tarfile
        buf = io.BytesIO()
        with tarfile.open(fileobj=buf, mode="w") as tar:
            info = tarfile.TarInfo("w-1.wav")
            info.size = 3
            tar.addfile(info, io.BytesIO(b"abc"))

        class Pipe(io.RawIOBase):  # reads only, no seeking, as a process's stdout
            def __init__(self, data):
                self.data = io.BytesIO(data)

            def readable(self):
                return True

            def readinto(self, b):
                chunk = self.data.read(len(b))
                b[:len(chunk)] = chunk
                return len(chunk)
        with tempfile.TemporaryDirectory() as d:
            inputs.unpack(Pipe(buf.getvalue()), d)
            with open(os.path.join(d, "w-1.wav"), "rb") as f:
                self.assertEqual(f.read(), b"abc")

    def test_a_tar_from_the_lamp_gives_only_the_window_files(self):
        import tarfile
        buf = io.BytesIO()
        with tarfile.open(fileobj=buf, mode="w") as tar:
            for name, data in (("windows.tsv", b"x"), ("w-1.wav", b"y"), ("../w-2.wav", b"z"), ("other.txt", b"q"),
                               ("sub/w-3.wav", b"r"), ("part-5.wav", b"p"), ("starts.tsv", b"s"), ("../part-6.wav", b"t")):
                info = tarfile.TarInfo(name)
                info.size = len(data)
                tar.addfile(info, io.BytesIO(data))
            link = tarfile.TarInfo("w-4.wav")
            link.type, link.linkname = tarfile.SYMTYPE, "/etc/passwd"
            tar.addfile(link)
        with tempfile.TemporaryDirectory() as d:
            inputs.unpack(buf.getvalue(), d)
            self.assertEqual(sorted(os.listdir(d)), ["part-5.wav", "starts.tsv", "w-1.wav", "windows.tsv"])


gate = load("wake_gate", "wake_gate.py")
STAND_IN_PAI_NAME = """#!/bin/sh
# pai-name check MODELS --name-model MODEL --step-ms N FILE...: says what FILE.MODEL.said holds.
shift 2
while [ $# -gt 0 ]; do
  case $1 in
    --name-model) m=$(basename "$2" .onnx); shift 2;;
    --step-ms) shift 2;;
    *) [ -f "$1.$m.said" ] && while IFS= read -r l; do printf '%s\\t%s\\n' "$1" "$l"; done < "$1.$m.said"; shift;;
  esac
done
"""


class Gate(unittest.TestCase):
    def make(self, d, heldout, people, office_hours, office_said, excluded=()):
        """Three sets in d; heldout, people: {file: {model: said}}; office: one file of office_hours."""
        def said(path, by_model):
            for m, lines in by_model.items():
                with open("%s.%s.said" % (path, m), "w") as f:
                    f.write("".join("\t".join(map(str, l)) + "\n" for l in lines))
        h, p, o = (os.path.join(d, x) for x in ("heldout", "people", "office"))
        for x in (h, p, o):
            os.mkdir(x)
        for f, by in heldout.items():
            open(os.path.join(h, f), "wb").close()
            said(os.path.join(h, f), by)
        rows = {"positives.tsv": [], "negatives.tsv": []}
        for f, (lst, source, by) in people.items():
            rows[lst].append("%s\t0\theard\t0.95\tcalled\t%s\tx\n" % (f, source))
            said(os.path.join(p, f), by)
        for lst, rs in rows.items():
            with open(os.path.join(p, lst), "w") as f:
                f.write("file\tbegan_ms\tkind\tscore\tlabel\tsource\twhy\n" + "".join(rs))
        with open(os.path.join(o, "starts.tsv"), "w") as f:
            f.write("room.wav\t%d\t%d\n" % (T0, T0 + office_hours * 3_600_000))
        said(os.path.join(o, "room.wav"), office_said)
        with open(os.path.join(d, "ex.json"), "w") as f:
            json.dump({"left_out": [[a, b, {}] for a, b in excluded]}, f)
        pai = os.path.join(d, "pai-name")
        with open(pai, "w") as f:
            f.write(STAND_IN_PAI_NAME)
        os.chmod(pai, 0o755)
        return ["--pai-name", pai, "--models", d, "--heldout", h, "--people", p, "--office", o,
                "--exclusions", os.path.join(d, "ex.json"), "--busy", "room.wav", "--json"]

    def run_gate(self, argv):
        with contextlib.redirect_stdout(io.StringIO()) as out:
            gate.main(argv)
        return json.loads(out.getvalue())

    def test_one_run_scores_each_model_on_the_three_sets(self):
        yes, no = [("heard", 1.2, 0.97)], [("highest", 1.0, 0.41)]
        with tempfile.TemporaryDirectory() as d:
            heldout = {"c%02d.wav" % i: {"good": yes, "bad": yes if i < 18 else no} for i in range(20)}
            heldout["w-1.wav"] = {"good": [("highest", 2.0, 0.93)], "bad": no}  # at the bar with no hearing: heard
            people = {"w-%d.wav" % i: ("positives.tsv", "person", {"good": yes, "bad": yes}) for i in range(1, 21)}
            people["w-1.wav"] = ("positives.tsv", "person", {"good": yes, "bad": yes})  # the held-out's name too
            people["w-50.wav"] = ("positives.tsv", "bench", {"good": no, "bad": yes})
            people["w-60.wav"] = ("negatives.tsv", "person", {"good": no, "bad": yes})
            wakes = [("heard", 600.0, 0.95), ("heard", 7200.0, 0.99), ("heard", 9000.0, 0.92)]
            argv = self.make(d, heldout, people, 80, {"good": [], "bad": wakes}, excluded=[(T0 + 7_000_000, T0 + 7_300_000)])
            got = self.run_gate(argv + ["--candidate", "good=/m/good.onnx", "--candidate", "bad=/m/bad.onnx"])
        good, bad = got["good"], got["bad"]
        self.assertEqual((good["heldout"]["heard"], good["heldout"]["of"]), (21, 21))
        self.assertEqual((bad["heldout"]["heard"], bad["heldout"]["of"]), (18, 21))
        self.assertEqual((good["people"]["heard"], good["people"]["of"]), (20, 20))
        self.assertEqual((good["bench"]["heard"], bad["bench"]["heard"], bad["near"]["heard"]), (0, 1, 1))
        self.assertEqual(bad["office"]["busy"]["false_wakes"], 2)  # the one at 7200 s was left out
        self.assertEqual(good["office"]["busy"]["kept_hours"], round(80 - 300 / 3600, 2))
        self.assertEqual(good["verdict"], "go")
        self.assertEqual(bad["verdict"], "no-go: held-out voices heard 18 of 21, under 95%")

    def test_a_go_needs_people_s_calls_and_enough_office_time(self):
        yes = [("heard", 1.2, 0.97)]
        with tempfile.TemporaryDirectory() as d:
            argv = self.make(d, {"c.wav": {"m": yes}}, {}, 24, {"m": []})
            got = self.run_gate(argv + ["--candidate", "m=/x/m.onnx"])["m"]
        self.assertEqual(got["verdict"], "not shown: no people's calls; "
                                         "24.0 h of office time kept can't show 1 a day (95% high 3.0 a day)")

    def test_a_bar_not_measured_is_not_met(self):
        # People's calls and enough office time, but no held-out voices: not a go (Reviewer 1 on #12255).
        yes = [("heard", 1.2, 0.97)]
        with tempfile.TemporaryDirectory() as d:
            people = {"w-%d.wav" % i: ("positives.tsv", "person", {"m": yes}) for i in range(20)}
            argv = self.make(d, {}, people, 80, {"m": []})
            got = self.run_gate(argv + ["--candidate", "m=/x/m.onnx"])["m"]
        self.assertEqual(got["verdict"], "not shown: no held-out voices")
        self.assertEqual(round(gate.wilson_low(19, 20), 2), 0.80)  # one-sided, as the Poisson bounds

    def test_a_scored_model_reproduces_a_posted_table(self):
        # Candidate 2's way (#11876 c7905422140): its office output and its held-out calls given as numbers.
        with tempfile.TemporaryDirectory() as d:
            o = os.path.join(d, "office")
            os.mkdir(o)
            with open(os.path.join(o, "starts.tsv"), "w") as f:
                f.write("p3.wav\t%d\t%d\n" % (T0, T0 + 1_200_000))
            with open(os.path.join(d, "c.txt"), "w") as f:
                f.write("".join("p3.wav\theard\t%d.00\t0.95\n" % s for s in range(10, 610, 10)))
            got = self.run_gate(["--office", o, "--scored", "c2:office=" + os.path.join(d, "c.txt"),
                                 "--given", "c2:heldout=67/99", "--json"])["c2"]
        self.assertEqual(got["office"]["quiet"]["false_wakes"], 60)
        self.assertEqual(got["office"]["a_day"], 4320.0)
        self.assertTrue(got["verdict"].startswith("no-go: held-out voices heard 67 of 99, under 95%; 60 false wakes"))

    def test_poisson_bounds(self):
        self.assertAlmostEqual(gate.poisson_high(0), 2.996, places=2)
        self.assertAlmostEqual(gate.poisson_low(1), 0.0513, places=3)
        self.assertEqual(gate.poisson_low(0), 0.0)


if __name__ == "__main__":
    result = unittest.main(exit=False, verbosity=1).result
    sys.exit(0 if result.wasSuccessful() else 1)
