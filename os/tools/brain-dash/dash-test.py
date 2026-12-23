#!/usr/bin/env python3
"""Tests for the dashboard's parts that run without a lamp: the Turns rows (turns.py), the Brain view
(boxes.py), the Programs view (programs.py), the journal rules (journal_filter.py), the lamp side's field lists (lamp_loop.py), how the lamp is reached (serve.py), and that
no word can reach the page.

    python3 -B -I dash-test.py
"""
import http.client
import os
import re
import sys
import json
import tempfile
import threading
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import boxes  # noqa: E402
import programs as progview  # noqa: E402
import journal_filter  # noqa: E402
import lamp_loop  # noqa: E402
import serve  # noqa: E402
import stream  # noqa: E402
import debug  # noqa: E402
import turns  # noqa: E402

T0 = 1_766_300_000_000        # a lamp time, in ms
# What a string on the page may look like: an id, a code, a name, an act. No spaces: a sentence can't pass.
SAFE = re.compile(r"^[A-Za-z0-9_.:@/-]{0,64}$")


def strings(value):
    if isinstance(value, str):
        yield value
    elif isinstance(value, dict):
        for k, v in value.items():
            yield k
            yield from strings(v)
    elif isinstance(value, (list, tuple)):
        for v in value:
            yield from strings(v)


def a_called_line(t):
    """A line said to the lamp by its name, which the mind answers, nods to, and is cut in on."""
    t.journal({"k": "woke", "at": T0 + 300, "score": 0.91})
    t.field("name/heard", T0 + 320, {"score": 0.874})
    t.field("hearing/line", T0, {"line": "v-7", "final": False, "called": {"open": False, "why": None}, "start_us": 1})
    t.field("hearing/line", T0 + 400, {"line": "v-7", "final": False, "called": {"open": True, "why": "name"}})
    t.field("hearing/line", T0 + 2000, {"line": "v-7", "final": True, "called": {"open": True, "why": "name"}})
    t.journal({"k": "heard", "at": T0 + 2100, "request": 41, "words": 6, "last_ms": 80})
    t.journal({"k": "verdict", "at": T0 + 2110, "request": 41, "played": True, "reason": "hey_lamp"})
    # the mind names the line by its own id, h-3: it came 2150 ms after the line began
    t.journal({"k": "mline", "at": T0 + 2150 + 2600, "line": "h-3", "ended": "cut", "first_ms": 700, "end_ms": 2600, "acts": 1})
    t.field("mind/decision", T0 + 2900, {"id": "d-3", "cause": "line", "cause_id": "h-3",
                                         "acts": [{"actor": "body", "verb": "move", "setting": "nod"}], "said": True})
    t.field("robot/outcome", T0 + 3300, {"ask": "d-3-1", "cause": "d-3", "who": "body", "what": "move.nod", "outcome": "did", "took_ms": 380})
    t.field("robot/outcome", T0 + 4700, {"ask": "d-3-say", "cause": "d-3", "who": "voice", "what": "say", "outcome": "cut", "by": "person"})
    t.journal({"k": "first", "at": T0 + 2900, "request": 41, "ms": 640, "fixed": False})


class TurnRows(unittest.TestCase):
    def test_a_called_line_has_every_column(self):
        t = turns.Turns()
        a_called_line(t)
        rows = t.snapshot(T0 + 5000)["lines"]
        self.assertEqual(len(rows), 1)
        r = rows[0]
        self.assertEqual(r["at"], T0)
        self.assertEqual(r["wake"], 0.91)                   # the highest score near the line, bus or journal
        self.assertEqual(r["call"], "name")
        self.assertEqual(r["mind"]["said"], True)
        self.assertEqual(r["mind"]["join"], "time")         # h-3 is not v-7: joined by time, and it says so
        self.assertEqual(r["first"], {"ms": 640, "from": "voice", "fixed": False})
        self.assertEqual([(a["what"], a["outcome"]) for a in r["acts"]], [("move.nod", "done"), ("say", "cut")])
        self.assertTrue(r["cut"])
        self.assertEqual(r["cut_why"], "person")              # the voice's outcome names who cut it

    def test_the_mind_by_id_when_the_ids_carry_over(self):
        t = turns.Turns()
        t.field("hearing/line", T0, {"line": "v-9", "final": True, "called": {"open": True, "why": "window"}})
        t.field("mind/decision", T0 + 900, {"id": "d-9", "cause": "line", "cause_id": "v-9", "acts": [], "said": False, "quiet": "model_empty"})
        r = t.snapshot()["lines"][0]
        self.assertEqual(r["call"], "window")
        self.assertEqual(r["mind"], {"id": "d-9", "said": False, "quiet": "model_empty", "join": "id"})
        self.assertEqual(r["join"], "id")

    def test_a_line_not_said_to_the_lamp(self):
        t = turns.Turns()
        t.field("hearing/line", T0, {"line": "v-1", "final": True, "called": {"open": False, "why": None}})
        t.journal({"k": "heard", "at": T0 + 100, "request": 5, "words": 3, "last_ms": 50})
        t.journal({"k": "verdict", "at": T0 + 120, "request": 5, "played": False, "reason": "not_called"})
        r = t.snapshot()["lines"][0]
        self.assertEqual(r["call"], "none")
        self.assertEqual(r["mind"], {"held": "not_called"})
        self.assertIsNone(r["wake"])
        self.assertEqual(r["acts"], [])
        self.assertIsNone(r["cut"])

    def test_called_by_the_words(self):
        t = turns.Turns()
        t.field("hearing/line", T0, {"line": "v-2", "final": True, "called": {"open": False}})
        t.journal({"k": "heard", "at": T0 + 100, "request": 6, "words": 4, "last_ms": 50})
        t.journal({"k": "verdict", "at": T0 + 120, "request": 6, "played": True, "reason": "text_called"})
        self.assertEqual(t.snapshot()["lines"][0]["call"], "words")

    def test_a_line_still_being_said(self):
        t = turns.Turns()
        t.field("hearing/line", T0, {"line": "v-3", "final": False, "called": {"open": False}})
        r = t.snapshot()["lines"][0]
        self.assertFalse(r["final"])
        self.assertIsNone(r["call"])                        # not "none" until the line is over

    def test_newest_first_and_bounded(self):
        t = turns.Turns()
        for n in range(turns.KEEP_LINES + 5):
            t.field("hearing/line", T0 + n * 1000, {"line": "v-%d" % n, "final": True, "called": {"open": False}})
        rows = t.snapshot()["lines"]
        self.assertEqual(len(rows), turns.KEEP_LINES)
        self.assertEqual(rows[0]["line"], "v-%d" % (turns.KEEP_LINES + 4))
        self.assertEqual([r["at"] for r in rows], sorted((r["at"] for r in rows), reverse=True))

    def test_a_re_read_adds_nothing(self):
        t = turns.Turns()
        a_called_line(t)
        a_called_line(t)                                    # a new session reads the last 15 minutes again
        r = t.snapshot()["lines"][0]
        self.assertEqual(len(r["acts"]), 2)


