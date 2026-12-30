"""python3 -B test_how_it_stood.py: made-up lines and poses alone."""
import contextlib, io, json, math, random, sys, tempfile, unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import how_it_stood as H
from test_the_other_lamp import AT, ITS


def hour(pose_of, lines=60, runs=6):
    """Its lines, a minute apart; numbers in runs, every third run the lesser one. `pose_of(lesser, n)` is the base's angle."""
    rows = []
    for n in range(lines):
        lesser, at = (n // runs) % 3 == 2, AT + 60_000 * n
        for more in (-900, 0, 900):
            rows.append(dict(t=H.POSE, at=at + more, b=dict(name=["base_yaw", "head_pitch"], position=[math.radians(pose_of(lesser, n)), 0.1])))
        rows.append(dict(t="hearing/line", at=at + 1_250, b=dict(line=f"l{n}", final=True, words=ITS, start_us=1, sound=dict(for_ms=2_500, voice=9 if lesser else 7))))
    return rows


class Stood(unittest.TestCase):
    def says(self, rows):
        with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file, contextlib.redirect_stdout(io.StringIO()) as out:
            file.write("".join(json.dumps(row) + "\n" for row in rows))
            file.flush()
            mark = H.show(*H.read([file.name]))
        self.assertNotIn("thoughts", out.getvalue())
        return mark, out.getvalue()

    def test_the_pose_goes_with_the_number_or_not(self):
        dice = random.Random(3)
        mark, out = self.says(hour(lambda lesser, n: (60 if lesser else -10) + dice.uniform(-8, 8)))
        self.assertEqual(mark, "GOES WITH HOW IT STOOD")
        self.assertIn("| base_yaw | -1", out)
        self.assertEqual(self.says(hour(lambda lesser, n: dice.uniform(-60, 60)))[0], "NOT SHOWN")
        self.assertEqual(self.says(hour(lambda lesser, n: 5))[0], "NOT SHOWN")

    def test_a_pose_that_only_changes_slowly_isnt_taken_for_the_cause(self):
        """It wanders by itself, in runs as the numbers do: over many hours it says so in few, and shuffling names would in many."""
        said = 0
        for seed in range(60):
            dice, at, path = random.Random(seed), 0, []
            for _ in range(60):
                at = 0.93 * at + dice.gauss(0, 12)
                path.append(at)
            said += self.says(hour(lambda lesser, n: path[n]))[0] == "GOES WITH HOW IT STOOD"
        self.assertLessEqual(said, 7)

    def test_too_few(self):
        self.assertEqual(self.says(hour(lambda lesser, n: 5, lines=18))[0], "TOO FEW")


if __name__ == "__main__":
    unittest.main()
