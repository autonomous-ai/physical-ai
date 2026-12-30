"""Made-up cases: one of each way a case can end."""
import unittest
from began import of_cases


def case(at, kind, *extra, ring=True, open_=True, settled=True, heard=True):
    said = [{"from": at, "to": at + 3_000}, {"from": at + 32_000, "to": at + 34_000}]
    line = f"l-{at}"
    rows = [(at + 24_000, "voice/line", {"own": "reminder"})] * ring + [(at + 33_000, "hearing/turn", {"line": line})] * heard
    rows += [(at + 33_050, "hearing/line", {"line": line, "words": "x"})] * heard + [(at + 33_100, "call/verdict", {"line": line, "called": {"open": not open_}})] + [(at + 35_000, "call/verdict", {"line": line, "settled": True, "called": {"open": open_}})] * settled
    return {"id": str(at), "kind": kind, "said": said}, [*rows, *extra]


class Began(unittest.TestCase):
    def test_each_way(self):
        ways = [(case(100_000, "for the lamp"), (True, "")), (case(200_000, "to somebody else", open_=False), (False, "")), (case(300_000, "for the lamp", ring=False), (None, "the lamp hadn't spoken")),
                (case(400_000, "for the lamp", settled=False), (None, "never settled")), (case(500_000, "for the lamp", heard=False), (None, "nothing heard")),
                (case(600_000, "for the lamp", (619_000, "voice/line", {"own": "reminder"}), ring=False), (None, "too long ago")),
                (case(700_000, "for the lamp", (720_000, "hearing/line", {"line": "before"}), (721_000, "call/verdict", {"line": "before", "settled": True, "called": {"open": True}}), open_=False), (False, ""))]
        told = sorted((row for (_, rows), _ in ways for row in rows), key=lambda row: row[0])
        self.assertEqual([(one["taken"], one["why"]) for one in of_cases([one for (one, _), _ in ways], told)], [want for _, want in ways])

    def test_the_ways_a_reminder_is_said(self):
        said = lambda body, ms=24_000: next(of_cases(*(lambda one, rows: ([one], sorted([*rows, (100_000 + ms, "voice/line", body)], key=lambda row: row[0])))(*case(100_000, "for the lamp", ring=False))))["why"]
        self.assertEqual([said(body) for body in ({"by": "lamp"}, {"answers": "own-3"}, {"own": "reminder", "by": "skill"})], ["", "", ""])
        self.assertEqual([said({"answers": "l-7"}), said({"own": "turn_lost"}), said({"by": "lamp"}, 6_000)], ["the lamp hadn't spoken"] * 3)

    def test_a_case_that_broke_off(self):
        self.assertEqual(next(of_cases([{"id": "a", "kind": "for the lamp", "said": [{"from": 1, "to": 2}]}], []))["why"], "not played whole")


if __name__ == "__main__":
    unittest.main()