class OwnStarts(unittest.TestCase):
    def test_an_own_start_waits_then_goes_and_acts(self):
        t = turns.Turns()
        t.kept({"impulses": {"impulses": [{"id": "i-4", "skill": "stretch", "kind": "own"}]}})
        t.field("policy/decisions", T0, {"impulse": "i-4", "verdict": "wait", "why": "someone_speaking", "to": "skill"})
        t.field("policy/decisions", T0 + 1000, {"impulse": "i-4", "verdict": "wait", "why": "someone_speaking", "to": "skill"})
        t.field("policy/decisions", T0 + 9000, {"impulse": "i-4", "verdict": "go", "why": "open", "to": "skill"})
        t.field("robot/outcome", T0 + 12000, {"ask": "s-4", "cause": "i-4", "who": "skills", "what": "stretch", "outcome": "dropped", "by": "person"})
        own = t.snapshot()["own"]
        self.assertEqual(len(own), 1)
        o = own[0]
        self.assertEqual((o["skill"], o["kind"], o["from"]), ("stretch", "own", "skills"))
        self.assertEqual((o["verdict"], o["went_at"], o["verdicts"]), ("go", T0 + 9000, 2))   # a repeated wait is one
        self.assertEqual([(a["what"], a["outcome"]) for a in o["acts"]], [("stretch", "refused")])

    def test_a_moment_the_mind_words(self):
        t = turns.Turns()
        t.kept({"mood_impulses": {"impulses": [{"id": "i-5", "skill": "company", "kind": "own"}]}})
        t.field("policy/decisions", T0, {"impulse": "i-5", "verdict": "go", "why": "open", "to": "mind"})
        t.field("mind/decision", T0 + 800, {"id": "d-5", "cause": "moment", "cause_id": "i-5", "acts": [], "said": True})
        t.field("robot/outcome", T0 + 2500, {"ask": "d-5-say", "cause": "d-5", "who": "voice", "what": "say", "outcome": "did"})
        o = t.snapshot()["own"][0]
        self.assertEqual(o["from"], "mood")
        self.assertEqual(o["mind"], {"id": "d-5", "said": True, "quiet": None})
        self.assertEqual([a["outcome"] for a in o["acts"]], ["done"])


class NoWords(unittest.TestCase):
    def test_every_string_on_the_turns_page_is_an_id_or_a_code(self):
        t = turns.Turns()
        a_called_line(t)
        t.kept({"impulses": {"impulses": [{"id": "i-4", "skill": "stretch", "kind": "own"}]}})
        t.field("policy/decisions", T0, {"impulse": "i-4", "verdict": "go", "why": "open", "to": "skill"})
        for s in strings(t.snapshot(T0)):
            self.assertRegex(s, SAFE)

    def test_the_lamp_side_never_reads_who_or_words(self):
        for topic, rules in lamp_loop.FIELDS.items():
            for key in rules:
                self.assertNotIn(key, ("words", "text", "line_text", "said_text"), topic)
        # hearing/line's `who` is a person's slot: never read. robot/outcome's `who` is the actor, a closed list.
        self.assertNotIn("who", lamp_loop.FIELDS["hearing/line"])
        self.assertIsNone(lamp_loop.FIELDS["robot/outcome"]["who"]("someone"))
        # world/events' `ref` is a face's track for a face's change: the kind goes, the track stays.
        came = lamp_loop.allowed(lamp_loop.FIELDS["world/events"], '{"kind": "face_came", "at_us": 5, "ref": "f1"}')
        self.assertEqual(came, {"kind": "face_came", "at_us": 5})
        # every kind pai-world says is one the page can show: a kind left out here is dropped without a word.
        src = open(os.path.join(HERE, "../../crates/msgs/src/brain_world.rs"), encoding="utf-8").read()
        kinds = re.search(r"pub enum WorldEventKind \{(.*?)\n\}", src, re.S).group(1)
        kinds = {re.sub(r"(?<!^)([A-Z])", r"_\1", k).lower() for k in re.findall(r"^    ([A-Z]\w+),", kinds, re.M)}
        self.assertIn("face_came", kinds)
        self.assertEqual(kinds - set(lamp_loop.WORLD_EVENTS), set())
        self.assertNotIn("mind/thread", lamp_loop.FIELDS)
        for name in ("hearing/line", "name/heard", "mind/decision", "robot/outcome", "policy/decisions"):
            self.assertIn(name, lamp_loop.FIELDS)
        self.assertIn("mood/impulses", lamp_loop.STATUS_TOPICS)
        self.assertIsNone(lamp_loop._id("a sentence with words"))

    def test_a_journal_line_gives_codes_and_numbers_never_its_text(self):
        r = journal_filter.reduce
        self.assertIsNone(r("1766300000.5 pai-voice: the person said: turn on the light please"))
        v = r("1766300000.5 pai-voice: request 41: its answer is held back: something nobody wrote a rule for")
        self.assertEqual((v["played"], v["reason"]), (False, "other"))
        for ev in (v, r("1766300000.5 pai-name: heard its name: score=0.874")):
            for s in strings(ev):
                self.assertRegex(s, SAFE)


