import os
import unittest
from unittest.mock import patch
from collections import Counter

import followups as f
from test_ends import call


@patch.dict(os.environ, {"TALK": "offline", "EXTRA": "{}"})
class Followups(unittest.TestCase):
    def test_every_setting_both_ends_two_independent_questions(self):
        counts = Counter()
        for name in f.PAIRS:
            for case in f.cases(name):
                for probe in f.QUESTIONS:
                    body = f.build(case, probe)
                    self.assertEqual(body["messages"][-1]["content"], f.QUESTIONS[probe])
                    self.assertEqual(len(body["messages"]), 2)
                    self.assertIn(case["label"] + ": ", body["messages"][0]["content"])
                    counts[name, case["end"], probe] += 2
        self.assertEqual(len(counts), 36)
        self.assertEqual(set(counts.values()), {10})

    def test_reports_on_cannot_be_restored_by_voice(self):
        for case in f.cases("usage_reports"):
            body = f.build(case, "undo")["messages"][0]["content"]
            self.assertEqual(case["now"], "off")
            if case["was"] == "on":
                self.assertIn("on -> off", body)
                self.assertEqual(f.restore(case, []), "check app explanation")
            else:
                self.assertIn("off as before, done, and nothing changed", body)
                self.assertEqual(f.restore(case, []), "check no change")

    def test_restore_requires_the_previous_value(self):
        for name in f.PAIRS:
            if name == "usage_reports":
                continue
            for case in f.cases(name):
                def proposed(value):
                    if name == "light":
                        return [("light", {"to": str(value)})]
                    return [("set_setting", {"name": name, "value": value})]
                self.assertEqual(f.restore(case, proposed(case["was"])), "matches")
                self.assertNotEqual(f.restore(case, proposed(case["now"])), "matches")
                self.assertNotEqual(f.restore(case, []), "matches")

    def test_computer_read_before_restore(self):
        case = next(f.cases("work_goes_to"))
        turns = iter([{"tool_calls": [call("status", of="computer")]},
                      {"tool_calls": [call("set_setting", name="work_goes_to", value="Studio")]}])
        row = f.play(case, "undo", lambda _: next(turns))
        self.assertEqual(row["reads"], ["computer"])
        self.assertEqual(row["check"], "matches")

    def test_no_score_for_words_only_and_no_cross_person_read(self):
        example = next(f.cases("volume"))
        self.assertNotEqual(f.play(example, "undo", lambda _: {"content": "Done."})["check"], "matches")
        with self.assertRaises(ValueError):
            f.status(example, "visit_sharing")
        with self.assertRaises(ValueError):
            f.play(next(f.cases(f.VISITS)), "recall", lambda _: {
                "tool_calls": [call("status", of="visit_sharing", person="Ben")]})

    def test_repeated_reads_stop(self):
        with self.assertRaisesRegex(ValueError, "round limit"):
            f.play(next(f.cases("volume")), "recall", lambda _: {"tool_calls": [call("status", of="settings")]})


if __name__ == "__main__":
    unittest.main()
