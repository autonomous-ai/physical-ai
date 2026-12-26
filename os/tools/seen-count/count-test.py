#!/usr/bin/env python3
"""count.py's own rules against pai-seen's source. No model, no network."""
import collections, importlib.util, json, pathlib, re, unittest

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("count", HERE / "count.py")
count = importlib.util.module_from_spec(spec)
spec.loader.exec_module(count)
SEEN = HERE.parents[1] / "crates/seen/src"


class Count(unittest.TestCase):
    def test_the_numbers_are_pai_seens(self):
        def const(file, name):
            return float(re.search(rf"const {name}: \w+ = ([\d._]+)", (SEEN / file).read_text())[1].replace("_", ""))

        self.assertEqual((const("sitting.rs", "SURE"), const("sitting.rs", "RUN"), const("sitting.rs", "LAST")), (count.SURE, count.RUN, count.LAST))
        self.assertEqual(const("activity.rs", "FRAMES"), count.FRAMES)
        self.assertEqual(const("activity.rs", "SPACING_US"), count.SPACING_S * 1e6)

    def test_the_labels_and_their_kinds_are_pai_seens(self):
        listed, groups = count.labels(count.WIRE.read_text())
        self.assertEqual(len(listed), 31)
        self.assertEqual((groups["drinking beer"], groups["eating chips"], groups["clapping"], groups["yawning"]), ("drink", "eat", "celebrate", "tired"))
        self.assertLessEqual(set(listed), set(groups))

    def test_one_sure_answer_or_two_of_the_last_four_count(self):
        _, groups = count.labels(count.WIRE.read_text())
        sip, sure = [("drinking", 0.4)], [("drinking", 0.6)]
        for answers, seen in [
            ([sure] + [[]] * 7, {"drinking": 0.6}),
            ([sip] + [[]] * 7, {}),
            ([[]] * 6 + [sip, sip], {"drinking": 0.4}),
            ([sip, sip] + [[]] * 6, {}),
            ([[("using computer", 0.9)]] * 8, {}),
        ]:
            self.assertEqual(count.read(answers, groups), seen)

    def test_a_bursts_frames(self):
        # 3 s at 30 fps: the lamp has three frames of the act, and the still person before and after it.
        at = count.moments(90, 30, "lamp")
        self.assertEqual((len(at), at[0], at[-1]), (8, 4, 89))
        self.assertEqual(len([one for one in at if 4 < one < 89]), 2)
        self.assertEqual(count.moments(90, 30, "whole")[::7], [4, 89])
        self.assertEqual(count.moments(2, 30, "lamp"), [1] * 8)
        self.assertEqual(count.moments(90, 30, "goes-on"), [4, 40, 76, 66, 30, 14, 50, 86])
        dense = count.moments(90, 30, "dense")
        self.assertEqual((len(dense), dense[11], dense[12]), (24, 40, 52))

    def test_the_picture_is_cut_round_the_person(self):
        self.assertEqual(count.window(560, 240, None), (120, 320))
        self.assertEqual(count.window(560, 240, (500, 0, 560, 240)), (240, 320))
        self.assertEqual(count.window(320, 240, (0, 0, 10, 10)), (0, 320))

    def test_the_table(self):
        row = lambda does, *seen: dict(how="lamp", does=does, seen=dict.fromkeys(seen, 0.9))
        said = count.table([row("drinking", "drinking"), row("drinking", "eating"), row("nothing"), row("nothing", "eating")])
        self.assertIn("| lamp | drinking | 2 | 1 | 0 | 1 |", said)
        self.assertIn("| lamp | nothing | 2 | 1 | 1 | 1 |", said)

    def test_a_kind_summed_over_its_labels(self):
        _, groups = count.labels(count.WIRE.read_text())
        row = dict(how="lamp", does="eating", seen={}, every=[{"tasting food": 0.2, "dining": 0.15, "drinking": 0.1}, {"eating chips": 0.4, "dining": 0.15}])
        self.assertEqual([(one["how"], one["seen"]) for one in count.summed([row], groups)], [("lamp, summed", {"eating": 0.55})])

    def test_the_clips(self):
        clips = json.loads((HERE / "clips.json").read_text())["clips"]
        self.assertEqual(collections.Counter(one["does"] for one in clips), {"drinking": 30, "eating": 30, "celebrating": 20, "nothing": 20})
        self.assertEqual(len({one["sha256"] for one in clips}), 100)


if __name__ == "__main__":
    unittest.main()