class StreamView(unittest.TestCase):
    """The Stream view: the stream's steps from pai-thought's and pai-choice's journals, cut to codes on the
    lamp, joined to robot/outcome by the action's id, and the stream's state from mood/state."""

    LINES = ["1766300000.1 lamp pai-thought[9]: pai-thought: step e8-43: change, 2 actions, 573 ms",
             "1766300000.2 lamp pai-choice[8]: pai-choice: thought/step e8-43: talk passed over (not_for_lamp)",
             "1766300000.3 lamp pai-choice[8]: pai-choice: thought/step e8-43-1: refused (not_runnable)",
             "1766300001.0 lamp pai-thought[9]: pai-thought: step e8-44: cut by a new moment",
             "1766300002.0 lamp pai-thought[9]: pai-thought: step e8-45: failed: status 400: the relay's reason",
             "1766300003.0 lamp pai-thought[9]: pai-thought: step e8-46: refused: the answer said she is in Paris"]

    def a_stream(self):
        s = stream.Stream()
        for line in self.LINES:
            s.journal(journal_filter.reduce(line))
        s.field("robot/outcome", 1766300000400, {"ask": "e8-43-0", "who": "body", "what": "lean", "outcome": "did",
                                                 "took_ms": 700})
        s.field("mood/state", 1766300000500, {"asleep": False, "needs": {"company": 0.4, "rest": 0.2,
                                                                          "curiosity": 0.7}})
        return s

    def test_each_step_ends_as_its_journal_says_and_each_action_has_its_outcome(self):
        snap = self.a_stream().snapshot(1766300004000)
        by = {r["id"]: r for r in snap["steps"]}
        self.assertEqual([r["id"] for r in snap["steps"]], ["e8-46", "e8-45", "e8-44", "e8-43"])
        self.assertEqual((by["e8-43"]["end"], by["e8-43"]["cause"], by["e8-43"]["ms"], by["e8-43"]["count"]),
                         ("done", "change", 573, 2))
        self.assertEqual((by["e8-44"]["end"], by["e8-44"]["why"]), ("cut", "new_moment"))
        self.assertEqual((by["e8-45"]["end"], by["e8-45"]["why"]), ("failed", "status_400"))
        acts = by["e8-43"]["acts"]
        self.assertEqual((acts[0]["kind"], acts[0]["what"], acts[0]["outcome"]["outcome"]), ("body", "lean", "did"))
        self.assertEqual(acts[1]["choice"], {"how": "refused", "code": "not_runnable"})
        self.assertEqual(by["e8-43"]["said"]["talk"], {"how": "passed_over", "code": "not_for_lamp"})
        self.assertEqual(snap["last_30_min"]["cut"], 1)
        self.assertEqual(snap["state"]["asleep"], False)
        self.assertEqual(snap["state"]["needs"]["curiosity"], 0.7)

    def test_an_outcome_before_its_step_is_joined_once_the_step_comes(self):
        s = stream.Stream()
        s.field("robot/outcome", 1766300000400, {"ask": "e8-50-0", "who": "light", "what": "warm", "outcome": "dropped",
                                                 "why": "outranked"})
        s.journal(journal_filter.reduce("1766300000.5 lamp pai-thought[9]: pai-thought: step e8-50: clock, 1 actions, 800 ms"))
        act = s.snapshot(1766300001000)["steps"][0]["acts"][0]
        self.assertEqual((act["kind"], act["outcome"]["outcome"], act["outcome"]["why"]), ("light", "dropped", "outranked"))

    def test_a_refused_steps_reason_never_leaves_the_lamp(self):
        ev = journal_filter.reduce(self.LINES[-1])
        self.assertEqual((ev["k"], ev["how"], ev["why"]), ("tend", "refused", "other"))
        for line in self.LINES:
            for s in strings(journal_filter.reduce(line)):
                self.assertRegex(s, SAFE)
        for s in strings(self.a_stream().snapshot(1766300004000)):
            self.assertRegex(s, SAFE)

    def test_thirty_minutes_of_steps_count_whole_and_the_page_gets_the_newest(self):
        s = stream.Stream()
        start = 1766300000000
        for n in range(384):
            at = start + n * 4680       # 384 steps over 30 minutes, this morning's rate
            s.journal({"k": "tstep", "at": at, "id": "e8-%d" % n, "cause": "clock", "actions": 0, "ms": 800})
        snap = s.snapshot(start + 383 * 4680)
        self.assertEqual((snap["last_30_min"]["steps"], snap["last_30_min"]["done"]), (384, 384))
        self.assertEqual(len(snap["steps"]), stream.ROWS)
        self.assertEqual(snap["steps"][0]["id"], "e8-383")

    def test_a_state_no_longer_said_is_not_known(self):
        s = self.a_stream()
        self.assertEqual(s.snapshot(1766300000500 + 5000)["state"]["asleep"], False)
        late = s.snapshot(1766300000500 + 11000)["state"]
        self.assertEqual((late["asleep"], late["needs"]), (None, None))

    def test_the_streams_own_sleep_wins_and_leaves_the_lamp_with_only_its_two_fields(self):
        s = self.a_stream()
        s.field("thought/state", 1766300000600, {"asleep": True, "since_us": 123})
        self.assertEqual(s.snapshot(1766300000600 + 5000)["state"]["asleep"], True)
        self.assertEqual(s.snapshot(1766300000600 + 11000)["state"]["asleep"], None)
        kept = lamp_loop.allowed(lamp_loop.FIELDS["thought/state"], '{"asleep": true, "since_us": 9, "felt": "low"}')
        self.assertEqual(kept, {"asleep": True, "since_us": 9})
        self.assertNotIn("thought/mood", lamp_loop.FIELDS)

    def test_the_curious_panel_takes_only_the_lamps_own_words(self):
        step = json.dumps({"id": "s-7", "at_us": 1, "cause": "seen", "mood": "lively",
                           "answers": {"seeing": "a new mug on the desk", "listening": "someone said hello",
                                       "people": "one person typing", "habits": "coffee at ten", "thought": "x"},
                           "actions": [{"kind": "note", "what": "the mug is blue", "args": {}},
                                       {"kind": "talk", "what": "Is that a new mug?", "args": {}},
                                       {"kind": "talk", "what": "Hello to you too", "answers": "h-3", "args": {}},
                                       {"kind": "task", "what": "order more coffee", "args": {}},
                                       {"kind": "body", "what": "lean", "args": {}}]})
        kept = lamp_loop.allowed(lamp_loop.rules_for("thought/step", False), step)
        self.assertEqual(kept, {"id": "s-7", "answers": {"seeing": "a new mug on the desk"},
                                "actions": [{"kind": "note", "what": "the mug is blue"},
                                            {"kind": "talk", "what": "Is that a new mug?"}]})
        self.assertNotIn("thought/step", lamp_loop.FIELDS)
        self.assertIsNone(lamp_loop.Listener.skip_reason(None, "thought/step", "", None))
        lamp_loop.STAYS.add("thought/stepped")
        self.assertEqual(lamp_loop.Listener.skip_reason(None, "thought/stepped", "", None), "stays_on_the_lamp")
        lamp_loop.STAYS.discard("thought/stepped")
        self.assertEqual(lamp_loop.Listener.skip_reason(None, "mind/thread", "", None), "private")
        self.assertIsNone(lamp_loop._text("a" * 481))
        self.assertEqual(lamp_loop._text("two\nlines"), "two lines")

    def test_the_curious_panel_shows_what_it_noticed_asked_and_learned(self):
        s = stream.Stream()
        s.field("thought/step", 1000, {"id": "s-1", "answers": {"seeing": "a new mug"},
                                       "actions": [{"kind": "talk", "what": "Is that a new mug?"}]})
        s.field("thought/step", 2000, {"id": "s-2", "answers": {"seeing": "a new mug"},
                                       "actions": [{"kind": "note", "what": "the mug is blue"},
                                                   {"kind": "talk", "what": "I like blue."}]})
        snap = s.snapshot(3000)
        self.assertEqual([(c["kind"], c["text"]) for c in snap["curious"]],
                         [("said", "I like blue."), ("learned", "the mug is blue"),
                          ("asked", "Is that a new mug?"), ("noticed", "a new mug")])
        self.assertEqual(snap["curious_30_min"], {"noticed": 1, "asked": 1, "learned": 1, "said": 1})
        self.assertEqual(s.snapshot(3000 + stream.KEEP_MS + 2000)["curious_30_min"], {})
        forgot = lamp_loop.allowed(lamp_loop.rules_for("memory/forgot", False), '{"person": "p-2"}')
        self.assertEqual(forgot, {"forgot": True})
        self.assertEqual(lamp_loop.allowed(lamp_loop.rules_for("memory/forgot", False), "{}"), {"forgot": True})
        s.field("memory/forgot", 4000, forgot)
        self.assertEqual(s.snapshot(4000)["curious"], [])
        s.field("thought/step", 5000, {"id": "s-3", "answers": {"seeing": "a new mug"}})
        self.assertEqual([c["text"] for c in s.snapshot(5000)["curious"]], ["a new mug"])

    def test_the_curious_panel_is_never_saved(self):
        with tempfile.TemporaryDirectory() as d:
            hub = serve.Hub.__new__(serve.Hub)
            hub.cond, hub.saved_at = threading.Condition(), 0
            hub.snapshot = {"topics": [1], "stream": {"steps": [], "curious": [{"text": "the mug is blue"}]}}
            old = serve.STATE, serve.REPLAY
            serve.STATE, serve.REPLAY = d, None
            try:
                hub.save_last(force=True)
            finally:
                serve.STATE, serve.REPLAY = old
            with open(os.path.join(d, "last.json")) as f:
                saved = f.read()
            self.assertNotIn("mug", saved)
            self.assertIn("steps", saved)

    def test_mood_state_leaves_the_lamp_without_its_feeling(self):
        kept = lamp_loop.allowed(lamp_loop.FIELDS["mood/state"],
                                 '{"asleep": false, "felt": "glad", "needs": {"rest": 0.5}}')
        self.assertEqual(kept, {"asleep": False, "needs": {"rest": 0.5}})
        self.assertNotIn("thought/step", lamp_loop.FIELDS)


