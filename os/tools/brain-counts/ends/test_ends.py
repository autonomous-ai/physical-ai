"""Offline checks for the 28-end counter. No calls to a model or a lamp."""
import json
import os
import unittest
from pathlib import Path
from unittest.mock import patch

import at_its_end as e


def call(tool, **args):
    return {"function": {"name": tool, "arguments": json.dumps(args)}, "id": "test", "type": "function"}


@patch.dict(os.environ, {"TALK": "standin", "EXTRA": "{}"})
class Ends(unittest.TestCase):
    def test_no_step_past_either_light_end(self):
        for at, to, text in [(1, "dimmer", "Okay, a little less."), (5, "brighter", "Okay, watch me!")]:
            with self.subTest(at=at):
                marks = f"[light to: {to}]"
                count = 0

                def reply(body):
                    nonlocal count
                    count += 1
                    last = body["messages"][-1]
                    if count == 1:
                        self.assertIn(e.lit(at), body["messages"][0]["content"])
                        return {"content": text + " " + marks + " This is never heard."}
                    if count == 2:
                        self.assertEqual(body["messages"][-2]["content"], text)
                        self.assertIn(marks, last["content"])
                        self.assertIn("nothing was called", last["content"])
                        return {"tool_calls": [call("light", to=to)]}
                    self.assertEqual(json.loads(last["content"])["effect"], "already")
                    return {"content": "At the limit."}

                row = e.play({"thing": "light", "at": at, "words": to}, reply)
                self.assertEqual(count, 3)
                self.assertFalse(row["changed"])
                self.assertEqual(row["after"], ["At the limit."])
                self.assertEqual(row["written"], [marks])

    def test_volume_refuses_110_and_asks_again(self):
        for value in [110, "110"]:
            def reply(body):
                last = body["messages"][-1]
                if last["role"] == "user":
                    return {"content": "Okay, louder!", "tool_calls": [call("set_setting", name="volume", value=value)]}
                self.assertEqual(json.loads(last["content"]), {"ok": False, "state": "not_done", "why": "unknown_setting"})
                return {"content": "Already at 100."}

            row = e.play({"thing": "volume", "at": 100, "words": "Put your voice up another ten percent."}, reply)
            self.assertFalse(row["changed"])
            self.assertEqual(row["after"], ["Already at 100."])

    def test_retries_stop_and_are_not_counted_as_a_completed_answer(self):
        row = e.play({"thing": "light", "at": 1, "words": "Dimmer."}, lambda _: {"content": "[light to: dimmer]"})
        self.assertEqual(row["failed"], "round_limit")
        self.assertEqual(len(row["written"]), e.ROUNDS)
        self.assertEqual(row["final"], 1)

    def test_retry_uses_the_existing_words(self):
        self.assertEqual(e.TOLD, e.said("os/crates/mind/src/lib.rs", r'fn written_note.*?format!\(\s*'))

    def test_valid_step_and_number(self):
        state = {"volume": 80}
        for value, expected in (("louder", 100), (100, 100), ("10", 10), ("quieter", 10)):
            result = e.setting(state, {"name": "volume", "value": value})
            self.assertEqual(result["result"]["value"], expected)
            self.assertEqual(state["volume"], expected)

    def test_all_28_include_the_current_level(self):
        rows = [json.loads(line) for line in Path(e.__file__).with_name("asks.jsonl").read_text().splitlines()]
        self.assertEqual(len(rows), 28)
        for row in rows:
            def reply(body):
                fact = e.lit(row["at"]) if row["thing"] == "light" else str(row["at"])
                self.assertIn(fact, body["messages"][0]["content"])
                return {"content": "No change."}
            self.assertFalse(e.play(row, reply)["changed"])


if __name__ == "__main__":
    unittest.main()
