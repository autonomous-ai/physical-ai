"""python3 -B -I test_and_the_rest.py"""
import contextlib, importlib.util, io, json, os, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


R, D = load("rest", "and_the_rest.py"), load("day", "test_voice_among_people.py")
STORY = "Once a goat lived upon a very high roof"           # 32 letters; "Once a goat" are 9
REST = "lived upon a very high roof"


class Rest(unittest.TestCase):
    def day(self, build=lambda day: None, why="user_interrupted", status="stopped", heard=9):
        """Asked at 5 s, told from 10 to 13, and broken off there."""
        day = D.Day()
        day.somebody("ask", 5, 8, lamp=True)
        day.lamp("a", 10, 13, STORY, line="ask", stopped=why)
        day.rows = [dict(row, b=dict(row["b"], status=status, heard=heard)) if row["t"] == "act/progress" else row for row in day.rows]
        build(day)
        return day

    def one(self, *args, **more):
        _, [found] = R.broken([(row["at"], row["t"], row["b"]) for row in self.day(*args, **more).rows])
        return found["by"], found["rest"], found["came"] and (round(found["came"][0], 1), found["came"][1])

    def test_by_whom(self):
        self.assertEqual(self.one(), (R.NOBODY, 6, None))
        self.assertEqual(self.one(status="failed", why="lost"), (R.FAULT, 6, None))
        self.assertEqual(self.one(why="stopped")[0], R.STOP)
        self.assertEqual(self.one(lambda day: day.somebody("x", 12, 13.5, lamp=True))[0], R.TO_IT)
        self.assertEqual(self.one(lambda day: day.somebody("x", 12, 13.5, lamp=False))[0], R.TO_OTHERS)
        self.assertEqual(self.one(lambda day: day.somebody("x", 12, 13.5, words=False))[0], R.SOUND)
        # Over before it began, or begun behind its end: it had nothing to do with it.
        self.assertEqual(self.one(lambda day: day.somebody("x", 8.5, 9.5, lamp=False))[0], R.NOBODY)
        self.assertEqual(self.one(lambda day: day.somebody("x", 14, 15, lamp=False))[0], R.NOBODY)
        # Whoever had asked goes on.
        self.assertEqual(self.one(lambda day: day.tell(12, "hearing/turn", line="ask", state="resumed", since_us=12 * D.S))[0], R.TO_IT)
        # A wait is one, by the verdict on its line.
        self.assertEqual(self.one(lambda day: (day.somebody("x", 12, 13.5), day.tell(13.7, "call/verdict", line="x", settled=True, kind="pause", called={"open": True})))[0], R.STOP)

    def test_did_the_rest_come(self):
        self.assertEqual(self.one(lambda day: day.lamp("b", 15, 17, REST))[2], (2.0, False))
        # Whole once more is the rest, too; other words aren't, nor what comes after two minutes.
        self.assertEqual(self.one(lambda day: day.lamp("b", 15, 17, STORY))[2], (2.0, False))
        self.assertIsNone(self.one(lambda day: day.lamp("b", 15, 17, "It is ten past twelve and very warm"))[2])
        self.assertIsNone(self.one(lambda day: day.lamp("b", 140, 143, REST))[2])
        asked = lambda day: (day.somebody("go on", 14, 15, lamp=True), day.lamp("b", 16, 18, REST, line="go on"))
        self.assertEqual(self.one(asked)[2], (3.0, True))
        # Tried again and cut again: only what was heard of it counts (Customize). Seven of ten of six words are five.
        def again(heard, status="stopped"):
            def build(day):
                day.lamp("b", 15, 17, REST)
                day.rows = [dict(row, b=dict(row["b"], status=status, heard=heard)) if row["t"] == "act/progress" and row["b"]["cause"] == "d-b" else row for row in day.rows]
            return build
        self.assertIsNone(self.one(again(10))[2])                          # "lived upon a"
        self.assertEqual(self.one(again(18))[2], (2.0, False))             # "lived upon a very high"
        self.assertIsNone(self.one(again(17))[2])                          # the fifth not to its end
        # In two parts of one saying: "lived upon a" and "very high roof".
        def parts(day):
            day.lamp("b", 15, 17, REST, asks=2)
            words = iter(["lived upon a", "very high roof"])
            for row in day.rows:
                if row["t"] == "voice/saying" and row["b"]["of"].startswith("d-b"):
                    row["b"]["words"] = next(words)
        self.assertEqual(self.one(parts)[2], (2.0, False))
        untold = lambda day: (day.lamp("b", 15, 17, REST), setattr(day, "rows", [row for row in day.rows if not (row["t"] == "act/progress" and row["b"]["cause"] == "d-b")]))
        self.assertIsNone(self.one(untold)[2])                             # nobody told how it ended
        # Heard but for two words: nothing worth telling is left.
        self.assertEqual(self.one(heard=23)[1:], (2, None))

    def test_what_was_said_whole_is_no_case(self):
        day = D.Day()
        day.somebody("ask", 5, 8, lamp=True)
        day.lamp("a", 10, 13, STORY, line="ask")
        day.lamp("b", 20, 23, STORY, stopped="user_interrupted")            # by itself: nobody had asked
        self.assertEqual(R.broken([(row["at"], row["t"], row["b"]) for row in day.rows]), (1, []))

    def test_the_bar(self):
        numbers = iter(range(99))
        one = lambda by, came=None, rest=6, answer=None: ("run", {"answer": answer or f"d-{next(numbers)}", "clock": "20:00:00", "by": by, "rest": rest, "came": came, "sounded": 3.0, "why": "x"})
        def says(all_, *found):
            with contextlib.redirect_stdout(io.StringIO()) as out:
                verdict = R.report(all_, list(found))
            return verdict, out.getvalue()
        lost = one(R.SOUND)
        self.assertEqual(says(49, lost)[0], "too few")
        self.assertEqual(says(50, lost)[0], "HELD")
        self.assertEqual(says(99, lost, one(R.SOUND))[0], "MISSED")
        self.assertIn("a sound with no word: 3, worth a piece", says(99, lost, one(R.SOUND), one(R.SOUND))[1])
        # One answer in two parts, both cut: two lines, and one answer.
        verdict, text = says(50, one(R.SOUND, answer="a"), one(R.NOBODY, answer="a"))
        self.assertEqual(verdict, "HELD")
        self.assertIn("not said to their end: 1, in 2 parts", text)
        self.assertIn("never came: 1 of 50", text)
        # Whoever says stop wants none, and to a line for the lamp the mind decides.
        self.assertEqual(says(50, *[one(R.STOP)] * 9, *[one(R.TO_IT)] * 9, one(R.SOUND, (2.0, False)), one(R.FAULT, rest=2))[0], "HELD")

    def test_it_prints_no_word(self):
        day = self.day(lambda day: day.somebody("secret-line", 12, 13.5, lamp=False))
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                file.writelines(json.dumps(row) + "\n" for row in sorted(day.rows, key=lambda row: row["at"]))
            sys.argv = ["and_the_rest.py", folder]
            R.main()
        for word in ("secret", "goat", "roof"):
            self.assertNotIn(word, out.getvalue())
        self.assertIn("by a line for somebody else (user_interrupted); 6 words left: never came", out.getvalue())
        self.assertIn("1 of 1: too few", out.getvalue())

    def test_two_runs_of_one_name(self):
        """`run-0/bus.jsonl run-1/bus.jsonl` with the same ids are two answers (Customize)."""
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            names = [os.path.join(folder, f"run-{n}", "bus.jsonl") for n in range(2)]
            for name in names:
                os.mkdir(os.path.dirname(name))
                with open(name, "w") as file:
                    file.writelines(json.dumps(row) + "\n" for row in sorted(self.day().rows, key=lambda row: row["at"]))
            sys.argv = ["and_the_rest.py", *names]
            R.main()
        self.assertIn("not said to their end: 2, in 2 parts", out.getvalue())
        self.assertIn("never came: 2 of 2", out.getvalue())


if __name__ == "__main__":
    unittest.main()