class MindJournal(unittest.TestCase):
    def test_a_line_with_the_models_rounds(self):
        ev = journal_filter.reduce("1766300000.5 pai-mind: line h-12: whole; first words 640 ms, the end 2100 ms "
                                   "after it came; 2 acts; model 1: asked at 40 ms, begun at 400 ms, done at 2000 ms; "
                                   "model 2: asked at 2010 ms, not begun, not done")
        self.assertEqual((ev["k"], ev["line"], ev["ended"], ev["first_ms"], ev["end_ms"], ev["acts"]),
                         ("mline", "h-12", "whole", 640, 2100, 2))
        self.assertEqual(ev["rounds"], [[40, 400, 2000], [2010, None, None]])

    def test_a_line_with_no_words(self):
        ev = journal_filter.reduce("1766300000.5 pai-mind: line h-13: no_words; first words none, the end 3 ms after it came; 0 acts")
        self.assertEqual((ev["ended"], ev["first_ms"], ev["rounds"]), ("no_words", None, []))

    def test_the_minds_own_format_is_what_the_rule_reads(self):
        """The mind's format string, read from its source, still has the parts the rule reads."""
        src = os.path.join(HERE, "..", "..", "crates", "mind", "src", "lib.rs")
        if not os.path.exists(src):
            self.skipTest("no mind crate beside this tool")
        with open(src) as f:
            text = f.read()
        self.assertIn('"pai-mind: line {}: {ended}; first words {}, the end {} ms after it came; {} acts{}"', text)
        self.assertIn('"; model {}: {}, {}, {}"', text)
        with open(os.path.join(HERE, "..", "..", "crates", "mind", "src", "bus_door.rs")) as f:
            self.assertIn('"pai-mind: decision {} for {}: said {}, quiet {}"', f.read())


