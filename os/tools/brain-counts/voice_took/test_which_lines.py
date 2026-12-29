"""python3 -B -I test_which_lines.py"""
import importlib.util, os, unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


W = load("which_lines")
WALL, S = 1_798_000_000_000, 1_000_000


def turn(line, state, at):
    return at, "hearing/turn", {"line": line, "state": state, "since_us": int(at * S)}


def day(heard, more, asker={"voice": 4, "sure": 99}):
    """An answer asked for at 10 s, its sound there at 10.3 s; the asker's voice is 4."""
    us = lambda at: int(at * S)
    rows = [(9.0, "hearing/line", {"line": "l-1", "final": True, "words": "x", "sound": asker}), (9.9, "mind/decision", {"id": "d-1", "cause": "line", "cause_id": "l-1"}),
            (10.3, "voice/saying", {"of": "d-1-s1", "at": 0, "words": "x", "from": 0}),
            (heard, "act/progress", {"id": "d-1-s1", "kind": "speech", "status": "started", "cause": "d-1", "at_us": us(heard), "took_ms": round((heard - 10) * 1000)}), *more]
    return W.look([(WALL + round(at * 1000), topic, body) for at, topic, body in rows])


def line(at, sure=None, voice=None, known=99):
    sound = {} if voice is None else {"sound": {"voice": voice, "sure": known}}
    return at, "hearing/line", {"line": "l-2", "final": False, "words": "y", "person_sure": sure, **sound}


def judged(at, to_it):
    return at, "call/verdict", {"line": "l-2", "settled": True, "called": {"open": to_it}, "at_us": int(at * S)}


class Which(unittest.TestCase):
    def late(self, *more, **asker):
        lines, found = day(12.4, [turn("l-2", "speaking", 10.2), turn("l-2", "ended", 10.8), judged(12.3, False), *more], **asker)
        return {way: round(ms, -2) for way, ms in found[0]["late"].items()}

    def test_what_each_fact_would_have_saved(self):
        self.assertEqual(self.late(line(10.9, 90, 4)), {"what was": 2400, "as it is": 2300, "a noise": 2300, "another's voice": 2300, "either": 2300})
        self.assertEqual(self.late(line(10.9, 12, 4)), {"what was": 2400, "as it is": 2300, "a noise": 900, "another's voice": 2300, "either": 900})
        self.assertEqual(self.late(line(10.9, 90, 7)), {"what was": 2400, "as it is": 2300, "a noise": 2300, "another's voice": 900, "either": 900})
        # A guess is no other voice.
        self.assertEqual(self.late(line(10.9, 90, 7, known=60))["either"], 2300)
        # A second line begins before the first is let go of, and is waited for in its turn.
        second = [(10.7, "hearing/turn", {"line": "l-3", "state": "speaking", "since_us": int(10.7 * S)}), (11.6, "call/verdict", {"line": "l-3", "settled": True, "called": {"open": False}, "at_us": int(11.6 * S)})]
        self.assertEqual(self.late(line(10.9, 12, 4), *second)["a noise"], 1600)

    def test_a_build_that_does_not_say_how_sure(self):
        """There each number counts. In one that says it elsewhere, absent is that nobody knows."""
        told = (10.9, "hearing/line", {"line": "l-2", "final": False, "words": "y", "person_sure": 90, "sound": {"voice": 7}})
        self.assertEqual(self.late(told, asker={"voice": 4})["another's voice"], 900)
        self.assertEqual(self.late(told)["another's voice"], 2300)

    def test_the_harm(self):
        lines, found = day(12.4, [turn("l-2", "speaking", 10.2), turn("l-2", "ended", 10.8), judged(12.3, True), line(10.9, 12, 7)])
        out = []
        W.tell(lines, found, out.append)
        self.assertIn("the harm: 1 lines for the lamp; 1 with a word of the ears, a noise by it 1", out[-2])
        self.assertIn("another's voice by its number 1, a noise 1", out[-1])


if __name__ == "__main__":
    unittest.main()
