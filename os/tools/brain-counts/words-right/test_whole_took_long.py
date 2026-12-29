import contextlib, io, os, tempfile, unittest

import whole_took


class ByLength(unittest.TestCase):
    def test_a_long_line_and_a_short_one_stand_apart(self):
        row = lambda clock, long, took, how="": f"{clock} pai-hear: a whole line of {long} s{how}: connected 40 ms, sent 3 ms, answered {took - 44} ms, read 1 ms; {took} ms in all\n"
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "journal.txt")
            with open(path, "w") as out:
                out.write(row("10:00:01", 2.9, 600) + row("10:01:00", 1.0, 800) + row("10:02:00", 14.0, 2500) + row("10:03:00", 14.5, 1900, ", given up"))
            told = io.StringIO()
            with contextlib.redirect_stdout(told):
                whole_took.main([path])
        for part in ("| under 3 s | 2 | 0.70 | 0.80 | 0 |", "| 3 to 6 s | 0 | - | - | 0 |", "| 12 s and more | 1 | 2.50 | 2.50 | 1 |"):
            self.assertIn(part, told.getvalue())


if __name__ == "__main__":
    unittest.main()
