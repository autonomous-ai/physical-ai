import io, unittest
from contextlib import redirect_stdout
from unittest import mock

import live_right as r


def play(how, right, n, voice="Ava", lines=1):
    said = f"Hey Lamp, count to {n}."
    heard = said if right else "Hey Lamp, count two and more."
    ways = [(said, "parakeet", "coming"), (heard, "nova", "better")] if how == "whole" else [(heard, "nova", "at a pause"), (heard, "nova", "at its end")]
    return dict(voice=voice, said=said, kind="a call", lines=lines, nova=(heard, 1), ways=ways, at=0)


class LiveRight(unittest.TestCase):
    def told(self, plays):
        told = io.StringIO()
        with mock.patch.object(r, "lists", lambda paths: [("a", "f")]), mock.patch.object(r, "played", lambda name, file: iter(plays)), redirect_stdout(told):
            r.main(["folder"])
        return told.getvalue()

    def test_live_against_whole_and_the_same_words_both_ways(self):
        plays = [play("live", n >= 6, n) for n in range(60)] + [play("whole", n >= 3, n) for n in range(60)] + [play("live", True, 3, lines=2)]
        text = self.told(plays)
        for part in ("121 played lines, 60 heard live", "| called by its name | 54 of 60 (90) | 57 of 60 (95) |", "both ways: 60; right more often live 0, whole 3, the same 57", "AS GOOD"):
            self.assertIn(part, text)
        self.assertIn("WORSE", self.told([play("live", n >= 7, n) for n in range(60)] + [play("whole", True, n) for n in range(60)]))

    def test_too_few(self):
        self.assertIn("it says nothing", self.told([play("live", True, 1), play("whole", True, 1)]))


if __name__ == "__main__":
    unittest.main()
