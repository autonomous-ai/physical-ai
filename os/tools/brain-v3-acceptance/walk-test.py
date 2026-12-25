"""Synthetic checks for made-walk. Run with python3.12 -B -I walk-test.py."""
from collections import Counter
from pathlib import Path
import random
import runpy
import unittest

HERE = Path(__file__).parent
check = runpy.run_path(str(HERE / "check.py"))
make = runpy.run_path(str(HERE / "made-scene.py"))


def msg(t, topic, **payload):
    return check["Message"](round(t*1000), round((t+1)*1e6), topic, payload, False, check["SCENE_CLOCK"])


def example(known=None, arrival=2, level=2):
    return [msg(0, "humans/faces/tracked", faces=[]),
            msg(1.5, "light/drawn", level=1, on=True),
            msg(2, "humans/faces/tracked", faces=[{"id": "scene0", "facing": True}]),
            msg(arrival, "world/events", kind="arrived"),
            msg(2, "world/state", people=[{"ids": ["scene0"], "person": known}]),
            msg(2.2, "light/drawn", level=level, on=True),
            msg(2.4, "light/reached", source="expression-notice", light={"on": True, "level": level})]


class Walk(unittest.TestCase):
    def test_distinct(self):
        scripts, kinds, passes = set(), Counter(), Counter()
        for i in range(1, 101):
            events, _, (case,) = make["walk"](random.Random(f"walk-{i}"), i)
            scripts.add(tuple(sorted(events)))
            kinds[case["kind"]] += 1
            if "height" in case:
                passes[case["height"] >= 15, case["side"]] += 1
        self.assertEqual(len(scripts), 100)
        self.assertEqual(sorted(kinds.values()), [20]*5)
        self.assertEqual(sorted(passes.values()), [5]*4)

    def test_identity_and_timing(self):
        target = dict(kind="known", face="scene0", came=2, identity="visitor")
        judge = lambda log: check["walk_evidence"](log, target)[0]
        self.assertFalse(judge(example("visitor", 4)))
        self.assertTrue(judge(example("visitor", 4.2)))
        self.assertTrue(judge(example("other")))
        self.assertTrue(judge(example(None)))
        target.update(kind="stranger", identity=None)
        self.assertTrue(judge(example("visitor")))
        self.assertFalse(judge(example()))

    def test_light_or_turn(self):
        target = dict(kind="dark", face="scene0", came=2, identity=None, luma=12)
        judge = lambda log: check["walk_evidence"](log, target)[0]
        self.assertTrue(judge(example()))
        low = [msg(1.8, "eyes/light", luma=12)]
        self.assertFalse(judge(example()+low))
        self.assertTrue(judge(example()[:-2]+low))
        log = example(level=1)+low+[msg(1.9, "body/joint_states", name=["base_yaw"], position=[0.]),
                                  msg(2, "body/gaze_command", face={"x": 0.3}),
                                  msg(3, "body/joint_states", name=["base_yaw"], position=[-0.1])]
        self.assertTrue(judge(log))
        log[-1].payload["position"] = [0.1]
        self.assertFalse(judge(log))

    def test_late_receipt_and_late_light_are_different(self):
        target = dict(kind="stranger", face="scene0", came=2, identity=None)
        log = example()
        for m in log[-2:]:
            m.recv_us += 3_000_000
        self.assertFalse(check["walk_evidence"](log, target)[0])
        for m in log[-2:]:
            m.at_us += 3_000_000
        self.assertTrue(check["walk_evidence"](log, target)[0])

    def test_crossing(self):
        target = dict(kind="passerby", face="scene0", came=2, until=5, identity=None, side="left")
        log = example()
        log[2].payload["faces"][0]["facing"] = False
        log += [msg(1, "world/state", **{"self": {"posture": {"stand": "standing"}}}),
                msg(1, "body/joint_states", name=["base_yaw"], position=[0.]),
                msg(2, "body/gaze_command", face={"x": -0.6}),
                msg(3, "body/joint_states", name=["base_yaw"], position=[-0.1]),
                msg(4, "humans/faces/tracked", faces=[{"id": "scene0", "facing": False}]),
                msg(4, "body/gaze_command", face={"x": 0.6}),
                msg(5, "body/joint_states", name=["base_yaw"], position=[-0.1]),
                msg(7, "humans/faces/tracked", faces=[])]
        self.assertFalse(check["walk_evidence"](log, target)[0])
        log[-2].payload["position"] = [0.1]
        self.assertEqual(check["walk_evidence"](log, target)[0], ["head followed passerby across"])


if __name__ == "__main__":
    unittest.main()
