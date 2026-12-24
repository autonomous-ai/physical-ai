import base64
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import heat  # noqa: E402

MIN = 60 * heat.US


def recording(directory, topic, messages):
    lines = [json.dumps({"topic": topic, "declaration": {}})]
    for at, payload in messages:
        body = base64.b64encode(json.dumps(payload).encode()).decode()
        # The body's stamp is its own clock, `pai-posture`'s the machine's: only `recv_us` is one.
        stamp = at + (0 if topic == "body/posture" else 7 * MIN)
        header = {"topic": topic, "at_us": stamp}
        lines.append(json.dumps({"recv_us": at, "header": header, "payload_b64": body}))
    Path(directory, topic.replace("/", "_") + ".jsonl").write_text("\n".join(lines) + "\n")


def body(degrees, name="body"):
    return {"name": name, "values": [{"key": "temperature_elbow", "value": str(degrees)}]}


class Heat(unittest.TestCase):
    def told(self, **topics):
        with tempfile.TemporaryDirectory() as directory:
            for topic, messages in topics.items():
                recording(directory, topic.replace("__", "/"), messages)
            return heat.report(directory)

    def test_each_posture_is_told_with_what_it_cost(self):
        # Twenty minutes folded at 36, then twenty standing, a degree warmer each two minutes.
        warm = [(m * MIN, body(36 if m < 20 else 36 + (m - 20) // 2)) for m in range(41)]
        load = [
            (m * MIN, {"name": ["elbow"], "effort": [0.0 if m < 20 else -0.25]}) for m in range(41)
        ]
        stand = [(0, {"stand": "folded"}), (20 * MIN, {"stand": "standing"})]
        said = self.told(diagnostics=warm, body__joint_states=load, body__posture=stand)
        self.assertIn("folded: from 0.0 min, 20.0 min", "\n".join(said))
        self.assertIn("| elbow | 36 | 46 | 46 | +0.50 | 0.25 | 0.25 |", said)
        self.assertEqual(said[-1], "| 40 | 46 |")

    def test_a_stand_a_person_holds_is_a_stretch_of_its_own(self):
        held = {"stand": "standing", "asked": {"share": 30}}
        stand = [(0, {"stand": "standing"}), (5 * MIN, held)]
        warm = [(m * MIN, body(40)) for m in range(11)]
        said = "\n".join(self.told(diagnostics=warm, body__posture=stand))
        self.assertIn("standing, held at 30%: from 5.0 min, 5.0 min", said)

    def test_another_programs_report_is_not_the_bodys(self):
        said = self.told(diagnostics=[(0, body(99, name="eyes"))])
        self.assertEqual(len(said), 1)
        self.assertIn("no temperature", said[0])


if __name__ == "__main__":
    unittest.main()
