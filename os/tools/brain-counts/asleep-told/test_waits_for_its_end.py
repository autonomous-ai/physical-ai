"""Four made-up lines to a sleeping lamp: one over at once, one that a television keeps open, one that was for nobody, one "stop"."""
import unittest
from waits_for_its_end import lines

ASLEEP, OPENED, AWAKE = {"open": False, "why": "put_to_sleep"}, {"open": True, "why": "like_its_name"}, {"open": True}


def said(at, id, name_ms, over_ms, called, kind="start"):
    final = {"line": id, "words": "hey lamp", "final": True}
    rows = [(at, 0, "gate/senses", OPENED), (at + name_ms, 0, "hearing/line", {"line": id, "words": "hey lamp"}), (at + over_ms, 0, "hearing/line", final),
            (at + name_ms + 1, 0, "call/verdict", {"line": id, "called": {"open": True}}),
            (at + over_ms + 10, 0, "call/verdict", {"line": id, "settled": True, "called": {"open": called}, "kind": kind}),
            (at + over_ms + 20, 0, "gate/senses", AWAKE if called and kind == "start" else ASLEEP)]
    return [*rows[:1], *sorted(rows[1:], key=lambda row: row[0]), (at + over_ms + 5_000, 0, "gate/senses", ASLEEP)]


class Waits(unittest.TestCase):
    def test_how_long_each_waited_and_what_would_have_been_wrong(self):
        told = [(0, 0, "gate/senses", ASLEEP), *said(10_000, "a", 500, 900, True), *said(30_000, "b", 500, 9_500, True), *said(60_000, "c", 500, 2_000, False),
                *said(80_000, "d", 500, 900, True, "stop")]
        self.assertEqual([(one["for_it"], one["over"] - one["at"], one["awake"] and one["awake"] - one["at"]) for one in lines(told)],
                         [(True, 400, 420), (True, 9_000, 9_020), (False, 1_500, None), (False, 400, None)])

    def test_words_without_its_name_and_an_awake_lamp_are_no_case(self):
        self.assertEqual(lines([(0, 0, "gate/senses", OPENED), (5, 0, "hearing/line", {"line": "a", "words": "hey man"})]), [])
        self.assertEqual(lines([(0, 0, "gate/senses", AWAKE), (5, 0, "hearing/line", {"line": "a", "words": "hey lamp"})]), [])


if __name__ == "__main__":
    unittest.main()
