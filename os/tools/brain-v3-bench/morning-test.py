#!/usr/bin/env python3
"""Tests for morning.py: each scene's verdict and owner, the post's table, and a whole run against a
stand-in lamp and speaker (no ssh, no sound). Run: python3 -I os/tools/brain-v3-bench/morning-test.py"""
import argparse
import base64
import importlib.util
import json
import os
import tempfile
import types
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, name + ".py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


morning = load("morning")
bench = load("bench")
with open(os.path.join(HERE, "morning.json")) as f:
    DOC = json.load(f)
SC = {sc["id"]: sc for sc in DOC["scenes"]}


def line(**kw):
    r = {"recorded": True, "heard_line": True, "outcome": "played", "said_n": 1, "said_ok": True,
         "act_done": None, "outcomes": {}}
    r.update(kw)
    return r


class Verdicts(unittest.TestCase):
    def v(self, sid, r, mac=None):
        return morning.verdict(DOC, SC[sid], r, mac)

    def test_twelve_scenes_each_with_an_owner(self):
        self.assertEqual(len(DOC["scenes"]), 12)
        self.assertEqual(len(SC), 12)
        for sc in DOC["scenes"]:
            self.assertIn(sc["owner"], DOC["owners"], sc["id"])

    def test_a_question_answered_right_passes(self):
        self.assertEqual(self.v("time", line())["verdict"], "PASS")

    def test_a_question_not_heard_goes_to_hearing(self):
        out = self.v("time", line(heard_line=False, outcome="not taken", said_n=0, said_ok=None))
        self.assertEqual((out["verdict"], out["why"], out["owner"]), ("FAIL", "not heard", DOC["owners"]["hearing"]))

    def test_a_question_heard_and_unanswered_goes_to_the_talker(self):
        out = self.v("fact", line(outcome="no answer", said_n=0, said_ok=None))
        self.assertEqual((out["verdict"], out["owner"]), ("FAIL", DOC["owners"]["talker"]))
        self.assertEqual(self.v("fact", line(said_ok=False))["why"], "the answer misses what was asked")

    def test_an_answer_under_another_request_says_so(self):
        out = self.v("time", line(outcome="played", said_n=0, said_ok=None, said_pieces_n=1, said_other_request_n=1))
        self.assertEqual((out["verdict"], out["why"], out["said_other_request_n"]), ("FAIL", "heard, its answer said under another request id", 1))

    def test_a_line_with_no_name_heard_and_left_passes(self):
        self.assertEqual(self.v("unnamed", line(outcome="not taken", said_n=0, said_ok=None))["verdict"], "PASS")

    def test_a_line_with_no_name_answered_fails(self):
        out = self.v("unnamed", line())
        self.assertEqual((out["verdict"], out["why"]), ("FAIL", "answered a line with no name"))

    def test_a_line_with_no_name_the_mac_heard_answered_fails(self):
        out = self.v("unnamed", line(outcome="not taken", said_n=0), {"spoke": True})
        self.assertEqual(out["why"], "answered a line with no name")

    def test_a_line_with_no_name_not_heard_fails_to_hearing(self):
        out = self.v("unnamed", line(heard_line=False, outcome="not taken", said_n=0))
        self.assertEqual((out["verdict"], out["owner"]), ("FAIL", DOC["owners"]["hearing"]))

    def test_stop_quiet_in_time_passes_and_late_fails(self):
        self.assertEqual(self.v("stop", line(), {"spoke": True, "quiet_ms": 900})["verdict"], "PASS")
        late = self.v("stop", line(), {"spoke": True, "quiet_ms": 4000})
        self.assertEqual((late["verdict"], late["owner"]), ("FAIL", DOC["owners"]["hearing"]))
        self.assertEqual(self.v("stop", line(), {"spoke": True, "quiet_ms": None})["verdict"], "FAIL")

    def test_stop_allows_one_short_line_after(self):
        apart = self.v("stop", line(), {"spoke": True, "quiet_ms": 800, "reply_ms": 1200})
        self.assertEqual((apart["verdict"], apart["reply_ms"]), ("PASS", 1200))
        ran_on = self.v("stop", line(), {"spoke": True, "quiet_ms": 3200, "reply_ms": None})
        self.assertEqual(ran_on["verdict"], "FAIL")
        long_line = self.v("stop", line(), {"spoke": True, "quiet_ms": 800, "reply_ms": 6000})
        self.assertEqual(long_line["verdict"], "FAIL")
        self.assertIn("longer than one short line", long_line["why"])
        too_long = self.v("stop", line(), {"spoke": True, "quiet_ms": 2100, "reply_ms": 800})
        self.assertEqual(too_long["verdict"], "FAIL")

    def test_stop_never_spoken_says_so(self):
        out = self.v("stop", line(said_n=0), {"spoke": False})
        self.assertEqual(out["why"], "never started speaking")

    def test_acts(self):
        self.assertEqual(self.v("look", line(said_n=0, act_done=True))["verdict"], "PASS")
        alone = self.v("look", line(said_n=0, act_done=False, look_no_face=True, called_n=1))
        self.assertEqual((alone["verdict"], alone["why"]), ("PASS", "nobody in view: the call's glance, and look_at_face no_face"))
        still = self.v("look", line(said_n=0, act_done=False, look_no_face=True, called_n=0))
        self.assertEqual((still["verdict"], still["why"]), ("FAIL", "nobody in view, and no call's glance"))
        self.assertEqual(self.v("look", line(said_n=0, act_done=False, called_n=1))["verdict"], "FAIL")
        out = self.v("light", line(act_done=False))
        self.assertEqual((out["verdict"], out["owner"]), ("FAIL", DOC["owners"]["body"]))

    def test_a_reminder_said_once_passes_and_twice_fails(self):
        ok = line(act_done=True, reminder_set=True, due=True, said_after_due=1)
        self.assertEqual(self.v("timer", ok)["verdict"], "PASS")
        twice = dict(ok, said_after_due=2)
        out = self.v("reminder", twice)
        self.assertEqual((out["verdict"], out["why"], out["owner"]), ("FAIL", "came due, said 2 times", DOC["owners"]["skills"]))
        self.assertEqual(self.v("timer", dict(ok, due=False))["why"], "set, never came due")
        self.assertEqual(self.v("timer", dict(ok, reminder_set=False, act_done=False))["why"], "not set")

    def test_rest_passes_with_no_words_and_counts_small_moves(self):
        out = self.v("rest", line(said_n=0, heard_line=False, outcome="not taken", outcomes={"body.move.look_left:did": 1}))
        self.assertEqual((out["verdict"], out["body_acts"]), ("PASS", 1))
        self.assertEqual(self.v("rest", line(said_n=2))["verdict"], "FAIL")

    def test_a_scene_the_recording_missed_is_void(self):
        self.assertEqual(self.v("time", line(recorded=False))["verdict"], "VOID")

    def test_the_answer_time_is_beside(self):
        # The analyzer's first_sound_ms is already from the line's end, never a clock time.
        out = self.v("time", line(first_sound_ms=2_500), {"end_ms": 1_766_000_000_000})
        self.assertEqual(out["first_sound_s"], 2.5)


