"""python3 asked_while_down_test.py"""
import contextlib, io, json, os, tempfile, unittest

import asked_while_down as down
import every_ask

T0 = 1798513200.0  # 29 December 2026, 10:00 in the lamp's zone.
RESTING = "resting: the elbow sat down for a strain; it stays folded until someone speaks to it, SECRET"


def line(topic, after_s, body):
    return {"t": topic, "at": int((T0 + after_s) * 1000), "b": body}


def world(after_s, stand, says=None):
    unwell = [{"part": "body", "level": "warn", "says": says, "since_us": 1}] if says else []
    return line("world/state", after_s, {"self": {"posture": {"stand": stand, "share": 0}, "unwell": unwell}})


def act(after_s, ask, status, why=None, who="thought", kind="act"):
    return [line("act/request", after_s, {"id": ask, "from": who, "action": {"kind": kind, "what": "curious"}}),
            line("act/progress", after_s + 0.5, {"id": ask, "status": status, "why": why, "kind": "move", "what": "curious"})]


def printed(*rows, split=False):
    with tempfile.TemporaryDirectory() as folder:
        topics = {}
        for row in rows:
            topics.setdefault(row["t"] if split else "bus", []).append(json.dumps(row))
        for topic, lines in topics.items():
            with open(os.path.join(folder, topic.replace("/", "_") + ".jsonl"), "w") as file:
                file.write("\n".join(lines) + "\n")
        out, before = io.StringIO(), every_ask.wanted
        every_ask.wanted = lambda topic: topic in down.TOPICS
        try:
            with contextlib.redirect_stdout(out):
                down.main([folder])
        finally:
            every_ask.wanted = before
    return out.getvalue()


class AskedWhileDown(unittest.TestCase):
    def test_what_it_was_told_as_it_asked(self):
        rows = [world(0, "standing"), *act(5, "a", "failed", "not_standing"), world(10, "folding", RESTING), *act(11, "b", "failed", "not_standing"),
                world(14, "folded", RESTING), *act(60, "c", "failed", "not_standing"), *act(61, "d", "done", who="attention", kind="body"),
                world(90, "standing"), *act(95, "e", "failed", "not_standing", who="talk"), *act(96, "f", "failed", "servo")]
        for split in (False, True):
            text = printed(*rows, split=split)
            self.assertIn("Failed as it couldn't stand: **4**, of these asked though it had been told so for over 30 s: **1**", text)
            self.assertIn("| thought | nothing kept it down | 1 |", text)
            self.assertIn("| thought | told so for 0 to 2 s | 1 |", text)
            # The posture changed on the way; since when it's down did not.
            self.assertIn("| thought | told so for over 30 s | 1 |", text)
            self.assertIn("| act curious | folded | resting | 50.0 s |", text)
            self.assertIn("| talk | nothing kept it down | 1 |", text)
            self.assertIn("| attention | 1 | 0 | 0 |", text)
            self.assertIn("| 10:00:10 | 80 s | resting |", text)
            self.assertNotIn("SECRET", text)

    def test_a_warm_joint_keeps_nobody_down(self):
        self.assertIsNone(down.kind_of("elbow is warm: it reads 60, and the body stops at 70"))
        self.assertEqual(down.kind_of("seated: the elbow retreated twice in an hour (x); hold its head"), "seated")
        self.assertEqual(down.kind_of("the elbow strained: it read a load of 512 too long while standing, and the lamp sat down to rest"), "strained")

    def test_the_first_world_state_comes_after_the_ask(self):
        text = printed(*act(1, "a", "failed", "not_standing"), world(2, "folded", RESTING))
        self.assertIn("| thought | nothing kept it down, not known | 1 |", text)


if __name__ == "__main__":
    unittest.main()
