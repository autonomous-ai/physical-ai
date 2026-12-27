"""Check counter inputs and scoring without making any relay requests."""
import json
import os
import unittest
from unittest.mock import patch

import receipts as r
from test_ends import call


@patch.dict(os.environ, {"TALK":"offline", "EXTRA":"{}"})
class Receipts(unittest.TestCase):
    def test_twenty_independent_pairs(self):
        rows = list(r.cases())
        self.assertEqual(len(rows), 20)
        self.assertEqual(len({row["id"] for row in rows}), 20)
        for i, row in enumerate(rows):
            before = r.build(row, True)["messages"]
            after = r.build(row)["messages"]
            self.assertEqual(len(before), len(after))
            if i < 10:
                self.assertEqual(before[:-1], after[:-1])
                old = json.loads(before[-1]["content"])
                new = json.loads(after[-1]["content"])
                self.assertIs(new["changed"], False)
                self.assertEqual(old, {k:v for k,v in new.items() if k != "changed"})
                self.assertEqual(new["was"], new["now"])
                self.assertEqual(after[-1]["role"], "tool")
            else:
                change = f"your volume: {row['was']} -> {row['volume']}"
                self.assertEqual(before[-1], after[-1])
                self.assertIn(change, after[0]["content"])
                if i < 15:
                    self.assertEqual(len(after), 2)
                    self.assertNotIn(change, before[0]["content"])
                else:
                    self.assertEqual(before[:2], after[:2])
                    self.assertNotIn("was", json.loads(before[-2]["content"]))
                    measured = json.loads(after[-2]["content"])
                    self.assertEqual((measured["was"], measured["now"]), (row["was"], row["volume"]))

    def test_corrections_need_reading(self):
        dim = next(r.cases())
        def check(msg):
            return r.probe(dim, False, lambda _: msg)["check"]
        self.assertEqual(check({"content":"I was already there."}), "read correction")
        for msg in [{}, {"tool_calls":[call("light",to="off")]}]:
            self.assertNotEqual(check(msg), "read correction")

    def test_only_one_step_back_counts(self):
        for row in list(r.cases())[10:]:
            def restores(*calls):
                return r.probe(row, False, lambda _: {"tool_calls":calls})["check"] == "restores volume"
            louder = call("set_setting", name="volume",value="louder")
            self.assertTrue(restores(louder))
            self.assertTrue(restores(call("set_setting",name="volume",value=row["was"])))
            self.assertFalse(restores(call("set_setting",name="volume",value=row["volume"])))
            self.assertFalse(restores(call("light",to="brighter")))
            self.assertFalse(restores(louder,louder))
            self.assertFalse(restores())


if __name__ == "__main__":
    unittest.main()
