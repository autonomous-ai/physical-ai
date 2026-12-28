"""Run with the same PYTHONPATH as video.py."""
from collections import Counter
import unittest

import video


def frame(i, x=0.68):
    points = [[x, 0.5, 0]] * 5
    for finger in range(4):
        for joint in range(4):
            points.append([x + (finger - 1) / 100, 0.43 - joint * 0.04, 0])
    hand = {"lm": points, "c": [x, 0.45], "palm": 0.07}
    return {"t": i / 16, "face": [0.45, 0.4, 0.1, 0.13], "hands": [hand]}


def replay(frames):
    row = {"frames": frames, "w": 640, "h": 480}
    return video.score(row, [(0, 3)])[0]


class Video(unittest.TestCase):
    def test_six_looks_but_shorter_time(self):
        result = replay([frame(i) for i in range(13)])
        self.assertEqual([result[s] for s in (video.BASE, video.FASTER, video.EQUAL_TIME)], [5, 6, 5])
        self.assertEqual(result["limit"], "too few looks")

    def test_movement_per_look(self):
        result = replay([frame(i, 0.6 + 0.006 * i) for i in range(23)])
        self.assertEqual(result[video.BASE], 5)
        self.assertEqual(result["limit"], "tracking, movement or rearming")
        self.assertEqual(result[video.EQUAL_TIME], 6)

    def test_held(self):
        result = replay([frame(i) for i in range(21)])
        self.assertEqual(result[video.BASE], 6)
        self.assertEqual(result[video.EQUAL_TIME], 6)
        self.assertAlmostEqual(result["size"], 192 * 0.07 / 0.55)

    def test_missing_and_out_of_position(self):
        def stage(**overrides):
            return video.prepare(dict(frame(0), **overrides), 640, 480)[2]
        self.assertEqual(stage(face=None), 0)
        self.assertEqual(stage(hands=[]), 1)
        self.assertEqual(stage(hands=frame(0, 0.9)["hands"]), 2)
        self.assertEqual(stage(hands=frame(0, 0.51)["hands"]), 4)

    def test_one_missing_look(self):
        for palms, label in (([], "palm"), ([{}], "landmarks"),
                             (None, "palm or landmarks (no palm rows)")):
            frames = [frame(i) for i in range(21)]
            frames[12].update(hands=[], palms=palms)
            result = replay(frames)
            self.assertEqual(result[video.BASE], 5)
            self.assertEqual(result["limit"], label)

    def test_best_six_and_gaps(self):
        self.assertEqual(video.limit([(0, None)] + [(5, None)] * 5, 6), "near face")
        for i, why in enumerate(("reach", "open palm", "position"), start=2):
            run = [(0, None), (i, None)] + [(5, None)] * 5
            self.assertEqual(video.limit(run, 6), why)

    def test_midpoints_end_when_said(self):
        frames = [dict(frame(i), palms=[{}]) for i in range(33)]
        for duration in (12, 32):
            cost = Counter()
            result = video.score(dict(w=640, h=480, frames=frames[:duration + 1]),
                                 [(0, 2), (0, 1)], cost)
            self.assertTrue(result[0][video.PENDING])
            self.assertTrue(result[1][video.PENDING])
            self.assertEqual(cost["extra frames"], 3)
            self.assertEqual(cost["extra landmarks known"], 3)
            self.assertEqual(cost["over-budget adjacent pairs"], 0)

    def test_no_request_without_candidate(self):
        frames = [frame(i, 0.51) for i in range(25)]
        cost = Counter()
        result = video.score(dict(w=640, h=480, frames=frames), [(0, 2)], cost)
        self.assertFalse(result[0][video.PENDING])
        self.assertEqual(cost["extra frames"], 0)

    def test_two_palms_exhaust_landmark_budget(self):
        frames = [dict(frame(i), palms=[{}, {}]) for i in range(13)]
        cost = Counter()
        video.score(dict(w=640, h=480, frames=frames), [(0, 2)], cost)
        self.assertEqual(cost["extra frames"], 3)
        self.assertEqual(cost["extra landmarks known"], 6)
        self.assertEqual(cost["over-budget adjacent pairs"], 6)

    def test_one_extra_miss_can_lose_a_real_hold(self):
        frames = [frame(i) for i in range(21)]
        for i in (2, 6, 10, 14, 18):
            frames[i]["hands"] = []
        cost = Counter()
        r = video.score(dict(w=640, h=480, frames=frames), [(0, 2)], cost)[0]
        self.assertEqual(r[video.BASE], 6)
        self.assertFalse(r[video.PENDING])

    def test_cannot_invent_more_frames(self):
        with self.assertRaises(ValueError):
            list(video.samples([0, 0.25, 0.5], 8))


if __name__ == "__main__":
    unittest.main()