class Reaching(unittest.TestCase):
    def test_lamp_locks_settings(self):
        argv = serve.ssh_argv("lamp-XXXX", env={})
        self.assertEqual(argv[0], "ssh")
        self.assertIn("BatchMode=yes", argv)
        self.assertEqual(argv[-1], "orangepi@lamp-XXXX.local")
        argv = serve.ssh_argv("lamp-XXXX", env={"PAI_SSH": "ssh -q", "PAI_SSH_OPTS": "-J gate", "PAI_USER": "pi"})
        self.assertEqual(argv, ["ssh", "-q", "-J", "gate", "pi@lamp-XXXX.local"])

    def test_a_whole_command(self):
        self.assertEqual(serve.ssh_argv("lamp-XXXX", "ssh -i key me@host"), ["ssh", "-i", "key", "me@host"])

    def test_the_host_never_reaches_a_page_or_a_log(self):
        serve.ssh_argv("lamp-XXXX", "ssh me@192.0.2.7")
        self.assertNotIn("192.0.2.7", serve.redact("ssh: connect to host 192.0.2.7 port 22: timed out"))

    def test_the_remote_command_leaves_the_voice_alone(self):
        serve.STAYS = ["a/b"]
        cmd = serve.remote_command()
        self.assertIn("sudo -n -u pai /usr/bin/python3 -u - --exclude voice/ --exclude mic2/ --stay a/b", cmd)

    def test_no_loop_without_the_stays_list(self):
        serve.STAYS = []
        with self.assertRaises(ValueError):
            serve.remote_command()

    def test_the_stays_list_is_pai_msgs_own_and_whole(self):
        """Read from this checkout's pai_msgs: every entry resolved to a topic (the crates' stay-home tests keep
        those names out of tool files, so this test checks shape and count, not names)."""
        lib = os.path.join(HERE, "..", "..", "crates", "msgs", "src", "lib.rs")
        if not os.path.exists(lib):
            self.skipTest("no pai_msgs beside this tool")
        stays = serve.stays_on_the_lamp()
        with open(lib) as f:
            block = re.search(r"pub const STAYS_ON_THE_LAMP: &\[&str\] = &\[(.*?)\];", f.read(), re.S).group(1)
        self.assertEqual(len(stays), len([e for e in block.split(",") if e.strip()]))
        for topic in stays:
            self.assertRegex(topic, r"^[a-z0-9_]+(/[a-z0-9_]+)+$")
        self.assertEqual(len(set(stays)), len(stays))


    def test_the_lock_decides(self):
        with tempfile.TemporaryDirectory() as d:
            lock = os.path.join(d, "lamp-lock.sh")
            old = serve.LOCK_SCRIPT
            serve.LOCK_SCRIPT = lock
            try:
                for rc, state in ((0, "free"), (1, "held"), (3, "unknown")):
                    with open(lock, "w") as f:
                        f.write("exit %d\n" % rc)
                    self.assertEqual(serve.lock_state("lamp-XXXX"), state)
            finally:
                serve.LOCK_SCRIPT = old


class Debugger(unittest.TestCase):
    def test_it_keeps_ten_minutes_in_memory_and_hands_out_only_what_is_newer(self):
        d = debug.Debug()
        t = 1766460000000
        d.wire([["thought/step", t, {"id": "s-1"}, 7], ["bad"], ["x/y", "late", {}]], t)
        d.journal({"k": "tstep", "at": t + 5, "id": "s-1", "ms": 700}, t + 5)
        d.journal({"k": "no time"}, t + 5)
        items, newest = d.since(0)
        self.assertEqual([json.loads(x)[0] for _, x in items], ["m", "j"])
        self.assertEqual(json.loads(items[0][1]), ["m", "thought/step", t, {"id": "s-1"}, 7])
        self.assertEqual(d.since(newest)[0], [])
        d.wire([["world/state", t + debug.WINDOW_MS + 10, {"people": []}, 8]], t + debug.WINDOW_MS + 10)
        self.assertEqual([json.loads(x)[1] for _, x in d.since(0)[0]], ["world/state"])
        d.wire([["memory/forgot", t + debug.WINDOW_MS + 20, {}, 9]], t + debug.WINDOW_MS + 20)
        self.assertEqual([json.loads(x)[1] for _, x in d.since(0)[0]], ["memory/forgot"])

    def test_the_thread_of_the_talk_is_never_read_even_in_debug(self):
        old = lamp_loop.DEBUG
        try:
            lamp_loop.DEBUG = True
            self.assertEqual(lamp_loop.Listener.skip_reason(None, "mind/thread", "", None), "private")
            lamp_loop.STAYS.add("thought/stepped")
            self.assertIsNone(lamp_loop.Listener.skip_reason(None, "thought/stepped", "", None))
        finally:
            lamp_loop.STAYS.discard("thought/stepped")
            lamp_loop.DEBUG = old

    def test_without_debug_the_lamp_only_topics_are_still_skipped_and_nothing_is_sent_whole(self):
        self.assertFalse(lamp_loop.DEBUG)
        self.assertEqual(lamp_loop.Listener.skip_reason(None, "mind/thread", "", None), "private")
        lamp_loop.STAYS.add("thought/stepped")
        self.assertEqual(lamp_loop.Listener.skip_reason(None, "thought/stepped", "", None), "stays_on_the_lamp")
        lamp_loop.STAYS.discard("thought/stepped")
        old = serve.STAYS, serve.DEBUG
        try:
            serve.STAYS, serve.DEBUG = ["a/b"], None
            self.assertNotIn("--debug", serve.remote_command())
            serve.DEBUG = debug.Debug()
            self.assertTrue(serve.remote_command().endswith(" --stay a/b --debug"))
        finally:
            serve.STAYS, serve.DEBUG = old

    def test_the_debug_page_is_served_only_with_debug(self):
        server = serve.Server(("127.0.0.1", 0), serve.Handler)
        serve.PORT = server.server_address[1]
        threading.Thread(target=server.serve_forever, daemon=True).start()
        old = serve.DEBUG
        try:
            for mode, code in ((None, 404), (debug.Debug(), 200)):
                serve.DEBUG = mode
                for path in ("/debug", "/debug/kept.json"):
                    c = http.client.HTTPConnection("127.0.0.1", serve.PORT, timeout=5)
                    c.request("GET", path, headers={"Host": "127.0.0.1:%d" % serve.PORT})
                    self.assertEqual(c.getresponse().status, code, (path, code))
                    c.close()
        finally:
            serve.DEBUG = old
            server.shutdown()
            server.server_close()