class Tables(unittest.TestCase):
    def test_the_table_counts_and_names_owners(self):
        res = {"stamp": "s", "lamp": "lamp-x", "arm": "B", "scenes": [
            {"id": "time", "verdict": "PASS", "why": "", "owner": ""},
            {"id": "stop", "verdict": "FAIL", "why": "late", "owner": "Hearing"}]}
        t = morning.table(res)
        self.assertIn("1 of 2 pass", t)
        self.assertIn("| stop | FAIL | late | Hearing |", t)

    def test_a_void_check_says_why(self):
        self.assertIn("void", morning.table({"stamp": "s", "lamp": "x", "void": "muted", "scenes": []}))

    def test_a_silence_gets_its_rest_as_window(self):
        spec = {s["id"]: s for s in morning.the_spec(DOC["scenes"])}
        self.assertEqual(spec["rest"]["expect"]["window_s"], 120)
        self.assertNotIn("window_s", spec["time"]["expect"])


class Clock:
    def __init__(self):
        self.t = 1_000_000.0

    def time(self):
        return self.t

    def sleep(self, s):
        self.t += max(0.0, s)


class FakeLamp:
    """A lamp that answers each line: it speaks a few seconds after each line, then rests."""

    def __init__(self, clock, muted=False):
        self.clock, self.muted, self.speak_until, self.sides = clock, muted, 0.0, []
        self.colour = "orange"
        self.analyzed = None

    def side(self, *args, timeout=300):
        self.sides.append(args[0])
        if args[0] == "can-hear":
            return json.dumps({"muted": self.muted, "permitted": True})
        if args[0] == "state":
            return json.dumps({"arm": "B"})
        if args[0] == "record":
            return "4242"
        if args[0] == "analyze":
            if getattr(self, "analyze_fails", False):
                raise RuntimeError("lamp_side analyze: exit 1")
            spec = json.loads(base64.b64decode(args[2]))
            played = json.loads(base64.b64decode(args[3]))
            self.analyzed = (spec, played)
            return json.dumps({"lines": [line(id=p["id"]) for p in played]})
        return ""

    def sh(self, command, timeout=120, input_text=None):
        if "light/state" in command:
            return 0, json.dumps({"colour": self.colour, "level": 1, "on": True}) + "\n", ""
        return 0, "+0700\n", ""

    def now_ms(self):
        return self.clock.t * 1000, 0.0

    def voice_state(self):
        return "speaking" if self.clock.t < self.speak_until else "resting"


