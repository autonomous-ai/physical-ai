#!/usr/bin/env python3
"""What `build-table.py` and `live-check.py`'s `bar-restarts` say of made-up runs. `python3 -B -I tables-test.py`"""

import base64
import json
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def said(tool, lines):
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "in")
        with open(path, "w", encoding="utf-8") as out:
            out.write("\n".join(lines) + "\n")
        ran = subprocess.run([sys.executable, "-B", "-I", os.path.join(HERE, tool), path], capture_output=True, text=True, timeout=60)
    return ran.returncode, ran.stdout


class Table(unittest.TestCase):
    PLAYED = ["run-scene: first-stop: folder /x/a", "run-scene: first-stop: 5 PASS, 0 FAIL, 0 WARN"]

    def row(self, lines):
        code, out = said("build-table.py", lines)
        return code, next((line for line in out.splitlines() if line.startswith("| 6.")), out)

    def test_a_scene_that_finished_is_clean(self):
        self.assertIn("| 1 of 1 ", self.row(self.PLAYED)[1])

    def test_a_scene_cut_off_is_not_clean_and_says_so(self):
        code, row = self.row(self.PLAYED + ["run-scene: first-pause: folder /x/b", "##[error]The operation was canceled."])
        self.assertEqual(code, 0)
        self.assertIn("| 1 of 2 ", row)
        self.assertIn("`first-pause` didn't finish", row)

    def test_a_failed_check_is_named(self):
        row = self.row(["run-scene: first-stop: folder /x/a", "FAIL stopped: no", "run-scene: first-stop: 4 PASS, 1 FAIL, 0 WARN"])[1]
        self.assertIn("`first-stop` stopped", row)

    def test_nothing_played_is_no_table(self):
        code, out = said("build-table.py", ["error[E0308]: mismatched types"])
        self.assertEqual(code, 1)
        self.assertIn("NO SCENE PLAYED", out)


class Restarts(unittest.TestCase):
    def bar(self, *rows):
        lines = []
        for n, (second, topic, source, boot, marked) in enumerate(sorted(rows), 1):
            row = {"n": n, "recv_us": int(second * 1e6), "payload_b64": "e30=",
                   "header": {"topic": topic, "at_us": int(second * 1e6), "source": source, "boot": boot}}
            lines.append(json.dumps(dict(row, restarted=True) if marked else row))
        return next(line for line in said("live-check.py", lines)[1].splitlines() if "bar-restarts" in line)

    @staticmethod
    def faces(boot, since, until):
        return [(float(at), "eyes/faces", "eyes", boot, False) for at in range(since, until)]

    def test_a_restart_on_a_topic_heard_before_fails(self):
        self.assertTrue(self.bar(*self.faces("a", 1, 60), (60.5, "eyes/faces", "eyes", "b", True), *self.faces("b", 61, 90)).startswith("FAIL"))

    def test_a_boot_id_change_with_no_mark_fails(self):
        self.assertTrue(self.bar(*self.faces("a", 1, 60), *self.faces("b", 61, 90)).startswith("FAIL"))

    def test_a_mark_on_a_topics_first_row_is_shown_not_judged(self):
        line = self.bar(*self.faces("a", 1, 60), (17.5, "eyes/bodies", "eyes", "c", True))
        self.assertTrue(line.startswith("PASS"), line)
        self.assertIn("first row, not judged (eyes 1)", line)

    def test_a_mark_after_an_opening_message_is_shown_with_its_program(self):
        # An old process's kept value, or a program that spoke once and restarted an hour later: the rows look the same.
        line = self.bar(*self.faces("a", 1, 60), (0.5, "home/state", "home", "x", False), (3600.0, "home/state", "home", "y", True))
        self.assertTrue(line.startswith("PASS"), line)
        self.assertIn("opening message, not judged (home 1)", line)



class Seams(unittest.TestCase):
    """`live-check.py`'s seams, on four asks of a lamp: a nod done, a glance passed over, and two answers to a person."""

    def seams(self, *more, leave=()):
        rows = [(1.0, "world/state", {"people": []}), (90.0, "world/state", {"people": []})]
        for at, ident, kind, turn, why, outcome in ((10, "s1-0", "body", "given", None, "did"), (20, "s2-0", "body", "passed", "busy", None),
                                                    (30, "s3-0", "talk", "passed", "busy", None), (40, "s4-0", "talk", "given", None, "did")):
            action = dict({"kind": kind, "what": "x"}, **({"answers": f"line-{at}"} if kind == "talk" else {}))
            rows.append((at, "act/request", {"id": ident, "cause": ident[:2], "from": "thought", "action": action}))
            rows.append((at + 0.1, "act/turns", {"id": ident, "cause": ident[:2], "from": "thought", "kind": kind, "turn": turn, "why": why}))
            if outcome and ident not in leave:
                rows.append((at + 2, "robot/outcome", {"ask": ident, "cause": ident[:2], "who": "body", "what": "move.nod", "outcome": outcome}))
        lines = []
        for n, (second, topic, payload) in enumerate(sorted(rows + list(more), key=lambda r: r[0]), 1):
            lines.append(json.dumps({"n": n, "recv_us": int(second * 1e6), "payload_b64": base64.b64encode(json.dumps(payload).encode()).decode(),
                                     "header": {"topic": topic, "at_us": int(second * 1e6), "source": "x", "boot": "a"}}))
        code, out = said("live-check.py", lines)
        self.assertEqual(code, 0)
        return {line.split()[1].rstrip(":"): line for line in out.splitlines() if " seam-" in line}

    def test_an_answer_passed_over_is_counted(self):
        self.assertIn("1 of 2 answers to a person's line never got a turn (busy 1)", self.seams()["seam-1-answers"])

    def test_an_answer_that_waited_and_went_is_not(self):
        went = (31.0, "act/turns", {"id": "s3-0", "from": "thought", "kind": "talk", "turn": "given", "why": None})
        self.assertIn("0 of 2 answers", self.seams(went)["seam-1-answers"])

    def test_an_act_with_no_turn_is_named(self):
        out = self.seams((50.0, "robot/outcome", {"ask": "m-1", "cause": "l-1", "who": "voice", "what": "say", "outcome": "did"}))
        self.assertIn("1 of 3 acts done with no turn from `pai-act`: voice say 1", out["seam-1-turns"])

    def test_asks_nobody_ended_are_counted(self):
        self.assertIn("3 of 4 asks", self.seams(leave=("s4-0",))["seam-3-ends"])
        again = (45.0, "robot/outcome", {"ask": "s4-0", "cause": "s4", "who": "voice", "what": "talk", "outcome": "did"})
        self.assertIn("1 ended more than once", self.seams(again)["seam-3-ends"])

    def test_settled_verdicts_are_one_for_each_line(self):
        line = lambda at, i: (at, "hearing/line", {"line": i, "final": True})
        verdict = lambda at, i, settled=True: (at, "call/verdict", {"line": i, "called": {"open": False, "why": None}, "settled": settled})
        self.assertIn("a build before 0.114", self.seams(line(50.0, "a"), verdict(50.1, "a", False))["seam-2-verdicts"])
        out = self.seams(line(50.0, "a"), verdict(50.1, "a"), line(55.0, "b"), line(60.0, "c"), verdict(60.1, "c"), verdict(60.2, "c"))
        self.assertIn("of 3 lines, 1 with no settled verdict, 1 with more than one", out["seam-2-verdicts"])


if __name__ == "__main__":
    unittest.main()
