#!/usr/bin/env python3
"""Tests for why.py, on a recorded scene (fixtures/reminder-at-an-opening.jsonl,
record-all's format) and on small recordings made here.

    python3 -I why-test.py
"""
import base64
import io
import json
import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import why  # noqa: E402

SCENE = os.path.join(HERE, "fixtures", "reminder-at-an-opening.jsonl")
S = 1_000_000


def run(*argv):
    printed = io.StringIO()
    code = why.main(list(argv), out=printed)
    return code, printed.getvalue()


def steps(printed):
    """Each step's name and its gap from the one before, in order."""
    found = []
    for line in printed.splitlines():
        parts = line.split()
        if len(parts) > 3 and parts[1] == "s":
            if parts[2].startswith("+"):
                found.append((parts[4], int(parts[2][1:])))
            else:
                found.append((parts[2], None))
    return found


def row(n, at_s, topic, payload):
    at = int(at_s * S)
    return json.dumps({"n": n, "recv_us": at, "header": {"topic": topic, "at_us": at},
                       "payload_b64": base64.b64encode(json.dumps(payload).encode()).decode()})


def outcome(ask, cause, who, what, went, at_s, took_ms, why_=None):
    return {"ask": ask, "cause": cause, "who": who, "what": what, "outcome": went, "why": why_, "by": None,
            "at_us": int(at_s * S), "took_ms": took_ms}


class Scene(unittest.TestCase):
    REMINDER = [("impulse", None), ("choice", 250), ("choice", 3150), ("mind", 60), ("ask", 140),
                ("outcome", 2300), ("learned", 10000)]

    def test_the_reminders_chain_in_order_with_the_time_between(self):
        code, said = run(SCENE, "i-skills-7f3a-1")
        self.assertEqual(code, 0, said)
        self.assertEqual(steps(said), self.REMINDER)
        self.assertIn("wait, why: speaking", said)
        self.assertIn("go, why: opening, to the mind, opening: settled, within 1500 ms", said)
        self.assertIn("d-mind-91b0-2 on the moment i-skills-7f3a-1: said", said)
        self.assertIn("voice say: did, took 2300 ms", said)
        self.assertIn("went_on, 10000 ms after", said)
        self.assertIn("(1 lines could not be read", said)

    def test_any_id_on_the_chain_gives_the_same_chain(self):
        _, whole = run(SCENE, "i-skills-7f3a-1")
        for ident in ("d-mind-91b0-2", "d-mind-91b0-2-s1"):
            code, said = run(SCENE, ident)
            self.assertEqual((code, said), (0, whole), ident)

    def test_the_line_answered_meanwhile_is_a_chain_of_its_own(self):
        code, said = run(SCENE, "d-mind-91b0-1-a1")
        self.assertEqual(code, 0, said)
        self.assertIn("the chain of line l-voice-2c1d-4", said)
        self.assertEqual(steps(said), [("line", None), ("line", 1400), ("mind", 300), ("ask", 200), ("outcome", 700)])
        self.assertNotIn("i-skills-7f3a-1", said)

    def test_the_list_names_each_impulse_and_line(self):
        code, said = run(SCENE, "--list")
        self.assertEqual(code, 0)
        self.assertIn("impulse i-skills-7f3a-1  reminders  (n 1)", said)
        self.assertIn("line    l-voice-2c1d-4  (n 2)", said)


class Small(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def recording(self, rows):
        path = os.path.join(self.dir.name, "rec.jsonl")
        with open(path, "w") as out:
            out.write("\n".join(rows) + "\n")
        return path

    def test_a_plain_run_by_the_skill_follows_its_cause(self):
        path = self.recording([
            row(1, 1.0, "skills/impulses", {"impulses": [{"id": "i-1", "skill": "reminders", "kind": "owed",
                                                          "words": True, "plain": True}]}),
            row(2, 4.0, "policy/decisions", {"impulse": "i-1", "verdict": "go", "why": "mind_late", "to": "skill",
                                             "opening": "settled"}),
            row(3, 6.0, "robot/outcome", outcome("k-skills-1", "i-1", "skills", "reminders", "did", 6.0, 1500)),
        ])
        code, said = run(path, "k-skills-1")
        self.assertEqual(code, 0, said)
        self.assertEqual(steps(said), [("impulse", None), ("choice", 3000), ("ask", 500), ("outcome", 1500)])

    def test_a_repair_of_a_failed_act_is_followed(self):
        path = self.recording([
            row(1, 1.0, "hearing/line", {"line": "l-1", "final": True, "called": {"open": True, "why": "name"}}),
            row(2, 1.5, "mind/decision", {"id": "d-1", "cause": "line", "cause_id": "l-1",
                                          "acts": [{"actor": "actions", "verb": "lights"}], "said": True}),
            row(3, 2.0, "robot/outcome", outcome("d-1-a1", "l-1", "actions", "lights", "failed", 2.0, 300, "offline")),
            row(4, 2.1, "mind/decision", {"id": "d-2", "cause": "repair", "cause_id": "d-1-a1", "acts": [],
                                          "said": True}),
            row(5, 3.0, "robot/outcome", outcome("d-2-s1", "d-1-a1", "voice", "say", "did", 3.0, 800)),
        ])
        code, said = run(path, "d-2-s1")
        self.assertEqual(code, 0, said)
        self.assertIn("the chain of line l-1", said)
        self.assertEqual([name for name, _ in steps(said)],
                         ["line", "mind", "ask", "outcome", "mind", "ask", "outcome"])
        self.assertIn("actions lights: failed, took 300 ms, why: offline", said)
        self.assertIn("d-2 on the repair d-1-a1: said", said)

    def test_an_outcome_with_no_known_cause_is_its_own_chain(self):
        path = self.recording([row(1, 5.0, "robot/outcome", outcome("b-1", None, "body", "idle", "did", 5.0, 0))])
        code, said = run(path, "b-1")
        self.assertEqual(code, 0, said)
        self.assertIn("the chain of outcome b-1", said)
        self.assertEqual(steps(said), [("ask", None), ("outcome", 0)])

    def test_an_unknown_id_and_wrong_use(self):
        path = self.recording([row(1, 1.0, "world/state", {"open": "settled"})])
        code, said = run(path, "x-1")
        self.assertEqual(code, 1)
        self.assertIn("x-1 is not in the recording", said)
        stderr = sys.stderr
        sys.stderr = io.StringIO()
        try:
            self.assertEqual(run(path)[0], 2)
            self.assertEqual(run(os.path.join(self.dir.name, "none.jsonl"), "x-1")[0], 2)
        finally:
            sys.stderr = stderr


if __name__ == "__main__":
    unittest.main()
