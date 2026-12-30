#!/usr/bin/env python3
"""page_1.py and page_1_and_ten.py: which cases the page fails as it is written, and which sentence mends which."""
import unittest

import page_1
import page_1_and_ten
import when_to_ask as w

TEN = {
    "FIRST": {"others have talked for an hour, then a touch", "a full list, and then somebody in need"},
    "SAME": {"it's stroked for half a minute", "one hand, told in three words"},
    "RIGHT": {"it was told wrong, and that's put right", "put right before it was told", "two come in one look, and one is put right"},
    "TALK": {"a talk of ten sentences, each answered by the talk"},
    "RINGS": {"a timer rings, and they say thanks", "it woke them at seven, and nobody stirs"},
    "PAUSE": {"a full list, and then somebody in need"},
    "BROKE": {"its own words broke off"},
    "MATTERS": {"a cat, and the cup that stood at the edge"},
    "CLOSER": {"it wasn't sure, and nothing moves any more"},
    "ROOM_COMES": {"room for what it had kept"},
}


def fails(design):
    return {case.name for case in w.CASES if w.faults(case, *w.played(case, design()))}


class Page(unittest.TestCase):
    def test_as_it_is_written(self):
        self.assertEqual(fails(page_1.Design), set().union(*TEN.values()))

    def test_with_them_it_passes_and_without_one_just_its_cases_fail(self):
        self.assertEqual(fails(page_1_and_ten.Design), set())
        for name, cases in TEN.items():
            with self.subTest(name):
                self.assertEqual(fails(type("Without", (page_1_and_ten.Design,), {name: False})), cases)


if __name__ == "__main__":
    unittest.main()
