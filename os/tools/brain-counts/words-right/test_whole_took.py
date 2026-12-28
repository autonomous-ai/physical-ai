import io, os, tempfile, unittest
from contextlib import redirect_stdout

import whole_took as w

JOURNAL = """2026-12-29T01:09:40+0700 lamp pai-hear[1]: pai-hear: a whole line of 2.9 s: connected 40 ms, sent 3 ms, answered 610 ms, read 1 ms; 654 ms in all
Dec 29 01:09:45 lamp pai-hear[1]: pai-hear: a whole line of 3.1 s, not read: connected 40 ms, sent 3 ms, answered never, read never; 900 ms in all
Dec 29 01:09:46 lamp pai-hear[1]: pai-hear: a whole line of 3.1 s: connected 40 ms, sent 3 ms, answered 710 ms, read 1 ms; 754 ms in all
Dec 29 01:31:36 lamp pai-hear[1]: pai-hear: a whole line of 2.0 s: connected 900 ms, sent 3 ms, answered 710 ms, read 1 ms; 1614 ms in all
Dec 29 01:31:40 lamp pai-hear[1]: line l-1: said something else of a whole line
"""


class Took(unittest.TestCase):
    def test_a_second_try_and_a_slow_part_are_told_apart(self):
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "journal.txt")
            with open(path, "w") as out:
                out.write(JOURNAL)
            told = io.StringIO()
            with redirect_stdout(told):
                w.main([path, path, "--at", "01:09:43", "01:31:35", "02:00:00"])
        text = told.getvalue()
        self.assertIn("4 whole readings: read 3, not read 1 ; second tries 1", text)
        self.assertIn("| 1.2 s and more | 1 | 0.90 | 0.00 | 0.71 | 0.00 |", text)
        self.assertIn("{'connected': 1} ; second tries among them 0", text)
        self.assertIn("| 01:09:43 | 01:09:46 | 3.1 | read | yes | 0.75 |", text)
        self.assertIn("| 02:00:00 | none |", text)

    def test_nothing_read_is_no_result(self):
        with self.assertRaises(SystemExit):
            w.main([os.devnull])


if __name__ == "__main__":
    unittest.main()
