#!/usr/bin/env python3
"""What `build-table.py` and `live-check.py`'s `bar-restarts` say of made-up runs. `python3 -B -I tables-test.py`"""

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


if __name__ == "__main__":
    unittest.main()
