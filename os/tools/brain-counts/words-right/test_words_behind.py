import io, json, tempfile, unittest
from contextlib import redirect_stdout

import words_behind as b


class Behind(unittest.TestCase):
    def test_the_words_behind_are_looked_for_in_the_lists(self):
        said = lambda n, words: {"from": n, "to": n + 2_000, "words": words, "voice": "Moira"}
        line = lambda at, name, words: {"at": at, "t": "hearing/line", "b": {"line": name, "words": words, "final": True, "sound": {"heard_by": "parakeet"}}}
        cases = [{"id": "1", "said": [said(100_000, "I saw him yesterday.")], "events": [line(105_000, "a", "I saw him yesterday. Turn it off.")]},
                 {"id": "2", "said": [said(103_000, "Turn it off.")], "events": []},
                 {"id": "3", "said": [said(200_000, "The soup needs salt.")], "events": [line(202_500, "c", "The soup needs salt. Purple giraffes.")]}]
        with tempfile.TemporaryDirectory() as folder:
            with open(folder + "/cases.jsonl", "w") as out:
                out.write("\n".join(map(json.dumps, cases)))
            told = io.StringIO()
            with redirect_stdout(told):
                b.main([folder])
        told = told.getvalue()
        self.assertIn("| in the line played next | 2 and more | had begun | 1 |", told)
        self.assertIn("| in no line of the lists | 2 and more | had not | 1 |", told)
        self.assertNotIn("giraffes", told)


if __name__ == "__main__":
    unittest.main()
