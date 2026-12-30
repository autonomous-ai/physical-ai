"""Made-up occasions: one of each way an occasion can end."""
import unittest
from others import of_cases


def one(n, taken=False, rings=True, closed=True, settled=True, answers=None):
    at, line, number = n * 100_000, f"l-{n}", f"{n:02}"
    cases = [{"id": f"others-{number}-set", "a": at, "e": at + 3_000, "said": [{"from": at + 1_000, "to": at + 3_000}]}, {"id": f"others-{number}-rings", "a": at + 8_000, "e": at + 8_000, "said": []},
             {"id": f"others-{number}-other", "a": at + 58_000, "e": at + 60_000, "said": [{"from": at + 58_000, "to": at + 60_000}]}]
    rows = [(at + 2_000, "world/state", {"conversation_open": True}), (at + 5_000, "voice/line", {"text": "Okay.", "answers": "a"})]
    rows += [(at + 28_000, "world/state", {"conversation_open": False}), (at + 53_000, "world/state", {"conversation_open": True})] * closed
    rows += [(at + 54_000, "voice/line", {"text": "The soup.", **({"answers": answers} if answers else {})})] * rings
    rows += [(at + 58_500, "hearing/turn", {"line": line}), (at + 58_600, "hearing/line", {"line": line}), (at + 58_700, "call/verdict", {"line": line, "called": {"open": not taken}})]
    return cases, rows + [(at + 61_000, "call/verdict", {"line": line, "settled": True, "called": {"open": taken}})] * settled


def ends(*ways):
    return [(taken, why) for _, taken, why in of_cases([case for cases, _ in ways for case in cases], sorted((row for _, rows in ways for row in rows), key=lambda row: row[0]))]


class Others(unittest.TestCase):
    def test_each_way(self):
        self.assertEqual(ends(one(1), one(2, taken=True), one(3, rings=False), one(4, closed=False), one(5, settled=False), one(6, answers="l-9")),
                         [(False, ""), (True, ""), (None, "no reminder rang"), (None, "the talk had not closed"), (None, "nothing heard, or never settled"), (None, "no reminder rang")])

    def test_one_that_broke_off(self):
        cases, rows = one(1)
        self.assertEqual(ends((cases[:2], rows)), [(None, "not played to its end")])


if __name__ == "__main__":
    unittest.main()
