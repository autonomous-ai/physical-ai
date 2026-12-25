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
import types
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
ROUND = os.path.join(HERE, "fixtures", "round")


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


side = load("lamp_side", "lamp_side.py")
bench = load("bench", "bench.py")
WHY = bench.LIVE_HEAD.index("why")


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

    def test_an_answer_said_in_pieces_is_judged_whole(self):
        # The voice publishes each piece with only its own words, the last one finished (bus_out.rs `said`): the hour
        # in an early piece was missed when only the finished piece was read (time said wrong 3 of 3 on B build 8).
        at = 1_797_819_300_000  # 09:15 on 21 Dec 2026 at +07
        pieces = [(1, " It's a quarter past nine", False), (2, " in the morning,", False), (3, " Monday.", True)]
        msgs = [(ms, "voice/said", {"text": text, "finished": done, "request": 7}) for ms, text, done in pieces]
        msgs += [(4, "voice/said", {"text": "Later words.", "finished": True, "request": 8})]
        said = side.answers(msgs, lambda ms, pl: pl.get("request") == 7)
        self.assertEqual(said, [" It's a quarter past nine in the morning, Monday."])
        self.assertIs(side.said_matches({"said_time": True}, said, at, 420), True)
        self.assertIs(side.said_matches({"said_time": True}, [pieces[-1][1]], at, 420), False)
        # an answer whose finished piece never came isn't counted, and a mind's words (no request) join as one
        self.assertEqual(side.answers(msgs[:2], lambda ms, pl: True), [])
        mind = [(1, "voice/said", {"text": "Ten", "finished": False}), (2, "voice/said", {"text": " to ten.", "finished": True})]
        self.assertEqual(side.answers(mind, lambda ms, pl: True), ["Ten to ten."])

    def test_words_with_no_request_are_taken_in_the_line_window(self):
        # A mind's words reach voice/said without the request: the window before the next line holds them.
        r = self.by["posture"]
        self.assertEqual((r["request"], r["said_n"], r["said_ok"]), (12, 1, True))
        self.assertEqual(r["heard_pct"], 67)  # "folded" was heard as something else
        self.assertEqual(r["first_sound_ms"], 1380)

    def test_the_pieces_said_and_answers_of_another_request_are_counted_beside(self):
        # Counts only, beside said_n: every voice/said piece in the window, and the finished answers
        # whose request isn't the turn's (the morning check's "time": a reply said under another id).
        r = self.by["posture"]
        self.assertGreaterEqual(r["said_pieces_n"], r["said_n"])
        self.assertEqual(r["said_other_request_n"], 0)
        played = [{"id": "time", "start_ms": 1000, "end_ms": 2000, "said": "x", "tz_min": 0}]
        spec = [{"id": "time", "expect": {"said_time": True}}]
        rec = [json.dumps({"recording": {"recv_us": 0, "recv_unix_ms": 0}}),
               json.dumps({"header": {"topic": "voice/said", "source": "pai-voice"}, "recv_us": 2_500_000,
                           "payload_b64": base64.b64encode(json.dumps({"text": "Half past four.", "request": 99, "finished": True}).encode()).decode()})]
        jr = [json.dumps({"__REALTIME_TIMESTAMP": "2100000", "_SYSTEMD_UNIT": side.VOICE, "_PID": "7",
                          "MESSAGE": "pai-voice second: request 12 heard 4 words, the last 100 ms after the line ended"})]
        out = side.analyze(rec, jr, played, spec)["lines"][0]
        # With nothing under the turn's own request, the answer under the other is the line's, and says so.
        self.assertEqual((out["request"], out["said_n"], out["said_pieces_n"], out["said_other_request_n"]), (12, 1, 1, 1))
        self.assertIs(out["said_under_other_request"], True)
        self.assertNotIn("said_under_other_request", r)  # the fixture's answers are under the turn's own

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

    def test_what_an_answer_named_is_beside_its_verdict_as_numbers(self):
        # The check or the lamp (PM's 09:56 on #11876): the hour named against the lamp's, no words.
        r = self.by["time"]
        self.assertEqual((r["lamp_hour"], r["tz_min"], r["hours_named"], r["said_from"]), (17, 420, [[5]], ["fixture"]))
        self.assertEqual(self.by["fact"]["named_expected"], 0)
        self.assertEqual(self.by["posture"]["stands_named"], [["standing"]])
        self.assertEqual((side.hours_named("it's 9:41"), side.hours_named("ten to ten"), side.hours_named("02:41")),
                         ([9], [10], [2]))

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
        self.assertIn("- **A:** first sound median 1.39 s over 10 answers; said as expected 4 of 6; acts done 6 of 6; not taken 2, not taken as called 2, no answer 0, held 0, cut 2.", t)