class WholeRun(unittest.TestCase):
    def run_check(self, muted=False, keep=False, analyze_fails=False, colour="orange"):
        clock = Clock()
        lamp = FakeLamp(clock, muted)
        lamp.colour = colour
        lamp.analyze_fails = analyze_fails
        self.last_lamp = lamp
        plays = []

        class FakePlayer:
            def __init__(self, *a):
                pass

            def play(self, text):
                start = clock.t
                plays.append((text, start))
                clock.sleep(2.0)
                lamp.speak_until = clock.t + (8.0 if text.startswith("Hey Lamp, tell me") else 3.0)
                if text == "Stop.":
                    lamp.speak_until = clock.t + 0.5
                return start, clock.t

        def wait_done(lamp_):
            clock.sleep(max(0.0, lamp.speak_until - clock.t) + bench.QUIET_FOR_S)
            return True

        fake = types.SimpleNamespace(Lamp=lambda ssh: lamp, lock_held=lambda a: True, in_nap=lambda: False,
                                     tz_minutes=bench.tz_minutes, with_call=bench.with_call, wait_done=wait_done,
                                     QUIET_FOR_S=bench.QUIET_FOR_S, GAP_S=bench.GAP_S, forget=bench.forget)
        out = tempfile.mkdtemp()
        args = argparse.Namespace(
            lamp="lamp-x", ssh="ssh x", pai_bus="/opt/pai-brain-trial/pai-bus", scenes=os.path.join(HERE, "morning.json"),
            out=out, voice="Karen", rate=150, volume=0.35, call=None, no_lock_check=False, keep=keep)
        with mock.patch.object(morning, "load", lambda name: fake), mock.patch.object(morning, "Player", FakePlayer), \
                mock.patch.object(morning.time, "time", clock.time), mock.patch.object(morning.time, "sleep", clock.sleep), \
                mock.patch("builtins.print"):
            self.assertEqual(morning.cmd_run(args), 0)
        files = os.listdir(out)
        with open(os.path.join(out, files[0])) as f:
            return json.load(f), lamp, plays

    def test_all_twelve_play_and_are_judged(self):
        res, lamp, plays = self.run_check()
        self.assertEqual([v["id"] for v in res["scenes"]], [sc["id"] for sc in DOC["scenes"]])
        self.assertIn("Stop.", [t for t, _ in plays])
        self.assertEqual(lamp.sides[-2:], ["analyze", "forget"])
        spec, played = lamp.analyzed
        self.assertEqual(len(played), 12)

    def test_the_followup_comes_inside_the_window_and_the_unnamed_line_after_it(self):
        res, _, plays = self.run_check()
        self.assertLess(res["mac"]["followup"]["after_answer_s"], morning.FOLLOW_S)
        at = {t: s for t, s in plays}
        self.assertGreaterEqual(at[SC["unnamed"]["say"]] - at[SC["followup"]["say"]], morning.FOLLOW_S)

    def test_stop_is_timed_from_this_mac(self):
        res, _, _ = self.run_check()
        stop = next(v for v in res["scenes"] if v["id"] == "stop")
        self.assertEqual(stop["verdict"], "PASS")
        self.assertLessEqual(stop["quiet_ms"], morning.STOP_QUIET_MS)
        self.assertIsNone(stop["reply_ms"])

    def test_a_muted_lamp_is_void_and_never_recorded(self):
        res, lamp, plays = self.run_check(muted=True)
        self.assertIn("never undone", res["void"])
        self.assertNotIn("record", lamp.sides)
        self.assertEqual(plays, [])

    def test_the_light_is_asked_a_way_it_can_change_and_asked_back_after(self):
        res, _, plays = self.run_check(colour="orange")
        said = [t for t, _ in plays]
        self.assertIn(SC["light"]["say_other"], said)  # orange is the warmest: ask cooler
        self.assertEqual(said[-1], SC["light"]["say"])  # and warmer again at the very end
        self.assertEqual((res["mac"]["light"]["light_from"], res["mac"]["light"]["asked"]), ("orange", "other"))
        self.assertTrue(res["mac"]["light_restored"])
        res, _, plays = self.run_check(colour="white")
        said = [t for t, _ in plays]
        self.assertEqual(said.count(SC["light"]["say"]), 1)
        self.assertEqual(said[-1], SC["light"]["say_other"])

    def test_the_recording_is_forgotten_after_the_check(self):
        _, lamp, _ = self.run_check()
        self.assertEqual(lamp.sides[-1], "forget")
        _, kept, _ = self.run_check(keep=True)
        self.assertNotIn("forget", kept.sides)

    def test_the_recording_is_forgotten_when_the_reading_fails(self):
        with self.assertRaises(RuntimeError):
            self.run_check(analyze_fails=True)
        self.assertEqual(self.last_lamp.sides[-1], "forget")

    def test_nothing_kept_holds_the_lamps_words(self):
        res, _, _ = self.run_check()
        kept = json.dumps(res)
        for word in ("text", "heard_text"):
            self.assertNotIn('"%s"' % word, kept)


if __name__ == "__main__":
    unittest.main(verbosity=1)
