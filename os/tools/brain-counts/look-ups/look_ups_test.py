import contextlib, io, os, sys, tempfile, unittest
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import look_ups

ROWS = """2026-12-29T00:50:01.000000+0700 lamp pai-search[9]: pai-search: serving search/ask
2026-12-29T00:51:01.100000+0700 lamp pai-search[9]: pai-search: asked by pai-mind.service: 5 pages, after 900 ms
2026-12-29T00:52:01.100000+0700 lamp pai-search[9]: pai-search: asked by pai-mind.service: 1 page, after 2100 ms
2026-12-29T00:53:01.100000+07:00 lamp pai-search[9]: pai-search: asked by pai-thought.service: nothing found, after 700 ms
1798480401.100000 lamp pai-search[9]: pai-search: asked by pai-mind.service: none (busy), after 3 ms
1798480402.100000 lamp pai-mind[8]: pai-mind: asked by nobody: 3 pages of a book, after 5 ms
"""


class LookUps(unittest.TestCase):
    def said(self, *texts):
        with tempfile.TemporaryDirectory() as folder:
            names = []
            for n, text in enumerate(texts):
                names.append(os.path.join(folder, str(n)))
                with open(names[-1], "w") as file:
                    file.write(text)
            sys.argv, out = ["look_ups.py", "--journal", *names], io.StringIO()
            with contextlib.redirect_stdout(out):
                look_ups.main()
            return out.getvalue()

    def test_only_a_page_is_something_brought(self):
        said = self.said(ROWS)
        self.assertIn("4 look-ups", said)
        self.assertIn("| pai-mind | 3 | 2 | 0 | busy 1 | 900 | 2100 | 2100 | 1 |", said)
        self.assertIn("| pai-thought | 1 | 0 | 1 | - |", said)
        self.assertIn("2 of 4 brought a page", said)

    def test_a_line_in_two_journals_is_one(self):
        self.assertIn("4 look-ups", self.said(ROWS, ROWS))

    def test_none_is_said_as_that(self):
        self.assertIn("No look-up", self.said(ROWS.splitlines()[0]))


if __name__ == "__main__":
    unittest.main()