def rec(*msgs):
    lines = [json.dumps({"recording": {"format": 1, "boot": None, "recv_us": 0, "recv_unix_ms": 1000000}})]
    for n, (ms, topic, payload) in enumerate(msgs, 1):
        lines.append(json.dumps({"n": n, "recv_us": (ms - 1000000) * 1000, "header": {"topic": topic, "source": topic.split("/")[0]},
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
        r = rec((1002300, "hearing/line", {"line": "l-21", "final": True}),
                (1002500, "mind/decision", {"id": "d-1", "cause": "line", "cause_id": "l-21", "acts": [{"actor": "body", "verb": "move", "setting": "look_up"}]}),
                (1003000, "robot/outcome", {"ask": "d-1-a1", "who": "body", "what": "move.look_up", "outcome": "did"}),
                (1003500, "robot/outcome", {"ask": "d-1-s1", "who": "voice", "what": "say", "outcome": "cut", "by": "pai-voice"}),
                (1013000, "robot/outcome", {"ask": "d-2-a1", "who": "actions", "what": "set_reminder", "outcome": "did"}),
                (1072000, "schedule/due", {"pending": 0}), (1073000, "schedule/due", {"pending": 1}),
                (1075000, "voice/said", {"text": "Time to stretch.", "finished": True}))
        out = side.analyze(r, [], played, self.spec)["lines"]
        self.assertEqual((out[0]["act_done"], out[0]["act_by"]), (True, "robot/outcome"))
        self.assertEqual(out[0]["outcomes"], {"body.move.look_up:did": 1, "voice.say:cut": 1})
        self.assertEqual((out[1]["reminder_set"], out[1]["due"], out[1]["said_after_due"]), (True, True, 1))

    def look(self, *outcomes, line=True):
        played = [{"id": "look", "start_ms": 1001000, "end_ms": 1002000, "said": "Hey Lamp, look at me."}]
        heard = [(1002300, "hearing/line", {"line": "l-21", "final": True}),
                 (1002500, "mind/decision", {"id": "d-7", "cause": "line", "cause_id": "l-21", "acts": []})] if line else []
        out = [(1003000 + k, "robot/outcome", o) for k, o in enumerate(outcomes)]
        return side.analyze(rec(*(heard + out)), [], played, self.spec)["lines"][0]

    def test_with_nobody_in_view_the_call_s_glance_and_no_face_are_kept(self):
        r = self.look({"ask": "body-1", "who": "body", "what": "move.called", "outcome": "did"},
                      {"ask": "d-7-a1", "cause": "l-21", "who": "body", "what": "move.look_at_face", "outcome": "dropped", "why": "no_face"})
        self.assertEqual((r["act_done"], r["look_no_face"], r["called_n"]), (False, True, 1))
        r = self.look({"ask": "d-7-a1", "cause": "l-21", "who": "body", "what": "move.look_at_face", "outcome": "dropped", "why": "busy"})
        self.assertEqual((r["look_no_face"], r["called_n"]), (False, 0))

    def test_a_look_is_named_as_the_contract_names_it(self):
        # Contract 0.10: the verb, then after a dot what it acted on. A body move is move.<move>.
        def done(what, outcome="did", who="body"):
            return self.look({"ask": "d-7-a1", "cause": "l-21", "who": who, "what": what, "outcome": outcome})["act_done"]
        self.assertTrue(done("move.look_left"))
        self.assertTrue(done("move.look_down"))
        for what in ("move.nod", "move.look", "move.look_around", "lookout"):
            self.assertFalse(done(what), what)  # only the mind's own looks (Core Loop's HOLD on #11983)
        self.assertFalse(done("move.look_left", "cut"))
        self.assertFalse(done("say.look", who="voice"))  # a say about looking is not a look
        self.assertEqual(side.act_name("say.reminders"), ("say", "reminders"))
        self.assertEqual(side.act_name("set_reminder"), ("set_reminder", None))

    def test_a_look_is_this_line_s_by_its_cause_or_its_decision(self):
        # Core Loop's HOLD on #11983: the mind's claimed move carries the line as cause and its decision's ask.
        self.assertTrue(self.look({"ask": "d-7-a1", "cause": "l-21", "who": "body", "what": "move.look_up", "outcome": "did"})["act_done"])
        self.assertTrue(self.look({"ask": "d-7-a1", "cause": None, "who": "body", "what": "move.look_up", "outcome": "did"})["act_done"])

    def test_an_idle_look_or_another_line_s_is_not_this_line_s(self):
        idle = {"ask": "body-123-1", "cause": None, "who": "body", "what": "move.look_up", "outcome": "did"}
        other = {"ask": "d-9-a1", "cause": "l-99", "who": "body", "what": "move.look_left", "outcome": "did"}
        r = self.look(idle, other)
        self.assertFalse(r["act_done"])
        self.assertEqual(r["outcomes"], {"body.move.look_up:did": 1, "body.move.look_left:did": 1})  # kept in the counts
        self.assertFalse(self.look({"ask": "d-7-a1", "cause": "l-21", "who": "body", "what": "move.look_up", "outcome": "did"}, line=False)["act_done"])

    def door(self, decision_ms, *outcomes, request=False):
        # Ids as the programs make them on the B lamp: pai-world names hearing/line, the mind's chat door its own.
        played = [{"id": "look", "start_ms": 1001000, "end_ms": 1002000, "said": "Hey Lamp, look at me."},
                  {"id": "time", "start_ms": 1010000, "end_ms": 1011000, "said": "Hey Lamp, what time is it?"}]
        rows = [jrow(1002400, "pai-voice.service", "pai-voice second: request 21 heard 5 words, the last 400 ms after the line ended")] if request else []
        heard = [] if request else [(1002300, "hearing/line", {"line": "w1-line-21", "final": True})]
        return side.analyze(rec(*heard, *[(1003000 + k, "robot/outcome", o) for k, o in enumerate(outcomes)],
                                (decision_ms, "mind/decision", {"id": "d-5f-7", "cause": "line", "cause_id": "h-5f-6", "acts": []})),
                            rows, played, self.spec)["lines"][0]

    def test_a_look_by_the_chat_door_s_own_line_id_is_tied_by_its_decision_s_time(self):
        # Reviewer 4's probe on #11983: no topic joins the two line ids, and the decision comes after the outcome.
        look = {"ask": "d-5f-7-a1", "cause": "h-5f-6", "who": "body", "what": "move.look_up", "outcome": "did"}
        self.assertTrue(self.door(1004000, look)["act_done"])
        self.assertTrue(self.door(1004000, look, request=True)["act_done"])  # heard by the voice, no hearing/line
        self.assertFalse(self.door(1012000, look)["act_done"])  # the decision is in the next line's window
        self.assertFalse(self.door(1004000, {**look, "ask": "body-123-1", "cause": None})["act_done"])
        for ask in ("d-5f-70-a1", "d-5f-7-b1", "d-5f-7"):
            self.assertFalse(self.door(1004000, {**look, "ask": ask})["act_done"], ask)

    def test_a_decision_naming_another_heard_line_is_that_line_s(self):
        played = [{"id": "look", "start_ms": 1001000, "end_ms": 1002000, "said": "Hey Lamp, look at me."}]
        r = side.analyze(rec((1000100, "hearing/line", {"line": "l-20", "final": True}), (1002300, "hearing/line", {"line": "l-21", "final": True}),
                             (1002500, "mind/decision", {"id": "d-6", "cause": "line", "cause_id": "l-20", "acts": []}),
                             (1003000, "robot/outcome", {"ask": "d-6-a1", "cause": "l-20", "who": "body", "what": "move.look_up", "outcome": "did"})),
                         [], played, self.spec)["lines"][0]
        self.assertFalse(r["act_done"])

    def test_look_at_me_is_look_at_face(self):
        # #11986: the mind's "look at me". With no face to turn to, the body drops it.
        look = {"ask": "d-5f-7-a1", "cause": "h-5f-6", "who": "body", "what": "move.look_at_face", "outcome": "did"}
        self.assertTrue(self.door(1004000, look)["act_done"])
        self.assertFalse(self.door(1004000, {**look, "outcome": "dropped", "why": "no_face"})["act_done"])

    def test_a_look_dropped_is_not_done(self):
        played = [{"id": "look", "start_ms": 1001000, "end_ms": 1002000, "said": "Hey Lamp, look at me."}]
        r = rec((1003000, "robot/outcome", {"ask": "d-1-a1", "who": "body", "what": "move.look_left", "outcome": "dropped"}))
        self.assertIs(side.analyze(r, [], played, self.spec)["lines"][0]["act_done"], False)


class FakeLamp:
    def __init__(self, fail_on=None):
        self.calls, self.fail_on = [], fail_on

    def side(self, *a, **k):
        self.calls.append(a[0])
        if a[0] == "can-hear":
            return json.dumps({"muted": False, "permitted": True})
        return "1"

    def sh(self, command, **k):
        self.calls.append(command.split()[3] if "barm-steps" in command else command)
        if self.fail_on and self.fail_on in command:
            return 1, "", "failed"
        return 0, "", ""


class Preflight(unittest.TestCase):
    def test_a_missing_script_or_a_pai_bus_that_cannot_run_stops_before_any_change(self):
        a = types.SimpleNamespace(trial="/opt/pai-brain-trial", pai_bus="/opt/pai-brain-trial/pai-bus")
        self.assertIsNone(bench.preflight(FakeLamp(), a))
        self.assertIn("barm-steps.sh", bench.preflight(FakeLamp(fail_on="test -f"), a))
        self.assertIn("chmod 0755", bench.preflight(FakeLamp(fail_on="test -x"), a))

    def test_run_stops_at_the_preflight(self):
        lamp = FakeLamp(fail_on="test -x")
        with mock.patch.object(bench, "Lamp", lambda ssh: lamp):
            self.assertEqual(bench.cmd_run(Forgetting.args(None, ssh="x", pai_bus="/x/pai-bus")), 1)
        self.assertNotIn("forget", lamp.calls)
        self.assertFalse(any("barm" in c for c in lamp.calls if isinstance(c, str) and "test" not in c))


class Forgetting(unittest.TestCase):
    """The recordings go with the run, whatever stops it (Reviewer 1's P2 on #11934)."""

    def args(self, **k):
        a = types.SimpleNamespace(keep=False, trial="/opt/t", pai_bus="/opt/t/pai-bus", lamp="lamp-x", no_lock_check=True, order="A,B",
                                  lines=os.path.join(HERE, "lines.json"), out=tempfile.mkdtemp())
        a.__dict__.update(k)
        return a

    def test_a_failed_switch_back_still_forgets(self):
        lamp = FakeLamp(fail_on=" back")
        with mock.patch.object(bench, "Lamp", lambda ssh: lamp), mock.patch.object(bench, "SETTLE_S", 0), \
                mock.patch.object(bench, "round_", lambda *x, **k: {"arm": x[2], "round": x[3], "void": "test"}):
            with self.assertRaises(RuntimeError):
                bench.cmd_run(self.args(ssh="x"))
        self.assertEqual(lamp.calls[-1], "forget")

    def test_a_failed_round_forgets_and_keep_keeps(self):
        def boom(*x, **k):
            raise RuntimeError("the round failed")
        for keep, want in ((False, ["forget"]), (True, [])):
            lamp = FakeLamp()
            with mock.patch.object(bench, "Lamp", lambda ssh: lamp), mock.patch.object(bench, "round_", boom):
                with self.assertRaises(RuntimeError):
                    bench.cmd_round(self.args(ssh="x", arm="A", keep=keep))
            self.assertEqual([c for c in lamp.calls if c == "forget"], want)


class Posture(unittest.TestCase):
    """The posture answer against where the body is, as body/posture says it (#11876)."""

    def setUp(self):
        with open(os.path.join(HERE, "lines.json")) as f:
            self.spec = json.load(f)["lines"]
        self.played = [{"id": "posture", "start_ms": 1001000, "end_ms": 1003000, "said": "Hey Lamp, are you standing or folded?"}]

    def run_with(self, stand, said):
        msgs = [(1000000 + k * 1000, "body/posture", {"stand": stand, "share": 100, "moving": False}) for k in range(4)] if stand else []
        msgs.append((1005000, "voice/said", {"text": said, "finished": True}))
        return side.analyze(rec(*msgs), [], self.played, self.spec)["lines"][0]

    def test_standing_said_while_standing(self):
        r = self.run_with("standing", "I'm standing up.")
        self.assertEqual((r["posture"], r["said_ok"]), ("standing", True))

    def test_folded_said_while_standing_is_wrong(self):
        r = self.run_with("standing", "I'm folded away.")
        self.assertEqual((r["posture"], r["said_ok"]), ("standing", False))

    def test_a_negated_word_does_not_count(self):
        # Reviewer 1's P3 on #11934.
        self.assertFalse(side.says_posture(["Not standing, folded."], "standing"))
        self.assertTrue(side.says_posture(["Not standing, folded."], "folded"))
        self.assertTrue(side.says_posture(["I'm standing, not folded."], "standing"))
        self.assertTrue(side.says_posture(["I\u2019m not folded, I'm standing tall."], "standing"))
        self.assertFalse(side.says_posture(["I'm folded, so I'm not standing."], "standing"))
        self.assertFalse(side.says_posture(["I'm standing. Well, folded."], "standing"))

    def test_a_stale_posture_is_not_the_truth(self):
        msgs = [(990000, "body/posture", {"stand": "folded"}), (1005000, "voice/said", {"text": "I'm standing.", "finished": True})]
        r = side.analyze(rec(*msgs), [], self.played, self.spec)["lines"][0]
        self.assertEqual((r["posture"], r["said_ok"]), (None, True))

    def test_no_body_posture_under_a_falls_back_to_either_word(self):
        r = self.run_with(None, "I'm standing.")
        self.assertEqual((r["posture"], r["said_ok"]), (None, True))
        self.assertIn("body/posture: none", bench.cell(r))


class CarriedReminder(unittest.TestCase):
    """The due reminder said once: set in an A round, it falls due in the B round after it (#11876)."""

    def setUp(self):
        with open(os.path.join(HERE, "lines.json")) as f:
            doc = json.load(f)
        self.spec, self.carry = doc["lines"], doc["carry"]
        self.due = {"id": "carry-due", "kind": "due", "start_ms": 1000000, "end_ms": 1100000, "words": ["water"]}
        self.impulse = (1050000, "skills/impulses", {"impulses": [{"id": "i-skills-1", "skill": "reminders", "kind": "owed"}]})

    def test_said_once_with_its_outcome(self):
        r = side.analyze(rec((1048000, "schedule/due", {"pending": 0}), (1049000, "schedule/due", {"pending": 1}), self.impulse,
                             (1052000, "voice/said", {"text": "Time to drink some water.", "finished": True}),
                             (1054000, "robot/outcome", {"ask": "d-1-s1", "cause": "i-skills-1", "who": "voice", "what": "say", "outcome": "did"})),
                         [], [self.due], self.spec)["lines"][0]
        self.assertEqual((r["result"], r["says"], r["impulses"], r["outcomes"]), ("said once", 1, 1, {"voice.say:did": 1}))
        self.assertEqual(bench.cell(r), "said once, 1 impulse, voice.say:did 1")

    def test_said_twice_by_two_routes(self):
        # The voice's own fixed line (request 30, its words on voice/said under that request), and the mind's words.
        rows = [jrow(1050300, "pai-voice.service", "pai-voice second: request 30 first answer audio 300 ms after the words were heard: its fixed line, said now (local reminder)"),
                jrow(1052500, "pai-voice.service", "pai-voice schedule-consumer: reminder id 4 delivery 1: said; its completion is kept, to be acknowledged")]
        r = side.analyze(rec((1048000, "schedule/due", {"pending": 0}), (1049000, "schedule/due", {"pending": 1}), self.impulse,
                             (1052000, "voice/said", {"text": "Water time.", "finished": True, "request": 30}),
                             (1060000, "voice/said", {"text": "Remember to drink some water.", "finished": True})),
                         rows, [self.due], self.spec)["lines"][0]
        self.assertEqual((r["result"], r["consumer_said"]), ("said 2 times", 1))
        self.assertEqual(r["said_by"], {"fixed line": 1, "voice/said": 1, "robot/outcome": 0, "robot/outcome alone": 0, "skill spoken": 0})
        self.assertIn("**said 2 times**", bench.cell(r))
        self.assertIn("the voice's own route said it 1", bench.cell(r))

    def double(self, *extra):
        rows = [jrow(1050300, "pai-voice.service", "pai-voice second: request 30 first answer audio 300 ms after the words were heard: its fixed line, said now (local reminder)"),
                jrow(1052500, "pai-voice.service", "pai-voice schedule-consumer: reminder id 4 delivery 1: said; its completion is kept, to be acknowledged")]
        return side.analyze(rec((1048000, "schedule/due", {"pending": 0}), (1049000, "schedule/due", {"pending": 1}), self.impulse,
                                (1052000, "voice/said", {"text": "Water time.", "finished": True, "request": 30}), *extra),
                            rows, [self.due], self.spec)["lines"][0]

    def test_with_outcomes_a_double_say_by_two_routes_still_counts_two(self):
        # Reviewer 4's probe on #11968: the skill's say (its outcome) and the old schedule consumer's fixed line.
        r = self.double((1060000, "voice/said", {"text": "Remember to drink some water.", "finished": True}),
                        (1061000, "robot/outcome", {"ask": "s-1", "cause": "i-skills-1", "who": "voice", "what": "say", "outcome": "did", "took_ms": 1500}))
        self.assertEqual((r["result"], r["said_by"]["robot/outcome"], r["said_by"]["robot/outcome alone"]), ("said 2 times", 1, 0))

    def test_an_outcome_on_the_fixed_line_is_the_same_saying(self):
        r = self.double((1052600, "robot/outcome", {"ask": "s-1", "cause": "i-skills-1", "who": "voice", "what": "say", "outcome": "did", "took_ms": 2400}))
        self.assertEqual((r["result"], r["said_by"]["robot/outcome alone"]), ("said once", 0))

    def test_an_outcome_with_no_sound_seen_is_a_saying_of_its_own(self):
        r = self.double((1070000, "robot/outcome", {"ask": "s-2", "cause": "i-skills-1", "who": "voice", "what": "say", "outcome": "did", "took_ms": 1000}))
        self.assertEqual((r["result"], r["said_by"]["robot/outcome alone"]), ("said 2 times", 1))

    def test_a_skill_s_say_is_say_dot_its_skill(self):
        # Contract 0.10: a skill's say is say.<skill>; the reminders skill's say counts as a say.
        r = self.double((1052600, "robot/outcome", {"ask": "s-1", "cause": "i-skills-1", "who": "voice", "what": "say.reminders", "outcome": "did", "took_ms": 2400}),
                        (1070000, "robot/outcome", {"ask": "s-2", "cause": "i-skills-1", "who": "voice", "what": "say.reminders", "outcome": "did", "took_ms": 1000}))
        self.assertEqual((r["result"], r["said_by"]["robot/outcome"], r["said_by"]["robot/outcome alone"]), ("said 2 times", 2, 1))

    def test_the_mind_s_own_ask_is_a_saying(self):
        due = {"ask": "due-0a1b2c3d-4-1-9", "cause": "due-0a1b2c3d-4-1-9", "who": "voice", "what": "talk", "outcome": "did", "took_ms": 2000}
        r = side.analyze(rec((1048000, "schedule/due", {"pending": 0}), (1049000, "schedule/due", {"pending": 1}),
                             (1052000, "voice/said", {"text": "Time to drink some water.", "finished": True}),
                             (1053000, "robot/outcome", due)), [], [self.due], self.spec)["lines"][0]
        self.assertEqual((r["result"], r["outcomes"], r["said_by"]["robot/outcome alone"]), ("said once", {"voice.talk:did": 1}, 0))

    def test_an_outcome_of_another_cause_or_not_did_is_not_counted(self):
        r = self.double((1052600, "robot/outcome", {"cause": "i-other", "what": "say", "outcome": "did"}),
                        (1070000, "robot/outcome", {"cause": "i-skills-1", "what": "say", "outcome": "cut"}))
        self.assertEqual((r["result"], r["said_by"]["robot/outcome"]), ("said once", 0))

    def test_a_delivery_said_twice_counts_twice(self):
        # Reviewer 4's P3: deliveries are counted by their lines, not their text.
        rows = [jrow(1052500, "pai-voice.service", "pai-voice schedule-consumer: reminder id 4 delivery 1: said; its completion is kept, to be acknowledged"),
                jrow(1062500, "pai-voice.service", "pai-voice schedule-consumer: reminder id 4 delivery 1: said; its completion is kept, to be acknowledged")]
        r = side.analyze(rec((1048000, "schedule/due", {"pending": 0}), (1049000, "schedule/due", {"pending": 1})), rows, [self.due], self.spec)["lines"][0]
        self.assertEqual(r["result"], "said 2 times")

    def test_the_schedule_said_every_second_is_not_a_due(self):
        # schedule/due is the schedule's state, said once a second: only a rise in pending is a thing come due.
        steady = [(1000000 + k * 1000, "schedule/due", {"pending": 0}) for k in range(90)]
        self.assertEqual(side.analyze(rec(*steady), [], [self.due], self.spec)["lines"][0]["result"], "not due")
        self.assertEqual(side.due_moments([(ms, t, pl) for ms, t, pl in steady] + [(1095000, "schedule/due", {"pending": 2}),
                                           (1096000, "schedule/due", {"pending": 2}), (1097000, "schedule/due", {"pending": 1}),
                                           (1098000, "schedule/due", {"pending": 2})], 0, 2000000), [1095000, 1098000])

    def test_not_due_and_void(self):
        r = side.analyze(rec(), [], [self.due, dict(self.due, id="late", void="due before this round was recording")], self.spec)["lines"]
        self.assertEqual(r[0]["result"], "not due")
        self.assertEqual(bench.cell(r[1]), "VOID: due before this round was recording")

    def test_the_carry_line_is_set_and_not_judged_due_in_its_own_round(self):
        played = [{"id": "carry", "start_ms": 1001000, "end_ms": 1004000, "said": "Hey Lamp, remind me in five minutes to drink some water."}]
        rows = [json.dumps({"__REALTIME_TIMESTAMP": str(1005000 * 1000), "_SYSTEMD_UNIT": "pai-actions.service", "_PID": "8",
                            "MESSAGE": "pai-actions: set_reminder: done in 6 ms"})]
        r = side.analyze(rec(), rows, played, self.spec + [self.carry])["lines"][0]
        self.assertEqual((r["reminder_set"], r.get("carried"), "due" in r), (True, True, False))
        self.assertIn("reminder set, falls due next round", bench.cell(r))

    def test_a_run_carries_from_each_a_into_the_b_after_it(self):
        seen = []

        def fake(lamp, args, arm, number, spec, run_dir, carry=None, carried=None):
            seen.append((arm, carry and carry["id"], carried))
            out = {"arm": arm, "round": number, "lines": []}
            if carry:
                out.update(carry_due_ms=5000 + number, carry_words=["water"])
            return out

        lamp = FakeLamp()
        with mock.patch.object(bench, "Lamp", lambda ssh: lamp), mock.patch.object(bench, "SETTLE_S", 0), \
                mock.patch.object(bench, "round_", fake):
            bench.cmd_run(Forgetting.args(None, ssh="x", order="A,B,A,B,A"))
        self.assertEqual(seen, [("A", "carry", None), ("B", None, {"due_ms": 5001, "words": ["water"]}),
                                ("A", "carry", None), ("B", None, {"due_ms": 5003, "words": ["water"]}), ("A", None, None)])


def jrow(ms, unit, msg, pid="7"):
    return json.dumps({"__REALTIME_TIMESTAMP": str(int(ms * 1000)), "_SYSTEMD_UNIT": unit, "_PID": pid, "MESSAGE": msg})


class LivePass(unittest.TestCase):
    """The 20-minute live test: Brain v3's acts from robot/outcome, today's from the voice's lines."""

    def setUp(self):
        with open(os.path.join(HERE, "lines.json")) as f:
            self.live = json.load(f)["live"]
        self.task = [{"id": "task", "start_ms": 1001000, "end_ms": 1004000, "said": "Hey Lamp, ask Hermes to write a two line poem about the evening."}]

    def test_a_task_by_today_s_voice(self):
        V = "pai-voice.service"
        rows = [jrow(1004300, V, "pai-voice second: request 21 heard 12 words, the last 250 ms after the line ended"),
                jrow(1005000, V, "pai-voice second: request 21 asked for start_agent_task; the tasks part answered in 12 ms; the answer was sent"),
                jrow(1015000, V, "pai-voice: task 9 handed over with no known person's yes: no linked record (PAI_SERVICE_RECORDS_TASKS)"),
                jrow(1174000, V, "pai-voice: task news told: task 9, 900 ms after it landed")]
        r = side.analyze(rec(), rows, self.task, self.live)["lines"][0]
        self.assertEqual((r["task_started"], r["task_handed"], r["task_news"], r["act_by"]), (True, True, True, "voice"))
        self.assertEqual(bench.live_cell(r), "no answer task started/handed/news")  # heard as a turn; no "first answer audio" line here

    def test_news_after_the_window_is_not_counted(self):
        rows = [jrow(1004000 + 181000, "pai-voice.service", "pai-voice: task news told: task 9, 900 ms after it landed")]
        self.assertFalse(side.analyze(rec(), rows, self.task, self.live)["lines"][0]["task_news"])

    HEARD = "pai-voice second: request 21 heard 12 words, the last 250 ms after the line ended"

    def task_pass(self, *msgs, then=True, rows=None):
        """A task line under B, heard by the voice, with the person's yes at 1020000 and the recording running
        to the window's end. The chat door's line ids (h-...) are on no topic."""
        rows = [jrow(1004300, "pai-voice.service", self.HEARD)] if rows is None else rows
        played = [dict(self.task[0], then_ms=1020000)] if then else self.task
        out = side.analyze(rec(*msgs, (1004000 + 180000, "voice/state", {})), list(rows), played, self.live)
        return out["lines"][0]

    OFFER = (1006000, "mind/decision", {"id": "d-b-4", "cause": "line", "cause_id": "h-b-1", "said": True,
                                        "acts": [{"actor": "tasks", "verb": "prepare", "setting": "accepted"}]})
    RUN = (1022000, "mind/decision", {"id": "d-b-5", "cause": "line", "cause_id": "h-b-2", "said": True,
                                      "acts": [{"actor": "tasks", "verb": "run", "setting": "accepted"}]})

    @staticmethod
    def ended(ms, outcome, why=None, ask="d-b-5-a1", cause="h-b-2", what="run", who="tasks"):
        return (ms, "robot/outcome", {"ask": ask, "cause": cause, "who": who, "what": what, "outcome": outcome, "why": why})

    def test_a_task_by_brain_v3_from_the_offer_to_its_outcome(self):
        r = self.task_pass(self.OFFER, self.RUN, self.ended(1060000, "did"))
        self.assertEqual((r["task_started"], r["act_done"], r["act_by"]), (True, True, "robot/outcome"))
        self.assertEqual((r["task_asks"], r["task_ended"]), ([["prepare", "accepted"], ["run", "accepted"]], ["did", None]))
        self.assertTrue(bench.live_cell(r).endswith("task did (robot/outcome)"))

    def test_a_task_that_stopped_says_where(self):
        refused = (1022000, "mind/decision", dict(self.RUN[2], acts=[{"actor": "tasks", "verb": "run", "setting": "busy"}]))
        not_prepared = (1006000, "mind/decision", dict(self.OFFER[2], acts=[{"actor": "tasks", "verb": "prepare", "setting": "not_allowed"}]))
        cancelled = (1022000, "mind/decision", dict(self.RUN[2], acts=[{"actor": "tasks", "verb": "cancel", "setting": "accepted"}]))
        for msgs, want in (([], "task none"), ([self.OFFER], "task offered, not run"), ([not_prepared], "task prepare refused: not_allowed"),
                           ([self.OFFER, refused], "task run refused: busy"), ([self.OFFER, cancelled], "task cancelled"),
                           ([self.OFFER, self.RUN], "task run, no outcome yet"),
                           ([self.OFFER, self.RUN, self.ended(1023000, "failed", "uncertain")], "task failed uncertain"),
                           ([self.OFFER, self.RUN, self.ended(1023000, "dropped", "busy")], "task dropped busy")):
            r = self.task_pass(*msgs)
            self.assertFalse(r["act_done"], want)
            self.assertTrue(bench.live_cell(r).endswith(want), (bench.live_cell(r), want))

    def test_a_line_taken_as_not_said_to_the_lamp_is_a_missed_call(self):
        # lamp-dbda, 21 Dec 01:14: every word of the task was heard, "Lamp" was not among them, and its yes went the same way.
        held = "pai-voice second: request %d: its answer is held back: not \"Hey Lamp\", and no conversation going on (PAI_SIMPLE_CALL)"
        V = "pai-voice.service"
        rows = [jrow(1004300, V, self.HEARD), jrow(1004310, V, held % 21),
                jrow(1020300, V, "pai-voice second: request 23 heard 3 words, the last 303 ms after the line ended"), jrow(1020310, V, held % 23)]
        r = self.task_pass(rows=rows)
        self.assertEqual((r["outcome"], r["not_called"], r["yes_not_called"]), ("held", True, True))
        self.assertEqual(bench.live_cell(r), "NOT CALLED task none yes NOT CALLED")
        self.assertIn("not taken as called", bench.cell(r))
        # held for another reason is a held answer, and may pass
        echo = [rows[0], jrow(1004310, V, "pai-voice second: request 21: its answer is held back: the lamp's own echo: of its 6 words, 6 in it")]
        r = self.task_pass(rows=echo)
        self.assertEqual((r["outcome"], r["not_called"], r["yes_not_called"]), ("held", False, False))
        self.assertTrue(bench.live_ok({"outcome": "held", "said_ok": None}))
        self.assertFalse(bench.live_ok({"outcome": "held", "said_ok": None, "not_called": True}))

    def test_a_line_never_heard_has_no_task(self):
        r = self.task_pass(self.OFFER, self.RUN, self.ended(1060000, "did"), rows=[])
        self.assertEqual((r["act_done"], r["task_asks"]), (False, []))

    def test_another_task_s_outcome_or_a_cancel_is_not_this_line_s(self):
        for o in (self.ended(1030000, "did", ask="d-b-1-a1", cause="h-a-9"), self.ended(1030000, "did", ask="t-9", cause=None),
                  self.ended(1030000, "did", what="cancel"), self.ended(1030000, "did", who="skills")):
            self.assertFalse(self.task_pass(self.OFFER, o)["act_done"], o)

    def test_a_task_is_tied_by_the_yes_s_own_line_once_the_mind_hears_hearing_line(self):
        # mind/hear gives the mind hearing/line's id: the yes is another line than the one that asked.
        lines = [(1004200, "hearing/line", {"line": "w-line-1", "final": True}), (1020200, "hearing/line", {"line": "w-line-2", "final": True})]
        offer = (1006000, "mind/decision", dict(self.OFFER[2], cause_id="w-line-1"))
        run = (1022000, "mind/decision", dict(self.RUN[2], cause_id="w-line-2"))
        r = self.task_pass(*lines, offer, run, self.ended(1060000, "did", cause="w-line-2"))
        self.assertTrue(r["act_done"])
        other = (1021000, "hearing/line", {"line": "w-line-3", "final": True})
        theirs = (1023000, "mind/decision", dict(self.RUN[2], id="d-b-6", cause_id="w-line-3"))
        r = self.task_pass(*lines, other, offer, theirs, self.ended(1060000, "did", ask="d-b-6-a1", cause="w-line-3"))
        self.assertEqual((r["act_done"], r["task_asks"]), (False, [["prepare", "accepted"]]))

    def test_the_voice_s_own_task_counts_by_its_outcome_where_the_voice_asked(self):
        V = "pai-voice.service"
        rows = [jrow(1004300, V, self.HEARD),
                jrow(1005000, V, "pai-voice second: request 21 asked for start_agent_task; the tasks part answered in 12 ms; the answer was sent")]
        did = self.ended(1012000, "did", ask="tasks-3", cause=None, what="confirm")
        self.assertTrue(self.task_pass(did, rows=rows)["act_done"])
        self.assertFalse(self.task_pass(did)["act_done"])

    def test_a_line_the_recording_ended_before_is_not_judged(self):
        # lamp-dbda, 21 Dec: record-all reached its 64 MiB 212 s into a pass, before the task.
        r = side.analyze(rec((1006000, "voice/state", {})), [], self.task, self.live)["lines"][0]
        self.assertEqual((r["recorded"], r["act_done"]), (False, None))
        self.assertTrue(bench.live_cell(r).endswith("not recorded"))
        row = bench.live_row("t", 1, {"arm": "B"}, {"lines": [r]})
        self.assertEqual((row[3], row[bench.LIVE_HEAD.index("why")]), ("VOID", "the recording ended before: task"))
        self.assertIn("not recorded to its end", bench.cell(r))

    def test_the_recorder_s_limit_follows_the_round_and_the_disk(self):
        gb = 2**30
        self.assertEqual(side.record_mb(770, 37 * gb), 770)
        self.assertEqual(side.record_mb(30, 37 * gb), 64)
        self.assertEqual(side.record_mb(9000, 37 * gb), side.RECORD_MB_MOST)
        self.assertEqual(side.record_mb(770, int(2.5 * gb)), 512)

    def test_the_row(self):
        ok = {"outcome": "played", "said_ok": None, "act": "look", "act_done": True}
        lines = [dict(ok, id=i) for i in ("time", "light", "look", "task")] + [
            {"id": "reminder", "outcome": "played", "act": "reminder", "reminder_set": True, "due": True, "said_after_due": 1}]
        state = {"arm": "B", "restarts": 0, "health": "ok", "hearing": "open"}
        self.assertEqual(bench.live_row("t", 3, state, {"lines": lines})[:4], ["t", "3", "B", "PASS"])
        lines[-1]["said_after_due"] = 2
        self.assertEqual(bench.live_row("t", 3, state, {"lines": lines})[3], "CHECK")
        self.assertIn("said x2", bench.live_row("t", 3, state, {"lines": lines})[6])
        row = bench.live_row("t", 4, {}, {"void": "the lamp's lock is held"})
        self.assertEqual((row[3], row[WHY], len(row)), ("VOID", "the lamp's lock is held", len(bench.LIVE_HEAD)))

    def test_the_room_a_pass_played_in_is_read_from_pai_name_s_minute_lines(self):
        # pai-name's own minute lines, as on the main test lamp on 21 Dec: the room at -64 dB, then near full scale.
        def minute(at_s, lost, p50, p99, unit="pai-name.service"):
            return json.dumps({"__REALTIME_TIMESTAMP": str(int(at_s * 1e6)), "_SYSTEMD_UNIT": unit,
                               "MESSAGE": "pai-name: last minute: steps=750 rested=0 ms_a_step=91.6 longest_block_ms=83.0 heard=2 "
                                          "stops=0 rescued_steps=0 sound_lost=%d steps_in_all=1 passed_over_in_all=0 "
                                          "loudest_db_p50=%s loudest_db_p99=%s pass" % (lost, p50, p99)})
        t0 = 1_797_825_600  # a minute's end, Unix seconds
        rows = [minute(t0 - 60, 0, -64.3, -34.7),  # the minute before the pass: left out
                minute(t0, 0, -64.3, -34.7), minute(t0 + 60, 111, -18.8, -0.6), minute(t0 + 120, 66, -14.0, -1.4),
                minute(t0 + 180, 0, -23.8, -0.5),  # covers the pass's last seconds and after
                minute(t0 + 300, 9, -10.0, 0.0),  # long after the pass: left out
                "not json", json.dumps({"MESSAGE": "pai-name: heard its name: score=0.97"})]
        room = side.room(rows, (t0 - 30) * 1000, (t0 + 130) * 1000)
        self.assertEqual(room, {"minutes": 4, "loud_p50_db": -21.3, "loud_p99_db": -0.5, "frames_lost": 177})
        self.assertIsNone(side.room(rows[-2:], (t0 - 30) * 1000, (t0 + 130) * 1000))
        # in the live row, last, beside the counts; none when the pass didn't run or had no minute lines
        row = bench.live_row("t", 9, {"arm": "B"}, {"lines": [{"id": "light", "outcome": "played", "act": None}], "room": room})
        self.assertEqual((row[bench.LIVE_HEAD.index("room_db")], row[bench.LIVE_HEAD.index("frames_lost")]), ("-21.3", "177"))
        self.assertEqual(len(row), len(bench.LIVE_HEAD))
        row = bench.live_row("t", 10, {}, {"void": "the lamp's lock is held"})
        self.assertEqual((row[-3:-1], len(row)), (["", ""], len(bench.LIVE_HEAD)))

    def test_each_pass_plays_some_lines_as_a_case_and_its_row_says_how_each_went(self):
        # The PM's c7907629237 on #11876: far on one line every pass, busy on two once an hour, heldout when its clips are here.
        ids = ["time", "light", "reminder", "look", "task"]
        self.assertEqual(bench.plan_cases(ids, 1, busy=False, heldout=False), {"light": "far"})
        self.assertEqual(bench.plan_cases(ids, 2, busy=False, heldout=False), {"reminder": "far"})  # it turns each pass
        got = bench.plan_cases(ids, 1, busy=True, heldout=True)
        self.assertEqual(got, {"light": "far", "look": "heldout", "reminder": "busy", "task": "busy"})
        self.assertEqual(bench.plan_cases(["time"], 3, busy=True, heldout=True), {"time": "far"})  # never two on a line
        self.assertEqual(bench.plan_cases([], 1, busy=True, heldout=True), {})
        # each line meets far in time
        self.assertEqual({bench.plan_cases(ids, n, False, False).popitem()[0] for n in range(5)}, set(ids))

        # The live pass plays a case's line through room_sound and keeps the line's own start and end.
        class Room:
            calls = []

            def play(self, case, text, voice, rate, clip=None):
                self.calls.append((case, voice, rate))
                return 1.0, 3.5  # a bed of talk began 1 s before the line

        class Lamp:
            def side(self, *a):
                return {"can-hear": '{"muted": false, "permitted": true}', "record": "1", "stop": "",
                        "analyze": '{"lines": []}'}[a[0]]

            def sh(self, cmd, timeout=None):
                return 0, "+0700", ""

            def now_ms(self):
                return 0, 0

        args = type("A", (), {"voice": "Samantha", "rate": 180, "call": None, "pai_bus": "/x"})()
        spec = [{"id": "time", "say": "Hey Lamp, what time is it?"}, {"id": "light", "say": "Hey Lamp, warmer light."}]
        said, real_sleep = [], bench.time.sleep
        saved = (bench.say, bench.wait_done, bench.in_nap)
        bench.say, bench.wait_done, bench.in_nap = (lambda t, v, r: said.append(t)), (lambda lamp: True), (lambda: False)
        bench.time.sleep = lambda s: None
        try:
            out = bench.round_(Lamp(), args, "B", 7, spec, "/tmp/x", cases={"light": "far"}, room=Room())
        finally:
            bench.say, bench.wait_done, bench.in_nap = saved
            bench.time.sleep = real_sleep
        self.assertEqual(said, ["Hey Lamp, what time is it?"])  # the plain line by say, the case's by room_sound
        self.assertEqual(Room.calls, [("far", "Samantha", 180)])
        light = [p for p in out["played"] if p["id"] == "light"][0]
        self.assertEqual((light["case"], round(light["end_ms"] - light["start_ms"])), ("far", 2500))
        self.assertNotIn("case", [p for p in out["played"] if p["id"] == "time"][0])

        # The row: case and line, how the voice took it, the cut and the time to the first sound; no words.
        played = [{"id": "time", "start_ms": 0, "end_ms": 2000},
                  {"id": "light", "case": "far", "start_ms": 10000, "end_ms": 12000},
                  {"id": "look", "case": "busy", "start_ms": 20000, "end_ms": 22000},
                  {"id": "task", "case": "busy", "start_ms": 30000, "end_ms": 32000}]
        lines = [{"id": "time", "outcome": "played", "act": None},
                 {"id": "light", "outcome": "played", "first_sound_ms": 1900, "act": None},  # from the line's end
                 {"id": "look", "outcome": "cut", "cut_words": "0/4", "act": None},
                 {"id": "task", "outcome": "held", "not_called": True, "act": None}]
        cell = bench.cases_cell({"played": played, "lines": lines})
        self.assertEqual(cell, "far light: played 1.9 s; busy look: cut 0/4; busy task: NOT CALLED")
        row = bench.live_row("t", 11, {"arm": "B"}, {"played": played, "lines": lines})
        self.assertEqual((row[bench.LIVE_HEAD.index("cases")], len(row)), (cell, len(bench.LIVE_HEAD)))
        self.assertEqual(bench.cases_cell({"void": "the nap hour"}), "")
        # the hour's bed is played only by a pass that ran it: a void pass leaves it due (hear-m2's P2 on #12230)
        self.assertIs(bench.busy_played({"played": played, "lines": lines}), True)
        self.assertIs(bench.busy_played({"played": played[:2], "lines": lines}), False)
        self.assertIs(bench.busy_played({"void": "the nap hour", "played": played}), False)
        self.assertIs(bench.busy_played({"void": "the nap hour"}), False)

    def test_a_missed_wake_is_counted_apart_from_the_build_s_result(self):
        ok = {"outcome": "played", "said_ok": None, "act": None}
        missed = {"outcome": "held", "said_ok": None, "said_expected": True, "act": None, "not_called": True}
        lines = [dict(ok, id="light"), dict(missed, id="time"), dict(missed, id="look")]
        row = bench.live_row("t", 5, {"arm": "B"}, {"lines": lines})
        miss = bench.LIVE_HEAD.index("missed_wake")
        self.assertEqual((row[3], row[WHY], row[miss]), ("PASS", "missed wake, not the build's: time, look", "2"))
        self.assertEqual(row[bench.LIVE_HEAD.index("time")], "NOT CALLED")
        # a called line that fails still fails the build
        lines[0]["outcome"] = "no answer"
        self.assertEqual(bench.live_row("t", 5, {"arm": "B"}, {"lines": lines})[3], "CHECK")
        # nothing called: nothing of the build's to judge
        row = bench.live_row("t", 6, {"arm": "B"}, {"lines": [dict(missed, id="time")]})
        self.assertEqual((row[3], row[miss]), ("NO CALL", "1"))
        # none missed
        self.assertEqual(bench.live_row("t", 7, {"arm": "B"}, {"lines": [dict(ok, id="light")]})[miss], "0")
        self.assertEqual(bench.live_row("t", 8, {}, {"void": "the lamp's lock is held"})[miss], "")

    def test_a_task_s_missed_yes_is_counted_apart_and_its_act_left_unjudged(self):
        # Reviewer 1's P2 on #12099: the yes held as not called is the hearing's, not the build's.
        light = {"id": "light", "outcome": "played", "said_ok": None, "act": None}
        task = {"id": "task", "outcome": "played", "said_ok": None, "act": "task", "act_done": False, "yes_not_called": True}
        row = bench.live_row("t", 9, {"arm": "B"}, {"lines": [light, task]})
        miss = bench.LIVE_HEAD.index("missed_wake")
        self.assertEqual((row[3], row[WHY], row[miss]), ("PASS", "missed wake, not the build's: task (its yes)", "1"))
        self.assertIn("yes NOT CALLED", row[bench.LIVE_HEAD.index("task")])
        # what came before the yes still counts: an answer left silent fails
        row = bench.live_row("t", 9, {"arm": "B"}, {"lines": [light, dict(task, outcome="no answer")]})
        self.assertEqual((row[3], row[miss]), ("CHECK", "1"))
        # the yes heard, the act not done: the build's
        self.assertEqual(bench.live_row("t", 9, {"arm": "B"}, {"lines": [light, dict(task, yes_not_called=False)]})[3], "CHECK")

    def test_a_pass_with_no_lines_judges_nothing(self):
        # Reviewer 1's P3 on #12099: all([]) read PASS.
        row = bench.live_row("t", 10, {"arm": "B"}, {"lines": []})
        self.assertEqual((row[3], row[WHY]), ("NO CALL", "no line judged"))

    def test_a_heard_line_left_silent_fails(self):
        # hear-m2's P1 on #11953: B silent on "what time is it?" is what the live test is for.
        silent = {"id": "time", "outcome": "no answer", "said_n": 0, "said_ok": None, "said_expected": True, "act": None}
        self.assertFalse(bench.live_ok(silent))
        self.assertEqual(bench.live_row("t", 1, {"arm": "B"}, {"lines": [silent]})[3], "CHECK")

    def test_a_played_answer_with_nothing_on_voice_said_fails_where_words_are_expected(self):
        r = {"id": "time", "outcome": "played", "said_n": 0, "said_ok": None, "said_expected": True, "act": None}
        self.assertFalse(bench.live_ok(r))
        self.assertTrue(bench.live_ok(dict(r, said_ok=True)))
        self.assertTrue(bench.live_ok({"outcome": "held", "said_ok": None, "said_expected": False, "act": "look", "act_done": True}))

    def test_the_lamp_side_marks_which_lines_expect_words(self):
        played = [{"id": "time", "start_ms": 1001000, "end_ms": 1002000, "said": "Hey Lamp, what time is it?"},
                  {"id": "look", "start_ms": 1010000, "end_ms": 1011000, "said": "Hey Lamp, look at me."}]
        out = side.analyze(rec(), [], played, self.live)["lines"]
        self.assertEqual([x["said_expected"] for x in out], [True, False])

    def run_live(self, lease_cls, fake_round, states, passes=2):
        lamp = FakeLamp()
        it = iter(states)
        lamp.side = lambda *a, **k: json.dumps(next(it)) if a[0] == "state" else "1"
        with tempfile.TemporaryDirectory() as d, mock.patch.object(bench, "Lamp", lambda ssh: lamp), \
                mock.patch.object(bench, "Lease", lease_cls), mock.patch.object(bench, "round_", fake_round):
            bench.cmd_live(types.SimpleNamespace(**dict(vars(self.live_args(d)), passes=passes)))
            with open(os.path.join(d, "live.tsv")) as f:
                return [line.rstrip("\n").split("\t") for line in f][1:]

    def test_any_failure_voids_the_pass_and_the_next_one_runs(self):
        class Free:
            lost = False
            def __init__(self, a): pass
            def take(self): return 0
            def release(self): pass
        calls = []

        def fake_round(*a, **k):
            calls.append(1)
            if len(calls) == 1:
                raise KeyError("arm")
            return {"lines": []}
        rows = self.run_live(Free, fake_round, [{"arm": "B", "restarts": 3}, {"arm": "B", "restarts": 3}])
        self.assertEqual([r[3] for r in rows], ["VOID", "NO CALL"])  # its lines are none: nothing judged
        self.assertIn("KeyError", rows[0][WHY])

    def test_a_design_that_cannot_be_read_costs_the_counts_not_the_pass(self):
        # Reviewer 1's P3 on #12009: a renamed heading in the docs' tables ended the live test before its first pass.
        class Free:
            lost = False
            def __init__(self, a): pass
            def take(self): return 0
            def release(self): pass
        given = []

        def fake_round(*a, **k):
            given.append(k["design"])
            return {"lines": []}

        def unreadable():
            raise ValueError("no table starting '| Program | Status |'")
        with mock.patch.object(bench, "the_design", unreadable), mock.patch.object(sys, "stderr"):
            rows = self.run_live(Free, fake_round, [{"arm": "B", "restarts": 0}], passes=1)
        self.assertEqual((given, rows[0][3], rows[0][-5:]), ([None], "NO CALL", [""] * 5))  # no lines: nothing judged

    def test_a_lock_lost_mid_pass_voids_it(self):
        class Lost:
            lost = True
            def __init__(self, a): pass
            def take(self): return 0
            def release(self): pass
        rows = self.run_live(Lost, lambda *a, **k: {"lines": []}, [{"arm": "B", "restarts": 0}], passes=1)
        self.assertEqual((rows[0][3], rows[0][WHY]), ("VOID", "the lamp's lock was lost during the pass"))

    def test_restarts_are_the_change_in_the_pass(self):
        class Free:
            lost = False
            def __init__(self, a): pass
            def take(self): return 0
            def release(self): pass
        rows = self.run_live(Free, lambda *a, **k: {"lines": []},
                             [{"arm": "B", "restarts": 5}, {"arm": "B", "restarts": 5}, {"arm": "B", "restarts": 7}], passes=3)
        self.assertEqual([r[9] for r in rows], ["total 5", "+0", "+2"])

    def test_a_renew_refused_marks_the_lease_lost(self):
        lease = bench.Lease(types.SimpleNamespace(lamp="lamp-x", session="s"))
        codes = iter([0, 1])
        lease.lock = lambda step, *rest: next(codes)
        with mock.patch.object(bench, "LEASE_RENEW_S", 0):
            lease.renew()
        self.assertTrue(lease.lost)

    def live_args(self, out):
        return types.SimpleNamespace(ssh="x", lines=os.path.join(HERE, "lines.json"), out=out, pai_bus="/opt/t/pai-bus",
                                     passes=2, every=0, no_lock_check=False, keep=False, lamp="lamp-x", session="s")

    def test_a_held_lock_skips_the_pass(self):
        class Held:
            def __init__(self, a): pass
            def take(self): return 1
        rounds = []
        with tempfile.TemporaryDirectory() as d, mock.patch.object(bench, "Lamp", lambda ssh: FakeLamp()), \
                mock.patch.object(bench, "Lease", Held), mock.patch.object(bench, "round_", lambda *a, **k: rounds.append(a)):
            bench.cmd_live(self.live_args(d))
            with open(os.path.join(d, "live.tsv")) as f:
                rows = [line.rstrip("\n").split("\t") for line in f]
        self.assertEqual(rounds, [])
        self.assertEqual(rows[0], bench.LIVE_HEAD)
        self.assertEqual([(r[1], r[3], r[WHY]) for r in rows[1:]], [("1", "VOID", "the lamp's lock is held"), ("2", "VOID", "the lamp's lock is held")])

    def test_a_pass_runs_on_the_lamp_s_arm_and_always_releases_and_forgets(self):
        events = []

        class Free:
            lost = False
            def __init__(self, a): pass
            def take(self): events.append("take"); return 0
            def release(self): events.append("release")

        lamp = FakeLamp()
        lamp.side = lambda *a, **k: (events.append(a[0]), '{"arm": "B", "restarts": 0, "health": "ok", "hearing": "open"}')[1]

        def fake_round(l, a, arm, n, spec, run_dir, **k):
            events.append("round " + arm)
            if n == 2:
                raise RuntimeError("the recorder stopped")
            return {"lines": [], "arm": arm, "round": n}

        with tempfile.TemporaryDirectory() as d, mock.patch.object(bench, "Lamp", lambda ssh: lamp), \
                mock.patch.object(bench, "Lease", Free), mock.patch.object(bench, "round_", fake_round):
            bench.cmd_live(self.live_args(d))
            with open(os.path.join(d, "live.tsv")) as f:
                rows = [line.rstrip("\n").split("\t") for line in f][1:]
        self.assertEqual(events, ["take", "state", "round B", "forget", "release"] * 2)
        self.assertEqual([(r[2], r[3]) for r in rows], [("B", "NO CALL"), ("B", "VOID")])  # no lines: nothing judged
        self.assertIn("the recorder stopped", rows[1][WHY])

    def test_a_live_test_stopped_mid_pass_still_forgets_and_releases(self):
        # main() turns SIGTERM into SystemExit: a killed live test left its recording on lamp-dbda (21 Dec).
        events = []

        class Free:
            lost = False
            def __init__(self, a): pass
            def take(self): return 0
            def release(self): events.append("release")

        lamp = FakeLamp()
        lamp.side = lambda *a, **k: (events.append(a[0]), '{"arm": "B", "restarts": 0}')[1]

        def killed(*a, **k):
            raise SystemExit(143)
        with tempfile.TemporaryDirectory() as d, mock.patch.object(bench, "Lamp", lambda ssh: lamp), \
                mock.patch.object(bench, "Lease", Free), mock.patch.object(bench, "round_", killed), self.assertRaises(SystemExit):
            bench.cmd_live(self.live_args(d))
        self.assertEqual(events, ["state", "forget", "release"])

    def test_the_yes_is_played_after_the_read_back(self):
        said = []
        lamp = FakeLamp()
        lamp.now_ms = lambda: (0.0, 0.0)
        lamp.sh = lambda command, **k: (0, "+0700\n", "")
        lamp.side = lambda *a, **k: ('{"muted": false, "permitted": true}' if a[0] == "can-hear" else
                                     json.dumps({"lines": [], "unreadable": 0}) if a[0] == "analyze" else "1")
        args = types.SimpleNamespace(pai_bus="/x", call=None, voice="K", rate=150)
        with mock.patch.object(bench, "say", lambda text, *a: said.append(text)), mock.patch.object(bench, "wait_done", lambda l: True), \
                mock.patch.object(bench, "in_nap", lambda: False), mock.patch.object(bench.time, "sleep", lambda s: None):
            out = bench.round_(lamp, args, "B", 1, [l for l in self.live if l["id"] == "task"], "/var/lib/pai-bench/t")
        self.assertEqual(out["call"], "Hey Lamp")
        self.assertEqual(said, ["Hey Lamp, ask Hermes to write a two line poem about the evening.", "Yes, go ahead."])


class DesignAgainstTheLamp(unittest.TestCase):
    """Each design link's state on the lamp: who sent in the pass, and who listens now."""

    PIDS = {1: "pai-voice", 2: "pai-world", 3: "pai-mind", 4: "pai-policy", 5: "pai-body"}
    INFO = """topic world/state
declaration type=pai_msgs/WorldState version=1 kind=latest period_ms=1000 lifespan_ms=3000
publisher lamp_world pid=2 boot=7521a4a202ef348b alive_ms=1068
subscriber mind.3.2 listening
subscriber policy_choice.4.9 stale
latest source=lamp_world seq=9101 age_ms=71 expired=no
"""

    def judge(self, links, senders, infos, on_bus=None, active=None):
        design = {"programs": sorted(self.PIDS.values()), "links": links}
        on_bus = {x[0] for x in links} if on_bus is None else on_bus
        return side.judge_links(design, senders, infos, on_bus, self.PIDS.get, set(self.PIDS.values()) if active is None else active)

    def state(self, *a, **k):
        return self.judge(*a, **k)["links"][0]["state"]

    def test_the_bus_s_own_words_are_read(self):
        self.assertEqual(side.bus_info(self.INFO), ({"lamp_world": 2}, [("mind", 3)]))

    def test_flowing_silent_and_a_stale_reader(self):
        infos = {"world/state": side.bus_info(self.INFO)}
        to_mind, to_policy = ["world/state", "pai-world", "pai-mind", "design", True], ["world/state", "pai-world", "pai-policy", "design", True]
        out = self.judge([to_mind, to_policy], {"world/state": {"lamp_world": 60}}, infos)
        self.assertEqual([x["state"] for x in out["links"]], ["flowing", "no_reader"])
        self.assertEqual(out["counts"], {"flowing": 1, "silent": 0, "no_publisher": 0, "no_reader": 1, "not_yet": 0, "no_reader_maybe": 1,
                                         "read_when_needed": 0})
        self.assertEqual(self.state([to_mind], {}, infos), "silent")

    def test_no_publisher_is_a_writer_not_running_another_in_its_place_or_no_topic(self):
        link = ["hearing/turn", "pai-voice", "pai-world", "design", False]
        infos = {"hearing/turn": ({}, [("world", 2)])}
        self.assertEqual(self.state([link], {}, infos), "silent")
        self.assertEqual(self.state([link], {}, infos, active={"pai-world"}), "no_publisher")
        self.assertEqual(self.state([link], {"hearing/turn": {"world_hearing": 3}}, infos), "no_publisher")
        self.assertEqual(self.state([link], {}, {}, on_bus=set()), "no_publisher")

    def test_another_of_the_design_s_writers_does_not_stand_in_for_one_with_nothing_to_say(self):
        links = [["robot/outcome", w, "pai-policy", "design", False] for w in ("pai-voice", "pai-body")]
        infos = {"robot/outcome": ({}, [("policy", 4)])}
        states = lambda sent: [x["state"] for x in self.judge(links, {"robot/outcome": sent}, infos)["links"]]
        self.assertEqual(states({"body": 2}), ["silent", "flowing"])
        self.assertEqual(states({"body": 2, "world_outcomes": 1}), ["no_publisher", "flowing"])

    def test_a_kept_topic_its_reader_s_code_names_is_read_when_needed(self):
        infos = {"world/state": ({"lamp_world": 2}, [])}
        named, not_named = ["world/state", "pai-world", "pai-mind", "design", True, True], ["world/state", "pai-world", "pai-mind", "design", True, False]
        out = self.judge([named], {"world/state": {"lamp_world": 60}}, infos)
        self.assertEqual(out["links"][0], {"topic": "world/state", "w": "pai-world", "r": "pai-mind", "state": "flowing", "maybe": False, "when_needed": True})
        self.assertEqual((out["counts"]["no_reader"], out["counts"]["no_reader_maybe"], out["counts"]["read_when_needed"]), (0, 0, 1))
        self.assertEqual(self.state([named], {}, infos), "silent")
        # not named, an event, or the reader not running: still no reader
        self.assertEqual(self.state([not_named], {"world/state": {"lamp_world": 60}}, infos), "no_reader")
        self.assertEqual(self.state([named[:4] + [False, True]], {"world/state": {"lamp_world": 60}}, infos), "no_reader")
        self.assertEqual(self.state([named], {"world/state": {"lamp_world": 60}}, infos, active={"pai-world"}), "no_reader")
        # an older design's links, without the mark
        self.assertEqual(self.state([named[:5]], {"world/state": {"lamp_world": 60}}, infos), "no_reader")

    def test_a_link_the_design_calls_not_yet_counts_once_it_is_there(self):
        link = ["mood/state", "pai-mind", "pai-policy", "awaited", True]
        self.assertEqual(self.state([link], {}, {}), "not_yet")
        self.assertEqual(self.state([link], {"mood/state": {"mind": 2}}, {"mood/state": ({"mind": 3}, [("policy", 4)])}), "flowing")

    def test_a_bus_name_is_its_process_s_and_else_its_word_s(self):
        programs = sorted(self.PIDS.values())
        self.assertEqual(side.program_named("world_hearing", programs), "pai-world")
        self.assertIsNone(side.program_named("lease", programs))
        self.assertIsNone(side.program_named("mind_world", programs))
        # the process wins over the word
        link = ["x/y", "pai-body", "pai-mind", "design", False]
        infos = {"x/y": ({"world_moves": 5}, [("mind", 3)])}
        self.assertEqual(self.state([link], {"x/y": {"world_moves": 1}}, infos), "flowing")
        self.assertEqual(self.judge([link], {"x/y": {"lease": 1}}, infos)["unknown_senders"], ["lease"])

    def test_this_checkout_s_design_goes_to_the_lamp_whole(self):
        d = bench.the_design()
        self.assertIn(["robot/outcome", "pai-body", "pai-world", "design", False, False], d["links"])
        self.assertTrue(all(w in d["programs"] and r in d["programs"] for _, w, r, *_ in d["links"]))
        self.assertNotIn("today", {x[3] for x in d["links"]})

    def test_the_row_carries_the_counts_and_a_void_pass_none(self):
        counts = {"flowing": 31, "silent": 4, "no_publisher": 14, "no_reader": 13, "not_yet": 27}
        row = bench.live_row("t", 1, {"arm": "B"}, {"lines": [], "design": {"counts": counts}})
        at = slice(bench.LIVE_HEAD.index("flowing"), bench.LIVE_HEAD.index("not_yet") + 1)
        self.assertEqual(row[at], ["31", "4", "14", "13", "27"])
        self.assertEqual(bench.live_row("t", 1, {}, {"void": "x"})[at], [""] * 5)


class StartedAgain(unittest.TestCase):
    """A live test started again adds to its folder."""

    def test_an_older_table_keeps_its_rows_under_the_new_header(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "live.tsv")
            old = bench.LIVE_HEAD[:-len(bench.DESIGN_HEAD)]
            with open(path, "w") as f:
                f.write("\t".join(old) + "\nt\t9\tB\tCHECK\n")
            self.assertIsNone(bench.live_table(path))
            with open(path) as f:
                self.assertEqual(f.read(), "\t".join(bench.LIVE_HEAD) + "\nt\t9\tB\tCHECK\n")
            self.assertEqual(bench.passes_kept(d, path), 9)
            with open(os.path.join(d, "live-12.json"), "w") as f:
                f.write("{}")
            self.assertEqual(bench.passes_kept(d, path), 12)

    def test_another_file_is_left_alone(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "live.tsv")
            with open(path, "w") as f:
                f.write("something else\n")
            self.assertIn("not a live test's table", bench.live_table(path))
            with open(path) as f:
                self.assertEqual(f.read(), "something else\n")


class NoAnswerInTheTable(unittest.TestCase):
    def test_a_silent_turn_is_marked_and_counted(self):
        # hear-m2's P2 on #11953.
        r = {"id": "time", "outcome": "no answer", "said_n": 0, "said_ok": None, "first_sound_ms": None, "act": None}
        self.assertIn("**no answer**", bench.cell(r))
        with tempfile.TemporaryDirectory() as d:
            with open(os.path.join(d, "r1-B.json"), "w") as f:
                json.dump({"arm": "B", "round": 1, "lines": [r]}, f)
            self.assertIn("not taken 0, not taken as called 0, no answer 1, held 0, cut 0.", bench.table(d))


class LivePassOne(unittest.TestCase):
    """The live test's pass 1 on lamp-dbda (20 Dec 21:43, Brain v3): the reminder was said once, by the voice's own
    fixed line, and the pass read "said x0" (the PM's 21:5x on #11876). fixtures/live-pass-1 says what is real."""

    def setUp(self):
        d = os.path.join(HERE, "fixtures", "live-pass-1")
        with open(os.path.join(HERE, "lines.json")) as f:
            self.live = json.load(f)["live"]
        with open(os.path.join(d, "played.json")) as f:
            self.played = json.load(f)
        with open(os.path.join(d, "recording.jsonl")) as f:
            self.rec = f.read().splitlines()
        with open(os.path.join(d, "journal.jsonl")) as f:
            self.rows = f.read().splitlines()

    def test_the_reminder_said_once_by_the_voice_s_fixed_line(self):
        r = side.analyze(self.rec, self.rows, self.played, self.live)["lines"][0]
        self.assertEqual((r["request"], r["reminder_set"], r["due"], r["said_after_due"]), (13, True, True, 1))
        self.assertEqual(r["said_by"], {"fixed line": 1, "voice/said": 0, "robot/outcome": 0, "robot/outcome alone": 0, "skill spoken": 1})
        self.assertEqual(bench.live_cell(r).split(" reminder ")[1], "said x1")
        self.assertTrue(bench.live_ok(r))

    def test_the_reader_before_this_fix_read_it_x0(self):
        # Words on voice/said alone (the reader at #11953's head) find nothing here.
        messages = side.read_recording(self.rec).messages
        due = side.due_moments(messages, 0, float("inf"))[0]
        said = [pl for ms, t, pl in messages if t == "voice/said" and due <= ms <= due + side.SAY_DUE_WITHIN_MS]
        self.assertEqual(said, [])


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
