import io, json, os, random, tempfile, unittest
from contextlib import redirect_stdout

import paired_wait as w

NAMES = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty".split()


def evening(folder, waits, skip=(), typed=False):
    """A question for each of `waits`: its words stood that many ms after its clip and its line was over 200 ms later."""
    os.mkdir(folder)
    with open(folder + "/cases.jsonl", "w") as out:
        for n, wait in enumerate(waits):
            at, line = 1_000_000 + 60_000 * n, f"l{n}"
            end = at + 2_000
            turn = lambda ms, state, **more: {"at": ms, "t": "hearing/turn", "b": {"line": line, "state": state, **more}}
            events = [turn(at + 100, "speaking"), turn(end + 50, "pausing", since_us=1), {"at": end + wait, "t": "hearing/line", "b": {"line": line, "words": f"What is {NAMES[n]}?", "final": True}}, turn(end + wait + 200, "ended")]
            said = [{"from": at, "to": end, "words": f"what is {NAMES[n]}", "voice": "Moira"}] + ([{"from": end + 9_000, "to": end + 9_100, "words": "write a poem", "voice": "in writing"}] if typed else [])
            out.write(json.dumps({"id": f"q-{n}", "said": said, "events": [] if n in skip else events}) + "\n")


class Beside(unittest.TestCase):
    def told(self, before, after, **more):
        with tempfile.TemporaryDirectory() as folder:
            evening(folder + "/a", before)
            evening(folder + "/b", after, **more)
            told = io.StringIO()
            with redirect_stdout(told):
                w.main([folder + "/a", folder + "/b"])
        return told.getvalue()

    # Some questions are slow on every evening, by themselves.
    SLOW = [300 + 90 * n for n in range(20)]

    def test_the_same_question_against_itself(self):
        text = self.told(self.SLOW, [ms - 100 - n % 3 for n, ms in enumerate(self.SLOW)], typed=True)
        self.assertRegex(text, r"\| b \| the words \| 20 of 20 \| 1\.1\d s \| 1\.0\d \| -0\.10 \| -0\.10 to -0\.10 \| 20, 0 \| \*\*quicker\*\* \|")
        self.assertRegex(text, r"\| b \| it is over \| 20 of 20 \| 1\.3\d s \| 1\.2\d \| -0\.10 .*\*\*quicker\*\*")

    def test_one_that_only_wavers_is_chance_and_one_not_heard_is_left_out(self):
        text = self.told(self.SLOW, [ms + (150 if n % 2 else -150) for n, ms in enumerate(self.SLOW)], skip=(3,))
        self.assertRegex(text, r"\| b \| the words \| 19 of 20 .*\*\*chance\*\*")

    def test_a_few_questions_say_nothing(self):
        self.assertIn("under 10 of 5 | | | | | | says nothing |", self.told(self.SLOW[:5], self.SLOW[:5]))

    def test_the_same_build_twice_is_seldom_called_quicker(self):
        draw, wrong = random.Random(2), 0
        w.DRAWS, kept = 400, w.DRAWS
        for _ in range(200):
            own = [draw.lognormvariate(6.2, .5) for _ in range(32)]
            a, b = ({n: ms * draw.lognormvariate(0, .25) for n, ms in enumerate(own)} for _ in range(2))
            got = w.beside(a, b)
            wrong += got["high"] < 0 or got["low"] > 0
        w.DRAWS = kept
        self.assertLess(wrong, 20, "of 200")


if __name__ == "__main__":
    unittest.main()
