#!/usr/bin/env python3
"""page_2.py: which cases the page fails as it is written, and which change mends which. The long talk needs two of them."""
import unittest

import page_2
import when_to_ask as w

CHANGES = {
    "ONE_TALK": {"a talk of ten sentences, each answered by the talk"},
    "NO_ANSWER": {"they called, and no answer comes"},
    "BROKE": {"its own words broke off"},
    "LATER": {"whose voice it was, known with the next sentence", "the better reading means the same"},
    "REST": {"others have talked for an hour, then a touch", "a talk of ten sentences, each answered by the talk"},
    "WAITS_STAY": {"a touch comes between a wait and its hour"},
    "ROOM_COMES": {"room for what it had kept", "ten times no room for it, and then there is"},
    "FIRST_SEEN": {"it wakes, and the whole room is new"},
    "LIGHT": {"its own light has changed, and then a cup"},
    "CLOSER": {"it wasn't sure, and nothing moves any more"},
}


def fails(**changes):
    design = type("Changed", (page_2.Design,), changes)
    return {case.name for case in w.CASES if w.faults(case, *w.played(case, design()))}


class Page(unittest.TestCase):
    def test_as_it_is_written(self):
        self.assertEqual(fails(), set().union(*CHANGES.values()))

    def test_with_them_it_passes_and_without_one_just_its_cases_fail(self):
        for name, cases in {"": set(), **CHANGES}.items():
            with self.subTest(name):
                self.assertEqual(fails(**{one: one != name for one in CHANGES}), cases)


if __name__ == "__main__":
    unittest.main()
