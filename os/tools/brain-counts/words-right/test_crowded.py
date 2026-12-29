import io, os, tempfile, unittest
from contextlib import redirect_stdout

import crowded


def row(end, long, took, how=""):
    clock = f"{int(end // 3600):02}:{int(end // 60 % 60):02}:{end % 60:06.3f}"
    return f"2026-12-29T{clock}+0700 lamp pai-hear[1]: pai-hear: a whole line of {long} s{how}: connected 40 ms, sent 3 ms, answered {took - 44} ms, read 1 ms; {took} ms in all\n"


class Crowded(unittest.TestCase):
    def told(self, rows):
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "journal.txt")
            with open(path, "w") as out:
                out.write("".join(rows))
            told = io.StringIO()
            with redirect_stdout(told):
                crowded.main([path])
            return told.getvalue()

    def rooms(self, slow):
        """Twenty lines by themselves, and twenty with three beside them that nobody waits for."""
        alone = [row(36_000 + 60 * n, 2.0, 1_000) for n in range(20)]
        many = [line for n in range(20) for line in [row(40_000 + 60 * n, 2.0, slow)] + [row(40_000 + 60 * n + 0.1, 14.0, slow + 200 + m, ", given up") for m in range(3)]]
        return self.told(alone + many)

    def test_those_beside_it_count_given_up_or_not(self):
        text = self.rooms(1_500)
        self.assertIn("100 whole readings, 40 of them read", text)
        self.assertIn("| under 3 s | 1.00 (20) | - | 1.50 (20) |", text)
        self.assertIn("+0.50 s in the middle against alone: THEY SLOW EACH OTHER", text)
        self.assertIn("THEY DON'T", self.rooms(1_100))

    def test_too_few_say_nothing(self):
        self.assertIn("fewer than 20", self.told([row(36_000, 2.0, 1_000), row(36_000.4, 2.0, 900)]))
        with self.assertRaises(SystemExit):
            self.told(["nothing\n"])


if __name__ == "__main__":
    unittest.main()
