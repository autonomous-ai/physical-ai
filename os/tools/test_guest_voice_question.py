"""Artificial records only. These tests do not count as an update."""
import json
from pathlib import Path
import tempfile
import unittest

import guest_voice_question as witness


class Receipt(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.old = witness.identity(10, "a" * 40)
        self.new = witness.identity(11, "b" * 40)
        self.state = self.root / "state.json"
        self.state.write_text(json.dumps({"installed": self.old}))
        self.log = self.root / "log.jsonl"
        self.question = {"event": "switched", "lines": ["private voice question for build 11 took 5432 ms"]}
        self.end = {"round": True, "sequence": 11, "event": "switched"}
        self.append(self.question, self.end)  # stale evidence from an earlier run
        self.before = witness.snapshot("one", self.old, self.root, self.root)
        self.state.write_text(json.dumps({"installed": self.new, "previous": self.old}))
        self.hashes = {}
        for name in witness.PARTS:
            folder = self.root / name / "current"
            folder.mkdir(parents=True)
            (folder / ("pai-" + name)).write_text(name)
            self.hashes[name] = witness.sha(name.encode())

    def append(self, *items):
        with self.log.open("a") as out:
            for item in items:
                print(json.dumps(item), file=out)

    def verify(self):
        return witness.check("one", self.before, self.new, self.hashes, self.root, self.root)

    def test_switch(self):
        self.append(self.question, self.end)
        self.assertEqual(self.verify(), dict(installed=self.new, private_question_ms=5432))

    def test_rotation_between_question_and_end(self):
        self.append(self.question)
        self.log.rename(self.root / "log.jsonl.1")
        self.append(self.end)
        self.assertEqual(self.verify()["private_question_ms"], 5432)

    def test_no_old_receipt(self):
        with self.assertRaises(ValueError):
            self.verify()

    def test_no_fresh_question(self):
        self.append(self.end)
        with self.assertRaises(ValueError):
            self.verify()

    def test_other_attempt_failed(self):
        self.append(self.question, dict(self.end, event="rolled-back"), self.question, self.end)
        with self.assertRaises(ValueError):
            self.verify()

    def test_another_build(self):
        self.append(dict(self.question, lines=["private voice question for build 10 took 123 ms"]), self.end)
        with self.assertRaises(ValueError):
            self.verify()

    def test_wrong_installed_binary(self):
        self.append(self.question, self.end)
        self.hashes["mind"] = self.hashes["selftest"]
        with self.assertRaises(ValueError):
            self.verify()

    def test_put_back(self):
        self.append(self.question, self.end)
        self.state.write_text(json.dumps({"installed": self.old}))
        with self.assertRaises(ValueError):
            self.verify()

    def test_other_guest(self):
        self.append(self.question, self.end)
        self.before["host"] = "two"
        with self.assertRaises(ValueError):
            self.verify()

    def test_truncated_history(self):
        self.log.write_text("{}\n")
        self.append(self.question, self.end)
        with self.assertRaises(ValueError):
            self.verify()

    def test_two_questions(self):
        self.append(dict(self.question, lines=self.question["lines"] * 2), self.end)
        with self.assertRaises(ValueError):
            self.verify()

    def test_different_round(self):
        self.append(self.question, dict(self.end, sequence=12), self.end)
        with self.assertRaises(ValueError):
            self.verify()

    def test_preinstalled_tool(self):
        self.state.write_text(json.dumps({"installed": self.old}))
        for tool in witness.TOOLS:
            with self.subTest(tool=tool):
                folder = self.root / tool
                folder.mkdir()
                (folder / tool).touch()
                with self.assertRaises(ValueError):
                    witness.snapshot("one", self.old, self.root, folder)


if __name__ == "__main__":
    unittest.main()
