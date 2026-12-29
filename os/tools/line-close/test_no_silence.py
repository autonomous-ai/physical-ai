import io, json, os, tempfile, unittest
from contextlib import redirect_stdout

import no_silence as n


class Silences(unittest.TestCase):
    def test_what_was_in_each(self):
        rows = []
        def line(name, began, over, **body):
            for topic, at, more in (("hearing/turn", began, {"state": "speaking"}), ("hearing/turn", over, {"state": "ended"}), ("hearing/line", over + 0.5, {"final": True, **body})):
                rows.append({"header": {"topic": topic, "at_unix_ms": 1_000_000 + at * 1000}, "payload": {"line": name, **more}})
        line("a", 0, 2, words="good morning", person_sure=90)
        line("b", 8, 10, person_sure=95), line("c", 15, 15.5, person_sure=3)
        line("d", 22, 24, words="where is it", person_sure=90)      # 20 s with a person in it, who began 6 s behind
        line("e", 30, 30.2, person_sure=2)
        line("f", 36, 38, words="on the shelf", person_sure=90)     # 12 s with a noise
        line("g", 80, 82, words="lunch?", person_sure=90)           # 42 s with nothing
        line("h", 90, 91, words="Yes.", again="none", person_sure=99)
        line("i", 100, 101, words="fine", person_sure=90)           # 18 s: the first reader's words were taken back
        line("j", 104, 105, words="so", person_sure=90)             # 3 s is no silence
        line("k", 110, 111, words_unknown=True), line("l", 120, 121, words="then", person_sure=90)
        # It answers behind the 12 s one, and hears itself: a line without a word that sounds like somebody.
        line("m", 39, 44, person_sure=99)
        rows += [{"header": {"topic": "voice/state", "at_unix_ms": 1_000_000 + at * 1000}, "payload": {"state": state}} for at, state in ((38.5, "speaking"), (40, "speaking"), (44, "listening"))]
        with tempfile.TemporaryDirectory() as folder:
            with open(os.path.join(folder, "bus.jsonl"), "w") as out:
                out.write("\n".join(map(json.dumps, rows)) + "\n")
            told = io.StringIO()
            with redirect_stdout(told):
                n.main([folder])
        told = told.getvalue()
        for part in ("13 lines, 7 with words; without a word: a person 2, the lamp 1, not read 1, a noise 2", "| 10 to 30 s | 4 | 2 | 0 | 1 | 1 | 0 | 50 |", "| 30 to 60 s | 1 | 0 | 1 | 0 | 0 | 0 | 0 |", "| 10 to 300 s | 5 | 2 | 1 | 1 | 1 | 0 | 40 |", "began 7 s after"):
            self.assertIn(part, told)


if __name__ == "__main__":
    unittest.main()