class Serving(unittest.TestCase):
    def test_only_the_loopback_names(self):
        server = serve.Server(("127.0.0.1", 0), serve.Handler)
        serve.PORT = server.server_address[1]
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            for host, code in (("127.0.0.1:%d" % serve.PORT, 404), ("localhost:%d" % serve.PORT, 404),
                               ("rebound.example:%d" % serve.PORT, 403), ("127.0.0.1:1", 403)):
                c = http.client.HTTPConnection("127.0.0.1", serve.PORT, timeout=5)
                c.request("GET", "/nothing", headers={"Host": host})
                self.assertEqual(c.getresponse().status, code, host)
                c.close()
        finally:
            server.shutdown()
            server.server_close()

    def test_the_turns_rows_are_never_saved(self):
        with tempfile.TemporaryDirectory() as d:
            hub = serve.Hub.__new__(serve.Hub)
            hub.cond, hub.saved_at = threading.Condition(), 0
            hub.snapshot = {"topics": [1], "turns": {"lines": [{"at": 1}]}}
            old = serve.STATE, serve.REPLAY
            serve.STATE, serve.REPLAY = d, None
            try:
                hub.save_last(force=True)
            finally:
                serve.STATE, serve.REPLAY = old
            with open(os.path.join(d, "last.json")) as f:
                self.assertNotIn("turns", f.read())


# A small design in the doc's own form: three boxes, a topic arrow, an ask arrow and one going back.
SMALL = """# x

## 2. How the parts work together

```mermaid
flowchart LR
    S["Senses: pai-eyes"] -->|features| W["The world: pai-world"]
    W -.->|asks| X["Actors: pai-body"]
    X -->|how it went| W
```
"""


def a_snapshot(links=(), asks=(), senders=None, programs=None):
    return {"links": [dict({"flag": "design", "rate": None, "age": None}, **l) for l in links],
            "asks": [dict({"flag": "design", "n": 0, "age": None}, **a) for a in asks],
            "topics": senders or {}, "programs": programs or {}}


class TheDiagram(unittest.TestCase):
    def test_the_boxes_and_arrows_are_the_designs_and_every_program_has_a_box(self):
        repo = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
        sys.path.insert(0, os.path.join(repo, "os", "tools", "brain-v3-design"))
        try:
            import brain_design
            programs = list(brain_design.design(repo)["programs"])
        finally:
            sys.path.pop(0)
        with open(os.path.join(repo, "os", "docs", "brain-v3.md")) as f:
            d = boxes.drawing(f.read(), programs)
        self.assertEqual(d["unplaced"], [], "a program of the design is in no box: place it in boxes.PLACED")
        held = {p for b in d["boxes"] for p in b["programs"]}
        self.assertTrue(set(programs) <= held)
        self.assertGreaterEqual(len(d["boxes"]), 5)
        self.assertTrue(any(e["dashed"] for e in d["edges"]) and any(not e["dashed"] for e in d["edges"]))
        self.assertTrue(all({e["from"], e["to"]} <= {b["id"] for b in d["boxes"]} for e in d["edges"]))

    def test_a_small_design_is_read_with_its_columns_and_its_arrow_back(self):
        d = boxes.drawing(SMALL, ["pai-eyes", "pai-world", "pai-body"], {}, [])
        self.assertEqual([(b["id"], b["title"], b["col"], b["programs"]) for b in d["boxes"]],
                         [("S", "Senses", 0, ["pai-eyes"]), ("W", "The world", 1, ["pai-world"]),
                          ("X", "Actors", 2, ["pai-body"])])
        self.assertEqual([(e["from"], e["to"], e["dashed"], e["back"]) for e in d["edges"]],
                         [("S", "W", False, False), ("W", "X", True, False), ("X", "W", False, True)])
        self.assertEqual(d["unplaced"], [])
        self.assertEqual(boxes.drawing(SMALL, ["pai-eyes", "pai-new"], {}, [])["unplaced"], ["pai-new"])

    def test_a_line_it_cannot_read_is_an_error_not_a_box_dropped(self):
        with self.assertRaises(ValueError):
            boxes.parse(SMALL.replace("-->|features|", "==>|features|"))
        with self.assertRaises(ValueError):
            boxes.parse("# no diagram here")


