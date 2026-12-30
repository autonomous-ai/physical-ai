"""python3 -B test_its_numbers.py: made-up lines alone."""
import contextlib, io, json, sys, tempfile, unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import its_numbers as N
import test_the_other_lamp as D


class Numbers(unittest.TestCase):
    def says(self, rows):
        with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file, contextlib.redirect_stdout(io.StringIO()) as out:
            file.write("".join(json.dumps(row) + "\n" for row in rows))
            file.flush()
            mark, all_ = N.show(N.lines([file.name])), N.lines([file.name])
        for secret in ("secret", "thursday", "sorry"):
            self.assertNotIn(secret, out.getvalue().lower())
        return mark, out.getvalue(), all_

    def rows(self, lesser, shared):
        """Of its thirty lines `lesser` have the number 9; so do `shared` of the others'."""
        rows = D.day()
        for n, row in enumerate(rows):
            sound = row["b"]["sound"]
            if n < lesser:
                sound["voice"] = 9
            elif 30 <= n < 30 + shared:
                sound["voice"] = 9
        return rows

    def test_whose_they_are(self):
        self.assertEqual(self.says(self.rows(12, 0))[0], "ITS OWN, PARTED")
        self.assertEqual(self.says(self.rows(12, 3))[0], "ITS OWN, PARTED")
        self.assertEqual(self.says(self.rows(12, 6))[0], "NOT TO BE SAID: between")
        self.assertEqual(self.says(self.rows(12, 12))[0], "SOMEBODY ELSE'S")
        self.assertEqual(self.says(self.rows(9, 0))[0], "NOT TO BE SAID: too few")

    def test_the_table_and_the_same_lines_as_before(self):
        _, out, all_ = self.says(self.rows(12, 3))
        self.assertIn("| A | 18 | 0 | 2.5 | – | – | 18 | 0 | 0 | 0 |", out)
        self.assertIn("| B | 12 | 3 | 2.5 | – | – | 12 | 0 | 0 | 0 |", out)
        # Put right later, as `the_other_lamp.py` has it.
        self.assertEqual(sum(line["voice"] == 7 for line in all_ if line["whose"] == "others"), 0)


if __name__ == "__main__":
    unittest.main()
