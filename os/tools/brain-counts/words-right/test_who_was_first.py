import datetime, io, json, os, tempfile, unittest
from contextlib import redirect_stdout

import who_was_first as w


class First(unittest.TestCase):
    def test_the_one_that_was_quicker_is_named(self):
        noon = datetime.datetime(2026, 12, 29, 6, 0, 0).timestamp() * 1000
        def case(name, n, said, words):
            to = noon + n * 60_000
            line = {"line": name, "words": words, "again": "better", "final": True}
            return {"id": name, "said": [{"from": to - 2_000, "to": to, "words": said}], "events": [{"at": to + 900, "t": "hearing/line", "b": line}]}
        played = [case("a", 0, "Hey Lamp, cancel the timer.", "Hey Lamp, cancel the."), case("b", 1, "Hey Lamp, what time is it?", "Hey Lamp, what time is it?"), case("c", 2, "Hey Lamp, louder.", "Hey Lamp, louder.")]
        journal = "x 06:00:01 h pai-hear: a whole line of 2.0 s, given up: connected 1 ms, sent never, answered never, read never; 700 ms in all\n" \
                  "x 06:01:01 h pai-hear: a whole line of 2.0 s: connected 1 ms, sent 1 ms, answered 700 ms, read 1 ms; 703 ms in all\n"
        with tempfile.TemporaryDirectory() as folder:
            os.mkdir(folder + "/one")
            with open(folder + "/one/cases.jsonl", "w") as out:
                out.write("\n".join(map(json.dumps, played)))
            with open(folder + "/journal.txt", "w") as out:
                out.write(journal)
            told = io.StringIO()
            with redirect_stdout(told):
                w.main(["--journal", folder + "/journal.txt", folder + "/one", "--day", "2026-12-29"])
        text = told.getvalue()
        self.assertIn("| live | 1 | 0 (0) | 1 | 0 | 0 | 0.90 |", text)
        self.assertIn("| whole | 1 | 1 (100) |", text)
        self.assertIn("| neither | 1 | 1 (100) |", text)
        self.assertIn("| one a | 06:00:00 | yes | live | words missing | timer | 0 |", text)


if __name__ == "__main__":
    unittest.main()
