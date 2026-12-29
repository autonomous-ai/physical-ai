"""python3 -B -I test_its_own_motors.py"""
import contextlib, importlib.util, io, json, math, os, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


M, D = load("motors", "its_own_motors.py"), load("day", "test_voice_among_people.py")


class Motors(unittest.TestCase):
    def day(self, scraps_move):
        """25 answers of 10 s. A joint turns fast for 0.6 s in each, at 4 s; a sound without a word begins there or at 7 s, a line with words at 8.5 s."""
        day = D.Day()
        for n in range(25):
            t = 100 + n * 20
            day.lamp(f"a{n}", t, t + 10, "some secret words")
            for line, at, words in ((f"noise{n}", t + (4.3 if scraps_move else 7), False), (f"you{n}", t + 8.5, True)):
                day.tell(at, "hearing/turn", line=line, state="speaking", since_us=int(at * D.S))
                day.tell(at + 0.4, "hearing/turn", line=line, state="pausing", since_us=int((at + 0.2) * D.S), words=words)
                day.tell(at + 0.6, "hearing/line", line=line, final=True, person_sure=90 if words else 3)
            where = 0.0
            for step in range(100):
                where += (0.1 if 40 <= step < 46 else 0.001 * (1 + math.sin(step * 7 + n))) / 1
                day.tell(t + step / 10, "body/joint_states", name=["pan", "tilt"], position=[where, 0.0], velocity=[], effort=[], commanded=[])
        return day

    def printed(self, day):
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                file.writelines(json.dumps(row) + "\n" for row in sorted(day.rows, key=lambda row: row["at"]))
            sys.argv = ["its_own_motors.py", folder]
            M.main()
        self.assertNotIn("secret", out.getvalue())
        return out.getvalue()

    def test_its_motors_and_not(self):
        text = self.printed(self.day(True))
        self.assertIn("\nITS MOTORS\n", text)
        self.assertIn("50 and more 0, less 25, not said 0", text)
        self.assertIn("| without a word | 25 | 25 | 1.00 | 25 |", text)
        self.assertIn("\nNOT ITS MOTORS\n", self.printed(self.day(False)))

    def test_somebody_whose_first_bit_had_no_word(self):
        """The voice stands still behind the sound, so their words begin over no voice: they count all the same."""
        day = D.Day()
        day.lamp("a", 100, 102, "some secret words")
        day.somebody("bit", 101.9, 102.1, words=False)
        day.tell(102.15, "hearing/turn", line="bit", state="ended", since_us=int(102.1 * D.S), words=False)
        self.assertIn("a second after it: 0 of 1", self.printed(day))
        day.somebody("rest", 102.7, 104)
        self.assertIn("a second after it: 1 of 1", self.printed(day))

    def test_too_few_and_no_joints(self):
        day = self.day(True)
        day.rows = [row for row in day.rows if row["t"] != "body/joint_states"]
        self.assertIn("NOT TO BE SAID", self.printed(day))
        self.assertEqual(M.verdict([0.6] * 20, [0.5]), "BETWEEN: not to be said")
        # People's lines come as it moves just as often: then it isn't the motors that are heard.
        self.assertEqual(M.verdict([0.7] * 20, [0.65]), "BETWEEN: not to be said")


if __name__ == "__main__":
    unittest.main()
