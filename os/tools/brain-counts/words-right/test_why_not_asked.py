import io, os, tempfile, unittest
from contextlib import redirect_stdout

import why_not_asked as w


def row(clock, line, asked, last, since, newest, unanswered=""):
    return (f"2026-12-29T{clock}+0700 lamp pai-hear[1]: line {line}, called among others: asked whose words {asked} times, last {last}{unanswered}; "
            f"{since} results since, the newest {newest:.1f} s before its end, 9 words, 3 from the name on, 0.4 s behind the sound\n")


class WhyNotAsked(unittest.TestCase):
    def told(self, text, *more):
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "journal.txt")
            with open(path, "w") as out:
                out.write(text)
            told = io.StringIO()
            with redirect_stdout(told):
                w.main([path, path, *more])
            return told.getvalue()

    def test_the_three_holes_and_what_is_none(self):
        ago = "{:.1f} s before its end".format
        text = self.told("a line of another kind\n" + row("20:00:01", "x-line-1", 1, ago(17.5), 0, 17.6) + row("20:00:02", "x-line-2", 1, ago(17.5), 4, 0.2, ", no answer yet")
                         + row("20:00:03", "x-line-3", 2, ago(9), 1, 8.6) + row("20:00:04", "x-line-4", 0, "never", 5, 6.0) + row("20:00:05", "x-line-5", 7, ago(0.3), 0, 0.4)
                         + row("20:00:06", "x-line-6", 1, ago(0.2), 0, 0.3, ", no answer yet"))
        self.assertIn("6 calls among others stood open to their end", text)
        for k, count in (("a", 1), ("b", 1), ("c", 1), ("never", 1), ("-", 2)):
            self.assertIn(f"| {k} | {w.KINDS[k]} | {count} |", text)
        self.assertIn("| 20:00:03 | c | 2 | 9.0 | 1 | 8.6 | 3 of 9 | 0.4 |", text)

    def test_only_some_minutes_and_none_proves_nothing(self):
        text = row("20:00:01", "x-line-1", 1, "5.0 s before its end", 0, 5.1)
        self.assertIn("1 calls", self.told(text, "--from", "20:00:00", "--to", "20:01:00"))
        for journal, more in ((text, ("--from", "21:00:00")), ("nothing of it\n", ())):
            with self.assertRaises(SystemExit):
                self.told(journal, *more)

    def test_a_line_written_otherwise_is_no_zero(self):
        with self.assertRaises(SystemExit):
            self.told("20:00:01 line x, called among others: asked in some new way\n")


if __name__ == "__main__":
    unittest.main()
