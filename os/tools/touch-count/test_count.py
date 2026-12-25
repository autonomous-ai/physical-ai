import base64
import json
import tempfile
import unittest
from pathlib import Path

import count

JOINTS = ["base_yaw", "shoulder", "elbow", "head_roll", "head_pitch"]


def joint(at, yaw):
    state = {"name": JOINTS, "position": [yaw, 0, 0, 0, 0], "velocity": [], "effort": [0.2] * 5,
             "commanded": [yaw, 0, 0, 0, 0]}
    return "body/joint_states", at, state


def touch(at, mask, contact, began):
    head = {"source": "head", "contact_id": contact, "active_mask": mask, "began_us": began}
    return "controls/touch_state", at, {"sources": [head]}


def turning():
    """Still for 1 s, turning 0.5 rad over 1 s, then still for 3 s."""
    for step in range(0, 63):
        at = step * 80_000
        yield joint(at, min(max(at - 1_000_000, 0), 1_000_000) / 2e6)


class Count(unittest.TestCase):
    def read(self, messages):
        with tempfile.TemporaryDirectory() as folder:
            file = Path(folder) / "all.jsonl"
            lines = [{"recording": {"format": 1}}]
            for topic, at, payload in messages:
                packed = base64.b64encode(json.dumps(payload).encode()).decode()
                # The body counts from its own start, 7 s after the host's.
                own = at if topic == "controls/touch_state" else at - 7_000_000 + 10**9
                header = {"topic": topic, "boot": topic, "at_us": own, "at_unix_ms": (10**15 + at) // 1000}
                lines.append({"header": header, "payload_b64": packed})
            file.write_text("\n".join(map(json.dumps, lines)))
            return count.load(file)

    def test_a_contact_in_a_turn_and_one_at_rest_are_told_apart(self):
        touches = [touch(0, 0, None, None), touch(1_500_000, 3, 1, 1_500_000),
                   touch(1_600_000, 0, 1, 1_500_000), touch(1_750_000, 0, None, None),
                   touch(4_500_000, 1, 2, 4_500_000), touch(4_520_000, 0, 2, 4_500_000),
                   touch(4_700_000, 0, None, None)]
        topics = self.read([*turning(), *touches])
        first, second = count.contacts(topics["controls/touch_state"])
        self.assertEqual((first["on"], first["off"] - 10**15, first["lets"], first["masks"]), (100_000, 1_600_000, 1, [3, 0]))
        self.assertEqual(second["began"] - 10**15, 4_500_000)
        self.assertEqual(len(count.turns(count.samples(topics["body/joint_states"]))), 1)
        text = "\n".join(count.report(topics, rows_too=True))
        self.assertIn("during a turn 1, after a turn 0, with the body still 1", text)
        self.assertIn("  with: 1;", text)

    def test_a_turn_that_begins_after_the_touch_is_not_its_cause(self):
        touches = [touch(0, 0, None, None), touch(500_000, 1, 1, 500_000), touch(700_000, 0, None, None)]
        text = "\n".join(count.report(self.read([*turning(), *touches])))
        self.assertIn("with the body still 1", text)
        self.assertIn("  without: 1;", text)


if __name__ == "__main__":
    unittest.main()