class LiveBoxes(unittest.TestCase):
    def setUp(self):
        self.d = boxes.drawing(SMALL, ["pai-eyes", "pai-world", "pai-body"], {}, [])

    def edge(self, live, a, b):
        return next(e for e in live["edges"] if (e["from"], e["to"]) == (a, b))

    def test_an_arrow_is_green_amber_or_red_by_its_names(self):
        links = [{"t": "faces", "w": "pai-eyes", "r": "pai-world", "state": "flowing", "rate": 9.5, "age": 80},
                 {"t": "room", "w": "pai-eyes", "r": "pai-world", "state": "silent"}]
        live = boxes.live(self.d, a_snapshot(links))
        self.assertEqual(self.edge(live, "S", "W")["colour"], "amber")
        self.assertEqual(self.edge(live, "S", "W")["rate"], 9.5)
        links[1]["state"] = "flowing"
        self.assertEqual(self.edge(boxes.live(self.d, a_snapshot(links)), "S", "W")["colour"], "green")
        for l in links:
            l["state"] = "nopub"
        self.assertEqual(self.edge(boxes.live(self.d, a_snapshot(links)), "S", "W")["colour"], "red")
        # an ask with a live server is good, one with none is not
        asks = [{"s": "act", "c": "pai-world", "p": "pai-body", "state": "idle"}]
        self.assertEqual(self.edge(boxes.live(self.d, a_snapshot(asks=asks)), "W", "X")["colour"], "green")
        asks[0]["state"] = "notserved"
        self.assertEqual(self.edge(boxes.live(self.d, a_snapshot(asks=asks)), "W", "X")["colour"], "red")

    def test_not_yet_and_not_listened_are_shown_and_never_judged(self):
        today = [{"t": "faces", "w": "pai-eyes", "r": "pai-world", "state": "flowing", "rate": 1.0},
                 {"t": "old", "w": "pai-eyes", "r": "pai-world", "state": "nopub", "flag": "today"}]
        e = self.edge(boxes.live(self.d, a_snapshot(today)), "S", "W")
        self.assertEqual((e["colour"], e["judged"]), ("green", 1), "today's way is listed, never judged")
        self.assertTrue(next(n for n in e["names"] if n["n"] == "old")["today"])
        links = [{"t": "faces", "w": "pai-eyes", "r": "pai-world", "state": "awaited"},
                 {"t": "hidden/x", "w": "pai-eyes", "r": "pai-world", "state": "nopub", "rate": 3.0, "age": 5}]
        e = self.edge(boxes.live(self.d, a_snapshot(links), private=["hidden/"]), "S", "W")
        self.assertEqual((e["colour"], e["judged"]), ("none", 0))
        self.assertEqual({n["n"]: (n["state"], n["rate"], n["age"]) for n in e["names"]},
                         {"faces": ("awaited", None, None), "hidden/x": ("unseen", None, None)})

    def test_a_box_lights_for_two_seconds_after_its_program_publishes(self):
        senders = {"faces": {"senders": {"pai-eyes": {"rate": 2.0, "age": 1500, "n": 9}}}}
        progs = {"pai-eyes": {"unit": "pai-eyes.service", "a": "active", "s": "running"}}
        live = boxes.live(self.d, a_snapshot(senders=senders, programs=progs))
        s = next(b for b in live["boxes"] if b["id"] == "S")
        self.assertTrue(s["lit"])
        self.assertEqual(s["chips"][0]["run"], "running")
        senders["faces"]["senders"]["pai-eyes"]["age"] = 2500
        s = next(b for b in boxes.live(self.d, a_snapshot(senders=senders))["boxes"] if b["id"] == "S")
        self.assertFalse(s["lit"])
        self.assertEqual(s["chips"][0]["run"], "not on this lamp")

    def test_a_box_lists_what_goes_in_and_out_and_nothing_a_message_says(self):
        links = [{"t": "faces", "w": "pai-eyes", "r": "pai-world", "state": "flowing", "rate": 2.0, "age": 40,
                  "why": "a sentence that must not reach the page"}]
        live = boxes.live(self.d, a_snapshot(links))
        w = next(b for b in live["boxes"] if b["id"] == "W")
        self.assertEqual([(x["n"], x["from"], x["box"], x["rate"]) for x in w["in"]], [("faces", "pai-eyes", "Senses", 2.0)])
        self.assertEqual(next(b for b in live["boxes"] if b["id"] == "S")["out"][0]["to"], "pai-world")
        # two readers in one box: one line in, the sender's
        two = links + [dict(links[0], r="pai-other", state="silent", rate=None, age=None)]
        d = boxes.drawing(SMALL.replace('"The world: pai-world"', '"The world: pai-world, pai-other"'),
                          ["pai-eyes", "pai-world", "pai-other", "pai-body"], {}, [])
        w = next(b for b in boxes.live(d, a_snapshot(two))["boxes"] if b["id"] == "W")
        self.assertEqual([(x["n"], x["from"], x["state"], x["rate"], x["age"]) for x in w["in"]],
                         [("faces", "pai-eyes", "flowing", 2.0, 40)])
        words = [s for s in strings(live) if not SAFE.match(s)]
        # the design's own words (box titles, arrow labels) are the only strings with spaces
        allowed = {b["title"] for b in self.d["boxes"]} | {b["detail"] for b in self.d["boxes"]} | \
                  {e["words"] for e in self.d["edges"]} | {"not on this lamp", "not running"}
        self.assertEqual([s for s in words if s not in allowed], [])


def a_design():
    """Three programs: eyes send faces to the world, the world sends its state to the body, and the body's
    outcome goes back to the world (a loop); the world also asks memory."""
    link = lambda w, r, flag="design": {"w": w, "r": r, "flag": flag}
    return {"programs": {"pai-eyes": {"role": "sees", "status": "built"}, "pai-world": {"role": "one picture", "status": "new"},
                         "pai-body": {"role": "moves", "status": "built"}, "pai-memory": {"role": "keeps", "status": "built"}},
            "topics": {"faces": {"links": [link("pai-eyes", "pai-world")]},
                       "world/state": {"links": [link("pai-world", "pai-body")]},
                       "robot/outcome": {"links": [link("pai-body", "pai-world")]},
                       "old/way": {"links": [link("pai-body", "pai-eyes", "today")]}},
            "services": {}}


