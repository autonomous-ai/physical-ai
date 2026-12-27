"""An hour in which everything is right counts as right, and one in which nothing happened, or too much, doesn't."""

import importlib.util
import os
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("hour", os.path.join(HERE, "hour.py"))
hour = importlib.util.module_from_spec(spec)
spec.loader.exec_module(hour)

MIN = 100_000
STEPS = range(1, 35)


def stop(at):
    return [(at, "act/request", {"action": {"kind": "stop", "what": "voice"}}), (at + 300, "voice/state", {"state": "resting"})]


def act(at, what):
    return (at, "act/request", {"action": {"kind": "act", "what": what}})


def said(at, answers=None):
    return (at, "voice/line", {"by": "lamp", "answers": answers})


def event(at, kind):
    return (at, "world/events", {"kind": kind})


def good():
    """Each step begins at its number times `MIN`."""
    rows = [(n * MIN + 1, "world/state", {"people": [{"known": n in (8, 15, 16)}]}) for n in STEPS]
    s = lambda n, at=0: n * MIN + 1000 + at
    rows += [event(s(1), "arrived"), said(s(1, 500))]
    many = {2: 3, 7: 2, 9: 1, 10: 1, 13: 6, 14: 10, 15: 1, 16: 1, 17: 1, 18: 6, 19: 3, 20: 1, 25: 4, 26: 1, 27: 6, 29: 6, 30: 4}
    for n, answers in many.items():
        rows += [said(s(n, 3000 * i), "h-1") for i in range(answers)]
    rows += [said(s(3, 22_000)), said(s(3, 45_000)), said(s(17, 61_000))]
    for i in range(3):
        rows += [(s(4, 6000 * i), "controls/touch", {"source": "head", "gesture": "tap"}), act(s(4, 6000 * i + 50), "hm")]
        # Told from its sound, and once more from its word.
        rows += stop(s(5, 20_000 * i)) + stop(s(5, 20_000 * i + 700)) + [event(s(11, 20_000 * i), "facing"), event(s(12, 20_000 * i + 700), "facing")]
        rows += [(s(31, 9000 * i), "act/request", {"action": {"kind": "stop"}}),
                 (s(31, 9000 * i + 400), "act/progress", {"kind": "move", "status": "stopped"})]
    rows += [(s(4, 30_000 + 6000 * i), "controls/touch", {"source": "head", "gesture": "stroke"}) for i in range(2)]
    rows += stop(s(6)) + stop(s(6, 20_000))
    for n in (8, 15, 16):
        rows += [event(s(n), "left"), event(s(n, 60_000), "arrived"), said(s(n, 61_000))]
    rows += [(s(22), "gate/senses", {"why": "slide"}), (s(22, 9000), "gate/senses", {"why": "slide"}), said(s(22, 20_000), "h-1")]
    rows += [(s(23), "gate/muted", {"muted": True, "reason": "sleep"}), (s(23, 9000), "gate/senses", {"why": "touched"})]
    rows += [act(s(24, 10_000 * i), "falling_asleep") for i in range(4)]
    rows += [(s(24, 31_000), "gate/muted", {"muted": True, "reason": "sleep"}), (s(24, 40_000), "gate/muted", {"muted": False})]
    rows += [(s(32, 9000 * i), "act/progress", {"kind": "move", "what": "nod", "status": "stopped", "why": "hand"}) for i in range(6)]
    began = {str(n): n * MIN for n in STEPS} | {f"12.{i + 1}": s(12, 20_000 * i) for i in range(3)} | {"end": 35 * MIN}
    return sorted(rows, key=lambda row: row[0]), began


class AnHour(unittest.TestCase):
    def told(self, rows, began):
        return {n: how for n, how, _ in hour.count(rows, began)}

    def test_the_page_has_every_step_once_and_in_time(self):
        steps = hour.steps()
        self.assertEqual([step["n"] for step in steps], list(STEPS))
        self.assertEqual([step["at_s"] for step in steps], sorted(step["at_s"] for step in steps))
        self.assertTrue(all(step["right"] and step["row"] for step in steps))
        self.assertEqual(steps[10]["at_s"], 600, "whoever has ten minutes has done ten steps")

    def test_a_good_hour_has_nothing_wrong(self):
        told = self.told(*good())
        self.assertEqual([n for n, how in told.items() if how == "WRONG"], [])
        self.assertEqual(set(STEPS) - set(told), {28, 33, 34})

    def test_a_dead_lamp_is_right_only_where_silence_is(self):
        _, began = good()
        rows = [(n * MIN + 1, "world/state", {"people": []}) for n in STEPS]
        self.assertEqual([n for n, how in self.told(rows, began).items() if how == "right"], [21])
        self.assertEqual({how for how in self.told([], began).values()}, {"WRONG"})

    def test_a_lamp_that_does_too_much_is_wrong(self):
        rows, began = good()
        for n in STEPS:
            rows += [event(n * MIN + 50_000, "facing"), event(n * MIN + 50_001, "arrived"), said(n * MIN + 50_002), said(n * MIN + 50_003, "h-2")]
        told = self.told(sorted(rows, key=lambda row: row[0]), began)
        self.assertEqual([n for n in (1, 3, 11, 12, 17, 18, 20, 21, 22) if told[n] != "WRONG"], [])


if __name__ == "__main__":
    unittest.main()
