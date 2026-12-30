#!/usr/bin/env python3
"""when_to_ask.py: every case can be passed, and each is failed by a design that lacks just what it asks for."""
import dataclasses
import unittest

import when_to_ask as w


def fails(design, change=lambda fact: fact):
    """The cases a design fails, with each fact told to it as `change` makes it."""

    class Told(design):
        def knows(self, now, fact):
            super().knows(now, change(fact))

    return {case.name for case in w.CASES if w.faults(case, *w.played(case, Told()))}


class Cases(unittest.TestCase):
    def test_one_design_passes_them_all(self):
        self.assertEqual(fails(w.AListOfWhatHappened), set())

    def test_no_simple_one_does(self):
        self.assertEqual(len(fails(w.ByTheClock)), len(w.CASES))
        self.assertIn("a visitor while it's busy", fails(w.NowAgainstBefore))
        self.assertIn("cut, and then stillness", fails(w.NowAgainstBefore))
        self.assertIn("it leans to and fro", fails(w.AtEachChange))

    def test_each_word_of_a_sense_is_needed(self):
        """Without it the same design fails, and only the cases that are about it."""
        for name, without, cases in [
            ("sways", False, {"it leans to and fro", "something real while it sways", "sounds, and no word in them"}),
            ("small", False, {"a small light turns green", "room for what it had kept"}),
            ("margin", 0, {"it creeps", "it trembles"}),
            ("like", "", {"a hand over the cup and away, twenty times", "the head turns: never looked there, then back"}),
            ("meant", False, {"its own words ended as meant, ten times", "its own words broke off"}),
            ("worded", False, {"only its own words are others"}),
            ("due", None, {"back in ten minutes, and nobody comes"}),
            ("ends", "", {"back in ten minutes, and there they are"}),
            ("lets_out", False, {"room for what it had kept"}),
            ("more", False, {"two halves", "the second half never comes", "something else while the second half is under way"}),
            ("half_of", "", {"two halves", "the second half never comes", "something else while the second half is under way"}),
            ("puts_right", "", {"put right before it was told"}),
            ("waits_for", "", {"a small light turns green, and they wait for it", "back in ten minutes, and nobody comes"}),
        ]:
            with self.subTest(name):
                self.assertEqual(fails(w.AListOfWhatHappened, lambda fact: dataclasses.replace(fact, **{name: without})), cases)

    def test_told_is_what_stood_in_the_text_and_is_kept_on_disk(self):
        class Marks(w.AListOfWhatHappened):
            def ended(self, now, whole, unsure, stood):
                super().ended(now, whole, unsure, [fact.id for fact, _ in self.under_way])

        class Forgets(w.AListOfWhatHappened):
            def keeps(self):
                return {}

        self.assertEqual(fails(Marks), {"it fell out of the text"})
        self.assertEqual(fails(Forgets), {"the thinking is begun anew"})

    def test_a_question_holds_no_more_than_it_can(self):
        class All(w.AtEachChange):
            def asks(self, now):
                told, self.new = self.new, []
                return w.Ask(told) if told else None

        case = next(case for case in w.CASES if case.name == "more than one question holds")
        with self.assertRaises(AssertionError):
            w.played(case, All())


if __name__ == "__main__":
    unittest.main()
