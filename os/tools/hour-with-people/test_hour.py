"""An hour in which everything is right counts as right, and one in which nothing happened, or too much, doesn't."""

import importlib.util
import os
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("hour", os.path.join(HERE, "hour.py"))
hour = importlib.util.module_from_spec(spec)
spec.loader.exec_module(hour)

MIN = 100_000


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
    rows = [(n * MIN + 1, "world/state", {"people": [{"known": n == 8}]}) for n in range(1, 33)]
    s = lambda n, at=0: n * MIN + 1000 + at
    rows += [event(s(1), "arrived"), said(s(1, 500))]
    for n, many in {2: 6, 3: 3, 7: 1, 9: 1, 14: 2, 15: 3, 16: 1, 17: 1, 19: 10, 23: 2, 24: 6, 28: 6, 29: 4}.items():
        rows += [said(s(n, 3000 * i), "h-1") for i in range(many)]
    for i in range(3):
        rows += [(s(4, 6000 * i), "controls/touch", {"source": "head", "gesture": "tap"}), act(s(4, 6000 * i + 50), "hm")]
        rows += stop(s(5, 20_000 * i)) + [event(s(11, 20_000 * i), "facing"), event(s(12, 20_000 * i + 700), "facing")]
        rows += [(s(30, 9000 * i), "act/request", {"action": {"kind": "stop"}}),
                 (s(30, 9000 * i + 400), "act/progress", {"kind": "move", "status": "stopped"})]
    rows += [(s(4, 30_000 + 6000 * i), "controls/touch", {"source": "head", "gesture": "stroke"}) for i in range(2)]
    rows += stop(s(6)) + stop(s(6, 20_000))
    rows += [event(s(8), "left"), event(s(8, 60_000), "arrived"), said(s(8, 61_000))]
    rows += [(s(20), "gate/senses", {"why": "slide"}), (s(20, 9000), "gate/senses", {"why": "slide"}), said(s(20, 20_000), "h-1")]
    rows += [(s(21), "gate/muted", {"muted": True, "reason": "sleep"}), (s(21, 9000), "gate/senses", {"why": "touched"})]
    rows += [act(s(22, 10_000 * i), "falling_asleep") for i in range(4)]
    rows += [(s(22, 31_000), "gate/muted", {"muted": True, "reason": "sleep"}), (s(22, 40_000), "gate/muted", {"muted": False})]
    rows += [(s(31, 9000 * i), "act/progress", {"kind": "move", "what": "nod", "status": "stopped", "why": "hand"}) for i in range(6)]
    began = {str(n): n * MIN for n in range(1, 33)} | {f"12.{i + 1}": s(12, 20_000 * i) for i in range(3)} | {"end": 33 * MIN}
    return sorted(rows, key=lambda row: row[0]), began


class AnHour(unittest.TestCase):
    def told(self, rows, began):
        return {n: how for n, how, _ in hour.count(rows, began)}

    def test_the_page_has_every_step_once_and_in_time(self):
        steps = hour.steps()
        self.assertEqual([step["n"] for step in steps], list(range(1, 33)))
        self.assertEqual([step["at_s"] for step in steps], sorted(step["at_s"] for step in steps))
        self.assertTrue(all(step["right"] and step["row"] for step in steps))
        self.assertEqual(steps[10]["at_s"], 600, "whoever has ten minutes has done ten steps")

    def test_a_good_hour_has_nothing_wrong(self):
        told = self.told(*good())
        self.assertEqual([n for n, how in told.items() if how == "WRONG"], [])
        self.assertEqual(set(range(1, 33)) - set(told), {26, 27, 32})

    def test_a_dead_lamp_is_right_only_where_silence_is(self):
        _, began = good()
        rows = [(n * MIN + 1, "world/state", {"people": []}) for n in range(1, 33)]
        self.assertEqual([n for n, how in self.told(rows, began).items() if how == "right"], [13, 18])
        self.assertEqual({how for how in self.told([], began).values()}, {"WRONG"})

    def test_a_lamp_that_does_too_much_is_wrong(self):
        rows, began = good()
        for n in range(1, 33):
            rows += [event(n * MIN + 50_000, "facing"), event(n * MIN + 50_001, "arrived"), said(n * MIN + 50_002), said(n * MIN + 50_003, "h-2")]
        told = self.told(sorted(rows, key=lambda row: row[0]), began)
        self.assertEqual([n for n in (1, 8, 11, 12, 13, 14, 17, 18) if told[n] != "WRONG"], [])


if __name__ == "__main__":
    unittest.main()
