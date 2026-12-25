"""The two scripts' own tests: python3 test_pages.py, with sdk/python/src on PYTHONPATH and websockets installed. No robot."""
import contextlib, io, os, runpy, sys, unittest
from unittest import mock

import pai

HERE = os.path.dirname(os.path.abspath(__file__))
DANCE = runpy.run_path(HERE + "/dance/scripts/dance.py")
SHOW = runpy.run_path(HERE + "/light-show/scripts/light_show.py")


class Robot:
    """Keeps what was asked, in order; `drops` is the gesture (counted from 1) it doesn't play."""

    def __init__(self, drops=0):
        self.did, self.drops, self.danced = [], drops, 0

    @contextlib.contextmanager
    def connect(self):
        yield self
        self.did.append("closed")

    def light(self, colour, level, **_):
        robot = self
        robot.did.append(colour)

        class Glow:
            release = lambda self: robot.did.append("given back")
            __enter__ = lambda self: self
            __exit__ = lambda self, *_: self.release()

        return Glow()

    def gesture(self, name, **_):
        self.danced += 1
        if self.danced == self.drops:
            raise pai.ServiceError("the body dropped it")
        self.did.append(name)


def run(script, robot, *words):
    with mock.patch.multiple(pai, connect=robot.connect, light=robot.light, gesture=robot.gesture), mock.patch("time.sleep"), \
            mock.patch("signal.signal"), contextlib.redirect_stdout(io.StringIO()):
        return script["main"](list(words))


class Pages(unittest.TestCase):
    def test_every_show_uses_the_robots_colours_and_never_flashes(self):
        for name, (level, seconds, colours) in SHOW["SHOWS"].items():
            self.assertLessEqual(set(colours), set(pai.client.COLOURS), name)
            self.assertGreaterEqual(seconds, 2, name)
            self.assertLessEqual(seconds * len(colours), 60, name)
            robot = Robot()
            self.assertIsNone(run(SHOW, robot, name))
            self.assertEqual(robot.did, [*colours, "given back", "closed"])

    def test_a_dance_is_of_the_mood_asked_for_and_twice_when_long(self):
        for mood, clips in DANCE["DANCES"].items():
            robot = Robot()
            self.assertIsNone(run(DANCE, robot, mood, "long"))
            light, first, second, *end = robot.did
            self.assertTrue(light == "warm" and first == second and first in clips, robot.did)
            self.assertEqual(end, ["given back", "closed"])

    def test_a_dance_that_is_cut_ends_there_and_says_so(self):
        robot = Robot(drops=1)
        self.assertIn("ended early", run(DANCE, robot, "long"))
        self.assertEqual(robot.did[:2], ["warm", "given back"])

    def test_a_word_it_does_not_know_asks_nothing_of_the_robot(self):
        for script, word in ((DANCE, "waltz"), (SHOW, "disco")):
            robot = Robot()
            self.assertIn(word, run(script, robot, word))
            self.assertEqual(robot.did, [])


if __name__ == "__main__":
    unittest.main()
