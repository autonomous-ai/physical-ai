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


THE_ROOM = {"room for what it had kept", "ten times no room for it, and then there is"}
THE_HOUR = {"back in ten minutes, and nobody comes", "back in ten minutes, nobody comes, and just that question is cut",
            "back in ten minutes, and the thinking is begun anew meanwhile"}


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
            ("small", False, {"a small light turns green"} | THE_ROOM),
            ("margin", 0, {"it creeps, and a skill waits for it", "it trembles, and a skill waits for it"}),
            ("like", "", {"a hand over the cup and away, twenty times", "the head turns: never looked there, then back"}),
            ("meant", False, {"its own words ended as meant, ten times", "its own words broke off", "a timer rings, and they say thanks",
                             "it woke them at seven, and nobody stirs", "a talk of ten sentences, each answered by the talk"}),
            ("talks", False, {"a talk of ten sentences, each answered by the talk"}),
            ("due", None, THE_HOUR),
            ("ends", "", {"back in ten minutes, and there they are", "a small light turns green, and they wait for it"}),
            ("lets_out", False, THE_ROOM),
            ("more", False, {"two halves", "the second half never comes", "something else while the second half is under way"}),
            ("half_of", "", {"one hand, told in three words", "a hand strokes it for half a minute", "two halves", "the second half never comes", "something else while the second half is under way"}),
            ("puts_right", "", {"put right before it was told", "it was told wrong, that's put right, and it had done nothing by it"}),
            ("waits_for", "", {"a small light turns green, and they wait for it"} | THE_HOUR),
        ]:
            with self.subTest(name):
                self.assertEqual(fails(w.AListOfWhatHappened, lambda fact: dataclasses.replace(fact, **{name: without})), cases)

    def test_told_is_what_stood_in_the_text_and_is_kept_on_disk(self):
        class Marks(w.AListOfWhatHappened):
            def ended(self, now, whole, unsure, stood):
                super().ended(now, whole, unsure, [fact.id for fact, _ in self.under_way])

        class Forgets(w.AListOfWhatHappened):
            def keeps(self):
                return {}, {}, set()

        self.assertEqual(fails(Marks), {"it fell out of the text"})
        self.assertEqual(fails(Forgets), {"the thinking is begun anew", "back in ten minutes, and the thinking is begun anew meanwhile"})

    def test_a_question_says_why_it_is_asked_and_nothing_that_is_over(self):
        class Bare(w.AListOfWhatHappened):
            def asks(self, now):
                ask = super().asks(now)
                return ask and (ask if ask.told else w.Ask([]))

        class All(w.AListOfWhatHappened):
            def stand(self):
                return [id for id in self.told if id not in {fact.id for fact, _ in self.under_way}]

        class Once(w.AListOfWhatHappened):
            def asks(self, now):
                ask = super().asks(now)
                for id in self.late if ask else []:
                    self.waits.pop(id, None)
                return ask

        self.assertEqual(fails(Bare), THE_HOUR)
        self.assertEqual(fails(Once), {"back in ten minutes, nobody comes, and just that question is cut", "just the question by which it looks up again is cut"})
        self.assertLessEqual({"it was told wrong, and that's put right", "one goes, another sits down"}, fails(All))

    def test_a_question_holds_no_more_than_it_can(self):
        class All(w.AtEachChange):
            def asks(self, now):
                return w.Ask(self.new) if len(self.new) > w.ROOM else None

        case = next(case for case in w.CASES if case.name == "others have talked for an hour, then a touch")
        with self.assertRaises(AssertionError):
            w.played(case, All())


if __name__ == "__main__":
    unittest.main()
