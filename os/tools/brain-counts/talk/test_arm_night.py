"""python3 -B -m unittest test_arm_night"""
import csv
import gzip
import io
import json
import subprocess
import sys
import tempfile
import unittest
from collections import Counter, defaultdict
from pathlib import Path

import arm_night as n


T = 1_800_000_000_000
SECRET = 'never-publish-this'
OFF = {"self": {"unwell": [{"part": "body", "level": "stale", "says": "has never reported"}]}}
LINE = {"source": "reply", "by": "lamp", "answers": "l", "ask": "a", "text": SECRET}


def bus(topic, body, minute=0):
    return {"t": topic, "b": body, "at": T + n.MIN * minute}


class Night(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)

    def write(self, filename, entries):
        path = self.root / filename
        with (gzip.open if filename.endswith(".gz") else open)(path, "wt") as f:
            for x in entries:
                f.write(json.dumps(x) + "\n")
        return path

    def read(self, *args):
        cmd = [sys.executable, "-B", str(Path(n.__file__)), "--zone", "UTC", "--folded-off"]
        got = subprocess.run(cmd + list(args) + [self.root], capture_output=True, text=True)
        self.assertNotIn(SECRET, got.stderr + got.stdout)
        self.assertEqual(0, got.returncode, got.stderr)
        return list(csv.DictReader(io.StringIO(got.stdout))), json.loads(got.stderr)

    def test_gap_reason_and_bad_stand(self):
        self.write("bus.jsonl.gz", [
            bus("world/state", OFF), bus("robot/health", {"missing": ["body"]}),
            bus("body/posture", {"stand": "standing", "share": 51}, 2),
            bus("body/now", {"stand_motion": "still", "arm_seat": {"reason": "hot_until_hold"}}, 2),
            bus("body/hand", {"wanted": True}, 2),
            bus("world/state", {"self": {"posture": {"stand": "standing", "share": 51}}}, 2)])
        rows, total = self.read()
        self.assertEqual(["unavailable", "gap", "check_motion"], [r["check"] for r in rows])
        self.assertEqual("not_measured", total["motor_power"])
        for key in ("wanted", "body_never_reported", "health_body_missing", "now_hot_until_hold"):
            self.assertEqual(1, total["counts"][key])

    def test_note_from_world_before_each_mind(self):
        self.write("bus.jsonl", [
            bus("act/library", {"acts": [{"name": SECRET}]}),
            bus("world/state", dict(OFF, at_ms=500)),
            bus("hearing/line", {"line": "l", "final": True}),
            bus("mind/decision", {"cause": "line", "cause_id": "l", "said": True}),
            bus("world/state", {"at_ms": 1300, "self": {"posture": {"stand": "standing"}}}),
            bus("thought/step", {"at_us": 1100000}),
            bus("thought/step", {"at_us": 120000}),
            bus("thought/step", {"at_us": 5000000}),
            bus("mind/decision", {"cause": "line", "cause_id": "l", "said": True})])
        _, summary = self.read()
        got = summary["counts"]
        for key in ("talk_cannot_move", "talk_blocked_with_catalog", "thought_cannot_move",
                    "talk_reason", "talk_changed", "talk_unknown", "thought_blocked_with_catalog"):
            self.assertEqual(1, got[key], key)
        self.assertEqual(0, got["thought_standing"] + got["talk_standing"])
        self.assertEqual(2, got["thought_unknown"])

    def test_prompt_probe_cases(self):
        folded = {"stand": "folded", "share": 0}
        cases = [
            ({}, {"no_fact"}),
            (OFF["self"], {"cannot_move", "down", "reason"}),
            (dict(OFF["self"], posture=folded), {"folded", "down", "reason"}),
            (dict(OFF["self"], posture=dict(folded, waits_for_hand=True)),
             {"needs_hand", "cannot_move", "reason"}),
            ({"passed": [{"act": "move.nod", "why": "not_there"}]}, {"no_fact"}),
            ({"unwell": [{"part": "body", "level": "warn"}]}, {"warn"}),
        ]
        for own, expected in cases:
            self.assertEqual(expected, n.facts({"self": own}))

    def test_one_answer_one_move_and_no_stale_world(self):
        self.write("bus.jsonl", [
            bus("world/state", OFF),
            bus("mind/decision", {"cause": "line", "cause_id": "l", "said": True, "id": "d",
                                  "acts": [{"actor": "body", "verb": "move"}]}, 1),
            bus("act/request", {"id": "a1", "asked_by": "d", "action": {"kind": "body"}}, 1),
            bus("act/progress", {"id": "a1", "kind": "move", "status": "done"}, 1),
            bus("voice/line", LINE, 1)])
        out = self.root / "answers.csv"
        _, summary = self.read("--answers", out)
        self.assertNotIn(SECRET, out.read_text())
        self.assertEqual([1, 1], summary["promise_or_attempt"])
        got = summary["counts"]
        for key in ("talk_unknown", "answer_attempt", "answer_body_asked", "answer_progress_began"):
            self.assertEqual(1, got[key])
        self.assertEqual(0, got["talk_cannot_move"])

    def test_prior_is_before_the_answer_and_only_then(self):
        w = {"self": dict(OFF["self"], passed=[{"act": "move.nod", "why": "not_there"}])}
        self.write("bus.jsonl", [
            bus("world/state", OFF),
            bus("hearing/line", {"line": "l", "final": True}),
            bus("world/state", w), bus("voice/line", LINE),
            bus("mind/decision", {"cause": "line", "cause_id": "l", "acts": [{"actor": "body"}]}),
            bus("hearing/line", {"line": "l2", "final": True}),
            bus("voice/line", dict(LINE, answers="l2", ask="a2")),
            bus("mind/decision", {"cause": "line", "cause_id": "l2", "acts": [{"actor": "body"}]})])
        _, summary = self.read()
        self.assertEqual(2, summary["counts"]["answer_attempt_despite_warning"])
        self.assertEqual(1, summary["counts"]["answer_attempt_after_refusal"])

    def test_withheld_voice_only_and_labels(self):
        self.write("bus.jsonl", [
            bus("act/library", {"acts": [{"name": SECRET, "voice_only": True}]}),
            bus("voice/line", LINE),
            bus("mind/decision", {"cause": "line", "cause_id": "l", "withheld": "care",
                                  "acts": [{"actor": "body", "setting": SECRET}]})])
        _, summary = self.read()
        self.assertEqual(1, summary["counts"]["answer_withheld"])
        self.assertEqual([0, 1], summary["promise_or_attempt"])
        labels = self.root / "labels"
        for invalid in ("promise", SECRET, "", "unknown\nneither"):
            labels.write_text(invalid)
            run = subprocess.run([sys.executable, "-B", str(Path(n.__file__)), "--labels", labels,
                                  self.root], capture_output=True, text=True)
            self.assertNotIn(SECRET, run.stdout + run.stderr)
            self.assertNotEqual(0, run.returncode)

    def test_actual_links_no_guess_by_time(self):
        self.write("bus.jsonl", [
            bus("act/progress", {"id": "child", "kind": "move", "status": "stopped",
                                 "began": False, "why": "not_there", "cause": "parent"}),
            bus("voice/line", LINE), bus("voice/line", LINE),
            bus("voice/line", dict(LINE, ask="a2", cut=True)),
            bus("voice/line", dict(LINE, answers="l2", ask="a3")),
            bus("voice/line", dict(LINE, answers=None, ask="remark")),
            bus("voice/line", dict(LINE, by="skill")),
            bus("act/turns", {"kind": "act", "id": "parent", "of": "l", "turn": "given"}, 1),
            bus("act/progress", {"id": "other", "kind": "move", "status": "started"}, 1)])
        _, report = self.read()
        self.assertEqual([1, 2], report["promise_or_attempt"])
        self.assertEqual(1, report["input"]["unlinked"])
        labels = self.root / "review"
        labels.write_text("both\npromise\n")
        rows, report = self.read("--labels", labels)
        self.assertEqual([2, 2], report["promise_or_attempt"])
        self.assertEqual("2", rows[0]["answers"])
        for key in ("cut", "failure_words", "attempt", "move_not_there", "not_started"):
            self.assertEqual(1, report["counts"]["answer_" + key])
        self.assertEqual(0, report["counts"]["answer_move_started"])

    def test_no_cross_run_ids_or_light_as_arm(self):
        path = self.write("bus.jsonl", [bus("voice/line", LINE),
                                      bus("act/request", {"id":"x","cause":"l","action":{"kind":"light"}})])
        other = self.write("other.gz", [bus("act/turns", {"kind":"body","id":"p","of":"l"})])
        _, report = self.read(other)
        self.assertTrue(path.is_file())
        self.assertEqual([0, 1], report["promise_or_attempt"])

    def test_failure_words_are_separate_and_no_ids_escape(self):
        self.write("bus.jsonl", [bus("voice/line", dict(LINE, answers=SECRET, ask=SECRET))])
        out = self.root / "verdict.csv"
        labels = self.root / "labels"
        labels.write_text("failed\n")
        _, total = self.read("--labels", labels, "--answers", out)
        self.assertNotIn(SECRET, out.read_text())
        self.assertEqual([0, 0], total["promise_or_attempt"])
        self.assertEqual([1, 1], total["including_failure_words"])

    def test_empty_seconds_and_malformed_input(self):
        p = self.write("bus.jsonl", [bus("world/state", OFF), bus("world/state", OFF)])
        with p.open("a") as f:
            f.write(SECRET + "\n")
        first = self.write("first.gz", [dict(bus("world/state", OFF), at=T + 30000)])
        rows, total = self.read(first)
        self.assertEqual("2", rows[0]["observed_seconds"])
        self.assertEqual(1, total["input"]["bad_rows"])

    def test_14_hours(self):
        minutes = defaultdict(Counter)
        for i in range(840):
            n.world(minutes[T // n.MIN + i], OFF)
            minutes[T // n.MIN + i]["bus"] += 1
        result = n.report(minutes, Counter(), True, n.ZoneInfo("UTC"), io.StringIO())
        self.assertEqual({"unavailable": 840}, result["minutes"])