class ProgramsView(unittest.TestCase):
    def test_columns_come_from_the_links_and_a_loop_goes_back(self):
        lay = progview.layout(a_design())
        self.assertEqual(lay["col"], {"pai-eyes": 0, "pai-world": 1, "pai-body": 2, "pai-memory": 0})
        self.assertEqual(lay["back"], [["pai-body", "pai-world"]], "today's way is left out; the outcome goes back")
        self.assertEqual((lay["cols"], lay["row"]["pai-memory"]), (3, 1))

    def test_every_program_of_the_real_design_has_a_column(self):
        repo = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
        sys.path.insert(0, os.path.join(repo, "os", "tools", "brain-v3-design"))
        try:
            import brain_design
            d = brain_design.design(repo)
        finally:
            sys.path.pop(0)
        lay = progview.layout(d)
        self.assertEqual(set(lay["col"]), set(d["programs"]))
        self.assertLess(lay["cols"], len(d["programs"]), "loops are broken, so the columns are fewer than the programs")
        self.assertEqual(progview.layout(d), lay, "the same design lays out the same way")

    def snap(self):
        return {"programs": {"pai-eyes": {"unit": "pai-eyes.service", "a": "active", "s": "running"},
                             "pai-world": {"unit": "pai-world.service", "a": "failed", "s": "failed"}},
                "links": [{"t": "faces", "w": "pai-eyes", "r": "pai-world", "flag": "design", "state": "flowing"},
                          {"t": "world/state", "w": "pai-world", "r": "pai-body", "flag": "design", "state": "nopub"},
                          {"t": "robot/outcome", "w": "pai-body", "r": "pai-world", "flag": "design", "state": "silent"},
                          {"t": "mic2/audio", "w": "pai-eyes", "r": "pai-world", "flag": "design", "state": "silent"}],
                "asks": [{"s": "memory/recall", "c": "pai-world", "p": "pai-memory", "flag": "design", "state": "called",
                          "n": 4, "age": 3_000}],
                "topics": {"faces": {"senders": {"pai-eyes": {"rate": 5.0, "age": 1_500, "n": 90}}},
                           "eyes/extra": {"senders": {"pai-eyes": {"rate": 0.5, "age": 9_000, "n": 3}}},
                           "mic2/audio": {"senders": {"pai-eyes": {"rate": 50.0, "age": 10, "n": 900}}}}}

    def test_each_program_live_with_its_ends_rates_and_last_word(self):
        d = a_design()
        live = progview.live(d, progview.layout(d), self.snap(), ["mic2/"])
        p = {x["p"]: x for x in live["programs"]}
        self.assertEqual([x["p"] for x in live["programs"]], list(d["programs"]), "in the table's order")
        self.assertEqual({k: v["run"] for k, v in p.items()},
                         {"pai-eyes": "running", "pai-world": "stopped", "pai-body": "absent", "pai-memory": "absent"})
        self.assertEqual((p["pai-eyes"]["age"], p["pai-eyes"]["lit"]), (1_500, True), "the sound family is never counted")
        self.assertEqual([(o["n"], o["rate"], [t["p"] for t in o["to"]], o.get("extra", False), o["unseen"]) for o in p["pai-eyes"]["out"]],
                         [("faces", 5.0, ["pai-world"], False, False), ("mic2/audio", None, ["pai-world"], False, True),
                          ("eyes/extra", 0.5, [], True, False)])
        self.assertEqual([(i["n"], i["from"], i["state"], i["rate"]) for i in p["pai-world"]["in"]],
                         [("faces", "pai-eyes", "flowing", 5.0), ("mic2/audio", "pai-eyes", "unseen", None),
                          ("robot/outcome", "pai-body", "silent", None)])
        self.assertEqual([(a["n"], a["to"], a["flowing"]) for a in p["pai-world"]["calls"]], [("memory/recall", "pai-memory", True)])
        self.assertEqual([(a["n"], a["by"], a["calls"]) for a in p["pai-memory"]["serves"]], [("memory/recall", "pai-world", 4)])
        snap = self.snap()
        snap["topics"]["faces"]["senders"]["pai-eyes"]["age"] = 2_500
        self.assertFalse({x["p"]: x for x in progview.live(d, progview.layout(d), snap, ["mic2/"])["programs"]}["pai-eyes"]["lit"])

    def test_a_role_shows_without_its_markdown_link(self):
        d = a_design()
        d["programs"]["pai-world"]["role"] = "one picture ([world.md](world.md))"
        d["programs"]["pai-eyes"]["role"] = "sees, as [the eyes](eyes.md) say"
        p = {x["p"]: x for x in progview.live(d, progview.layout(d), self.snap())["programs"]}
        self.assertEqual((p["pai-world"]["role"], p["pai-eyes"]["role"]), ("one picture", "sees, as the eyes say"))

    def test_nothing_but_names_states_and_the_designs_words_reaches_the_view(self):
        d = a_design()
        allowed = set(d["programs"]) | {"faces", "world/state", "robot/outcome", "mic2/audio", "eyes/extra", "memory/recall",
                                        "running", "stopped", "absent", "flowing", "nopub", "silent", "unseen", "called"}
        allowed |= {v[k] for v in d["programs"].values() for k in ("role", "status")}
        strings = []

        def walk(x):
            if isinstance(x, dict):
                [walk(v) for v in x.values()]
            elif isinstance(x, list):
                [walk(v) for v in x]
            elif isinstance(x, str):
                strings.append(x)
        walk(progview.live(d, progview.layout(d), self.snap(), ["mic2/"]))
        self.assertEqual(sorted(set(strings) - allowed), [])


if __name__ == "__main__":
    unittest.main()
