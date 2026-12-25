"""Paired virtual returns. python3.12 -B -I revisit-test.py"""
from collections import Counter
from pathlib import Path
import runpy
import unittest

HERE = Path(__file__).parent
make = runpy.run_path(str(HERE/"made-scene.py"))["revisit"]
judge = runpy.run_path(str(HERE/"check.py"))["revisit_result"]


class Returns(unittest.TestCase):
    def test_equal_inputs(self):
        scenes, kinds = set(), Counter()
        _, voice, _, _, thought = make(1)
        for seed in range(1, 101):
            events, turns, (case,), _, thoughts = make(seed)
            self.assertEqual((turns, thoughts), (voice, thought))
            scenes.add(tuple(events))
            kinds[case["kind"]] += 1
            self.assertEqual(case["back"] - case["leave"], case["away"])
            self.assertEqual(sum(e=="face new" for _,e in events),1)
            self.assertEqual(sum(e=="another arrives" for _,e in events), int(case["kind"]=="two"))
        self.assertEqual(len(scenes),100)
        self.assertEqual(sorted(kinds.values()),[20]*5)
        self.assertTrue(all(len(t["say"].splitlines())>=2 for t in thought))

    def test_heard(self):
        for seed in range(1, 101):
            _, _, (case,), _, _ = make(seed)
            first, follow = [case["initial"]], ["Welcome back! "+case["question"]]
            if case["kind"] in ("two","stranger"):
                self.assertTrue(judge(case, first, follow, True, True))
                self.assertFalse(judge(case, first, [], False, True))
                self.assertFalse(judge(case, first, ["Hello."], False, False))
            else:
                self.assertTrue(judge(case, first, [], True, True))
                self.assertTrue(judge(case, first, ["Hello."], True, True))
                self.assertTrue(judge(case, first, follow*2, False, False))
                self.assertFalse(judge(case, first, follow, False, False))
            self.assertTrue(judge(case, [], [], False, False))


if __name__ == "__main__":
    unittest.main()
