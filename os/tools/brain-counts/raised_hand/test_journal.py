import gzip
from pathlib import Path
import tempfile
import unittest

from journal import from_file, total


def report(palms, hands, said="none", failures="none"):
    return (f"unit[42]: pai-eyes: hands: 4 of 7 looks searched, {palms} palms, {hands} hands; "
            f"gestures said: {said}; NPU failures: {failures}; CPU a searching look p50 0.1 ms")


class Journal(unittest.TestCase):
    def test_bounds_per_interval(self):
        c = total([report(7, 5), report(1, 1, "raised_hand 2", "palm out of time 1, hand busy 2")])
        self.assertEqual((c["reports"], c["looks"], c["searched"]), (2, 14, 8))
        self.assertEqual((c["palms"], c["hands"], c["raised"]), (8, 6, 2))
        self.assertEqual((c["palm out of time"], c["hand busy"]), (1, 2))
        self.assertEqual((c["searches without palm min"], c["searches without palm max"]), (3, 3))
        self.assertEqual((c["searches without hand min"], c["searches without hand max"]), (3, 4))

    def test_saved_journal(self):
        data = (report(1, 1) + "\n").encode()
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "journal"
            for raw in (data, gzip.compress(data)):
                path.write_bytes(raw)
                self.assertEqual(from_file(path)["hands"], 1)

    def test_other_and_damaged(self):
        c = total(["unrelated", "pai-eyes: hands: truncated", report(9, 3), report(1, 2),
                   report(1, 1, failures="hand unlisted 3")])
        self.assertEqual((c["unreadable"], c["reports"], c["hand other"]), (3, 1, 3))
        self.assertNotIn("unlisted", str(c))


if __name__ == "__main__":
    unittest.main()
