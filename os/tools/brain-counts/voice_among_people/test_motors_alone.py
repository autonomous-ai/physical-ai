"""python3 -B -I test_motors_alone.py"""
import contextlib, importlib.util, io, json, os, random, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


A, D = load("alone", "motors_alone.py"), load("day", "test_voice_among_people.py")


class Alone(unittest.TestCase):
    def said(self, wordless, worded=0, speaks=False, folded=False):
        """20 minutes. In each a joint turns at 40 degrees a second for 12 s. `wordless` and `worded`: of the lines, the share that begins in those 12 s."""
        dice, day, n = random.Random(3), D.Day(), 0
        where = 0.0
        for tenth in range(12_000):
            at = 100 + tenth / 10
            where += 0.07 if tenth % 600 < 120 else 0
            day.tell(at, "body/joint_states", name=["pan"], position=[where], velocity=[], effort=[], commanded=[])
            if speaks and tenth % 600 < 130:
                day.tell(at, "speaker/played", of="a", to=tenth + 1, start_us=1, end_us=2, level=0.3, **{"from": tenth})
        for minute in range(20):
            for words, share in ((False, wordless), (True, worded)):
                for _ in range(2):
                    at = 100 + minute * 60 + (dice.uniform(1, 11) if dice.random() < share else dice.uniform(14, 59))
                    if folded:
                        # Its ear is shut but for the 30 s from a move on, and there each second is like any other.
                        at = 100 + minute * 60 + dice.uniform(0, 30)
                    n += 1
                    day.somebody(f"l{n}", at, at + 0.2, words=words)
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                file.writelines(json.dumps(row) + "\n" for row in sorted(day.rows, key=lambda row: row["at"]))
            A.main([folder])
        self.assertNotIn("secret", out.getvalue())
        return out.getvalue().strip().splitlines()[-1]

    def test_what_it_says(self):
        self.assertEqual(self.said(0.8), "ITS EAR OPENS FOR ITS MOTORS")
        # A fifth of the time it moves, and a fifth of the lines begin then.
        self.assertEqual(self.said(0.2), "IT DOESN'T OPEN FOR ITS MOTORS")
        # Shut for half of each minute, always while it's still. By the whole minute lines would come twice as often as it moves.
        self.assertNotEqual(self.said(0, folded=True), "ITS EAR OPENS FOR ITS MOTORS")
        # Everybody's lines come as it moves: it may have moved for them.
        self.assertTrue(self.said(0.8, worded=0.8).startswith("NOT TO BE SAID"))
        # It spoke whenever it moved: nothing is left to see it by.
        self.assertTrue(self.said(0.8, speaks=True).startswith("NOT TO BE SAID: too few"))


if __name__ == "__main__":
    unittest.main()
