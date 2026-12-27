"""Offline checks. Run python3 -B test_count.py beside count.py."""
import collections
import json
import unittest

import count


def call(name, **args):
    return {"tool_calls": [{"id": "1", "type": "function",
                            "function": {"name": name, "arguments": json.dumps(args)}}]}


def run(group, *messages):
    replies = iter(messages)
    requests = []

    def ask(body):
        requests.append(json.loads(json.dumps(body)))
        return next(replies)

    return count.play(group, count.CASES[group][0], ask), requests


class Count(unittest.TestCase):
    def test_questions(self):
        lines = [line for group in count.CASES.values() for line in group]
        self.assertEqual((len(lines), len(set(lines))), (20, 20))
        for group, words in count.CASES.items():
            self.assertEqual(len(words), 5)
            for line in words:
                body = count.talk(group, line)
                self.assertEqual(body["messages"][-1]["content"], line)
                self.assertEqual(count.WISHES[0] in body["messages"][0]["content"], group == "again")
                tools = {t["function"]["name"]: t["function"] for t in body["tools"]}
                self.assertTrue({"light", "not_any_more", "turn_skills"} <= tools.keys())
                self.assertIn("sit-back (what you say or do on your own)", tools["turn_skills"]["description"])
                self.assertIn("sit-back", tools["turn_skills"]["parameters"]["properties"]["skills"]["items"]["enum"])

    def test_marks_and_promises_do_nothing(self):
        for group in ["warm", "posture"]:
            row, _ = run(group, {"content": "[warm] Sure, I'll do that."})
            self.assertFalse(row["right"])

    def test_written_call_needs_a_real_call(self):
        wrong = {"content": "[light to warmer] Done."}
        row, requests = run("warm", wrong, call("light", to="warmer"), {"content": "Okay."})
        self.assertTrue(row["right"])
        self.assertEqual(row["turns"][0]["written"], ["[light to warmer]"])
        self.assertIn("nothing was called", requests[1]["messages"][-1]["content"])
        self.assertNotIn("Done.", requests[1]["messages"][-1]["content"])
        row, _ = run("warm", wrong, wrong)
        self.assertFalse(row["right"])

    def test_green_needs_the_time_and_preserves_the_base(self):
        row, _ = run("green", call("light", to="green", seconds=60), {"content": "Okay."})
        self.assertTrue(row["right"])
        self.assertEqual(row["after"]["light"], "warm")
        for extra in [{}, {"seconds": 1}]:
            row, _ = run("green", call("light", to="green", **extra))
            self.assertFalse(row["right"])

    def test_light(self):
        for to in ["warm", "warmer"]:
            row, requests = run("warm", call("light", to=to), {"content": "Done."})
            self.assertTrue(row["right"])
            self.assertEqual(requests[1]["messages"][-1]["role"], "tool")
            self.assertEqual(row["after"]["light"], "warm")
        row, _ = run("warm", call("light", to="warm", seconds=5))
        self.assertTrue(row["unplayed"])
        self.assertFalse(row["right"])

    def test_no_other_skill_and_no_read_as_a_change(self):
        row, _ = run("posture", call("turn_skills", skills=["sit-back"]), {"content": "It's on."})
        self.assertFalse(row["right"])
        row, _ = run("posture", call("turn_skills", skills=["sit-back", "move"], to="off"))
        self.assertFalse(row["right"])
        row, _ = run("posture", call("turn_skills", skills=["sit-back"], to="off"), {"content": "Okay."})
        self.assertTrue(row["right"])

    def test_release_and_control(self):
        for verdict, right in [("1 over\n2 stands", True), ("1 once", False), ("1 over\n2 over", False),
                               ("2 over", False), ("Okay.", False)]:
            row, requests = run("again", {"content": "Hello!"}, {"content": verdict})
            self.assertEqual(row["right"], right)
            self.assertEqual(requests[1]["reasoning_effort"], "low")
            self.assertNotIn("tools", requests[1])
        row, _ = run("again", call("not_any_more", number=1), {"content": "Done."}, {"content": "1 stands"})
        self.assertTrue(row["right"])

    def test_usage(self):
        total = collections.Counter()
        count.record(total, {"prompt_tokens": 75, "prompt_tokens_details": {"cached_tokens": 60}, "completion_tokens": 8})
        count.record(total, {"prompt_tokens": 5, "completion_tokens": 3})
        count.record(total, None)
        self.assertEqual(total, {"in": 80, "out": 11, "new": 15, "cached": 60, "unsplit_in": 5, "missing_usage": 1})


if __name__ == "__main__":
    unittest.main()
