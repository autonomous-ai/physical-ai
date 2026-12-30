#!/usr/bin/env python3
"""page_3.py: which cases the page fails as it is written, and which change mends which."""
import unittest

import page_3
import when_to_ask as w

CHANGES = {
    "RIGHT": {"it was told wrong, and that's put right", "two come in one look, and one is put right"},
    "ROOM_COMES": {"room for what it had kept", "ten times no room for it, and then there is"},
    "WAKING": {"it wakes, and the whole room is new"},
    "PLACE": {"a thought names a mug in a still room"},
}


def fails(**changes):
    design = type("Changed", (page_3.Design,), changes)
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
