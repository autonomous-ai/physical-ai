"""Offline checks for the redacted older-04 probe."""
import base64
from contextlib import redirect_stdout
import gzip
import io
import json
from pathlib import Path
import runpy
from tempfile import TemporaryDirectory
import unittest

report = runpy.run_path(str(Path(__file__).with_name("unheard04.py")))["report"]


class LinkedStory(unittest.TestCase):
    def setUp(self):
        home = TemporaryDirectory()
        self.addCleanup(home.cleanup)
        self.root = Path(home.name)
        (self.root / "lamp").mkdir()
        self.write("cases", [{"id": "older-04", "said": [{"from": t} for t in [1, 20, 30]]},
                             {"id": "older-05", "said": [{"from": 50}]}])
        self.write("lamp/hearing_line", [{"at": 32, "b": {"line": "line-private"}}])
        self.write("lamp/act_progress", [{"header": {"at_unix_ms": 21},
                   "payload_b64": base64.b64encode(b'{"id":"a","heard":8}').decode()}])
        self.journal = self.root / "journal"
        self.journal.write_text("pai-mind: waits for line-private: something\n")
        self.tail = "The goats ate berries. " + "z" * 350

    def write(self, name, rows):
        with gzip.open(self.root / (name + ".jsonl.gz"), "wt") as f:
            for row in rows:
                print(json.dumps(row), file=f)

    def run_case(self, *, withheld=False, sent="end", repeat=1, quote=None):
        self.write("lamp/voice_line", [
            {"at": 20, "b": dict(ask="a", by="lamp", text="One story " + self.tail, cut=True)},
            {"at": 40, "b": dict(ask="b", by="lamp", text="end", answers="line-private")}])
        field = self.tail[:300] if quote is None else quote
        content = [{"part": "fixed"}, f'you said: "One story" (cut short, and they did not hear: "{field}")']
        facts = dict(cause_id="line-private", round=1, cause="line")
        ask = dict(by="mind", what="asked", facts=facts, withheld=withheld,
                   words={"messages": [{"role": "system", "content": content}]})
        self.write("day.17", [ask] * repeat + [dict(by="mind", what="ended", facts=facts, words={"sent": sent})])
        with redirect_stdout(io.StringIO()) as out:
            report(self.root, [self.root], [self.journal])
        result = out.getvalue()
        for hidden in ["line-private", "The goats", "One story", "something"]:
            self.assertNotIn(hidden, result)
        self.assertIn("journal line matches 1", result)
        return result

    def test_sent(self):
        self.assertIn("both in the linked", self.run_case())

    def test_capped(self):
        self.tail = "goats " + "z" * 320 + " berries"
        self.assertIn("at least one absent", self.run_case())

    def test_another_story(self):
        self.assertIn("cannot attribute", self.run_case(quote="Goats looked for berries."))

    def test_unresolved(self):
        for kwargs in [dict(withheld=True), dict(repeat=0), dict(repeat=2), dict(sent="different")]:
            with self.subTest(**kwargs), self.assertRaises(SystemExit):
                self.run_case(**kwargs)


if __name__ == "__main__":
    unittest.main()
