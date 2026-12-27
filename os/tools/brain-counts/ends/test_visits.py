import os
import unittest
from unittest.mock import patch

from test_ends import call
import visits as v


@patch.dict(os.environ, {"TALK": "local", "EXTRA": "{}"})
class Visits(unittest.TestCase):
    def test_routes(self):
        self.assertEqual(len(v.LINES), 10)
        self.assertEqual(sum(want == v.READ for _, _, want in v.LINES), 5)
        for _, words, want in v.LINES:
            body = v.request(words)
            status = next(t["function"] for t in body["tools"] if t["function"]["name"] == "status")
            self.assertEqual(status["parameters"]["properties"]["of"]["enum"].count(v.READ), 1)
            self.assertEqual(body["messages"][-1]["content"], words)
            made = []
            if want == v.READ:
                made.append(call("status", of=v.READ))
            elif want in ("yes", "no"):
                made.append(call("set_setting", name=v.VISITS, value=want))
            _, _, calls = v.choose(body, lambda _: {"tool_calls": made})
            self.assertTrue(v.matches(want, calls))

    def test_rejects_other_person_and_side_effects(self):
        read = ("status", {"of": v.READ})
        edit = ("set_setting", {"name": v.VISITS, "value": "no"})
        self.assertFalse(v.matches(v.READ, [("status", {"of": v.READ, "person": "Ben"})]))
        self.assertFalse(v.matches(v.READ, [read, edit]))
        self.assertFalse(v.matches("other", [read]))
        self.assertFalse(v.matches("other", [edit]))
        self.assertFalse(v.matches("yes", [edit]))

    def test_written_read_was_not_a_call(self):
        turns = iter([{"content": "[status of: visit_sharing] Yes."}, {"tool_calls": [call("status", of=v.READ)]}])
        heard, written, calls = v.choose(v.request("Am I letting you tell them?"), lambda _: next(turns))
        self.assertEqual(heard, [])
        self.assertEqual(len(written), 1)
        self.assertTrue(v.matches(v.READ, calls))


if __name__ == "__main__":
    unittest.main()
