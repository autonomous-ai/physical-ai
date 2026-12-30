import json, unittest
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import enough


def case(*sounds, into=5, acts=(), how="stopped"):
    """They speak from 10.0 to 11.2 s. `sounds`: stretches of its voice, in ms."""
    events = [{"t": "speaker/played", "at": at, "b": {"level": 0.2}} for since, until in sounds for at in range(since, until, 20)]
    events += [{"t": "act/progress", "at": 4_000, "b": {"kind": "speech", "id": "say-1", "status": "started"}}]
    events += [{"t": "act/progress", "at": 12_000, "b": {"kind": "speech", "id": "say-1", "status": how}}] if how else []
    events += [{"t": "act/progress", "at": at, "b": {"kind": kind, "what": what, "status": "done"}} for at, kind, what in acts]
    return {"id": "enough-01", "said": [{"from": 0, "to": 1}, {"from": 10_000, "to": 11_200, "into": into}], "events": events}


class Enough(unittest.TestCase):
    def test_what_is_right(self):
        for right, sounds in (
            (True, [(4_000, 10_400)]),                                 # stands still as they speak, and that was it
            (True, [(4_000, 12_100)]),                                 # one second behind their last word, just
            (True, [(4_000, 10_400), (13_000, 14_500)]),               # "Okay, another time."
            (False, [(4_000, 12_400)]),                                # too late
            (False, [(4_000, 10_400), (12_500, 30_000)]),              # it goes on with the story
            (False, [(4_000, 10_400), (12_500, 14_500), (16_000, 18_100)]),     # twice two seconds
            (False, [(4_000, 30_000)]),                                # as if nobody had said anything
            (None, [(4_000, 8_500)]),                                  # it had ended by itself
            (None, []),
        ):
            self.assertIs(enough.judged(case(*sounds))[0], right, sounds)
        # Whether the story sounded is told by its sound, and not by what the player says of it: on 30 December it said no at 11 of 12 that did.
        self.assertTrue(enough.judged(case((4_000, 10_400), into=False))[0])
        self.assertIsNone(enough.judged(case((10_500, 12_000), into=5))[0])
        # Nobody stopped it (Echo): it was just over, or its voice broke off, or that isn't told. A story that went on is wrong all the same.
        for how in ("done", "failed", None):
            self.assertIsNone(enough.judged(case((4_000, 10_400), how=how))[0], how)
            self.assertIs(enough.judged(case((4_000, 30_000), how=how))[0], False, how)

    def test_what_else_it_did(self):
        told = enough.judged(case((4_000, 10_400), acts=[(12_000, "body", "nod"), (12_500, "speech", "say"), (9_000, "light", "warm")]))[1]
        self.assertTrue(told.endswith("; did nod"), told)

    def test_the_list(self):
        cases = json.loads((HERE / "enough10.json").read_text())
        self.assertEqual([one["id"] for one in cases], [f"enough-{n:02}" for n in (*range(1, 10), 11, 12, 10)])         # the one that may shut its ears comes last
        for one in cases:
            self.assertNotIn("stop", one["say"][1][1].lower())
            self.assertEqual((len(one["say"]), len(one["lines"]), len(one["voices"])), (2, 2, 2))
        self.assertEqual(len({one["say"][1][1] for one in cases}), 12)


if __name__ == "__main__":
    unittest.main()
