import contextlib
import gzip
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import blind_matters as blind


def day():
    for n in range(132):
        at = 1_000 + n * 700_000
        name = "item-" + str(n)
        action = {"kind": "talk", "what": "private material"}
        yield dict(t="act/request", at=at, b={"from": "thought", "id": name, "action": action})
        yield dict(t="world/state", at=at + 500, b={"here": {"someone": True},
                   "people": [{"near": True, "facing": True}]})
        if n < 9:
            yield dict(t="act/progress", at=at + 900, b={"id": name, "kind": "speech",
                       "status": "done", "heard": 2})
        else:
            yield dict(t="mind/decision", at=at + 900,
                       b={"cause_id": name, "quiet": "others_are_talking"})


class Blind(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = Path(folder.name) / "input.jsonl.gz"
        with gzip.open(self.path, "wt") as out:
            for row in day():
                print(json.dumps(row), file=out)
        self.rows, self.facts = blind.read([self.path])

    def output(self, mode):
        with contextlib.redirect_stdout(io.StringIO()) as out:
            blind.render(self.rows, self.facts, mode)
        return out.getvalue()

    def test_frozen_selection(self):
        a = blind.sample(self.rows)
        self.assertEqual(a, blind.sample(self.rows))
        self.assertEqual(len({m["first"] for m in a}), 20)
        self.assertTrue(all(m["first"] >= 9 * 700_000 for m in a))
        with self.assertRaises(ValueError):
            blind.sample(self.rows[:-3])

    def test_hidden_until_grading(self):
        self.assertEqual(self.output("blind").count("0.5 s  in view 1, near 1, facing 1"), 20)
        self.assertNotIn("private", self.output("blind"))
        self.assertNotIn("others_are_talking", self.output("holder"))
        self.assertNotIn("others_are_talking", self.output("blind"))
        self.assertEqual(self.output("key").count("others_are_talking"), 20)
        self.assertNotIn("private", self.output("key"))

    def test_holder_protection(self):
        for _, topic, b in self.rows:
            if topic == "act/request":
                b["withheld"] = "protected"
        self.assertEqual(self.output("holder").count("[unknown]"), 20)
        with patch.object(sys, "argv", ["blind", "--holder", str(self.path)]), \
                contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            with self.assertRaises(SystemExit):
                blind.main()


if __name__ == "__main__":
    unittest.main()
