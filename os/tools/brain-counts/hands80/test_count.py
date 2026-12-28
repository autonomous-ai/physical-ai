"""In-memory accounting checks. No lamp, model download or corpus."""
from pathlib import Path
import subprocess
import tempfile
import unittest

import numpy as np

from count import ask, sample_indices
from report import GOALS, groups, longest, score


def record(label, hit=False):
    return {"label": label, "frames": [{"four": hit}] * 2}


class CountTest(unittest.TestCase):
    def test_different_exposures_no_duplicated_indices(self):
        for hz, length in [(8, 30), (10, 24), (15, 16), (30, 8)]:
            indices = sample_indices(hz, 30)
            self.assertEqual(len(indices), length)
            self.assertEqual(indices, sorted(set(indices)))
            self.assertLess(max(indices), 30)
            self.assertEqual(indices[::2], [round(i * hz / 4) for i in range(length // 2)])
        with self.assertRaises(ValueError):
            sample_indices(7, 30)

    def test_one_vote_per_clip_and_correct_kind(self):
        rows = [record(k, True) for k, n in GOALS.items() for _ in range(n)]
        self.assertEqual(score(groups(rows), "four"), (15, 40, 25))
        with self.assertRaises(ValueError):
            groups(rows[:-1])
        with self.assertRaises(ValueError):
            groups(rows + rows[-1:])
        rows[0]["frames"] = []
        with self.assertRaises(ValueError):
            groups(rows)

    def test_rust_bridge_with_no_face_and_with_no_palms(self):
        class EmptyPalm:
            def run(self, _outputs, _inputs):
                return np.zeros((2016, 18)), np.full(2016, -50.)

        with tempfile.TemporaryDirectory() as tmp:
            runner = Path(tmp) / "runner"
            subprocess.run(["rustc", "--edition", "2024", str(Path(__file__).with_name("runner.rs")),
                            "-o", str(runner)], check=True)
            with subprocess.Popen([str(runner)], stdin=subprocess.PIPE,
                                  stdout=subprocess.PIPE) as proc:
                frame = np.zeros((120, 160, 3), dtype=np.uint8)
                for tick, face in enumerate([(0.,) * 4, (55., 25., 25., 35.)]):
                    for mode in (b"B", b"W", b"0", b"T"):
                        result = ask(proc, {b"P": EmptyPalm()}, frame, face, tick, mode)
                        self.assertEqual(result, (0, 0, 0, 0, []))
                proc.stdin.close()
                self.assertEqual(proc.wait(timeout=5), 0)

    def test_missing_frame_breaks_streak(self):
        rows = [{"raised": i != 4} for i in range(9)]
        self.assertEqual(longest(rows, "raised"), 4)
        self.assertEqual(longest([{"raised": False}], "raised"), 0)


if __name__ == "__main__":
    unittest.main()
