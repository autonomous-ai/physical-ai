"""Synthetic dry runs. No lamp, microphone or network needed."""
import contextlib
import io
import unittest

import exits


def run(three=False, lag=200, hole=False, extra=False, drop=False):
    def rows():
        start = 0
        for seconds, _, departure in exits.schedule(three):
            n = 0 if departure or not start else 3 if seconds == 13 else 1
            for ms in range(0, seconds * 1000, 200):
                if hole and departure and 30000 <= ms <= 35000:
                    continue
                count = 1 if extra and departure and 30000 <= ms < 32000 else n
                yield exits.EYES, start + ms, {"faces": [{"confidence": .9}] * count}
                yield exits.world.WORLD, start + ms + lag, {} if drop else {"people_in_view": count}
            start += seconds * 1000

    with contextlib.redirect_stdout(io.StringIO()):
        return exits.report(0, three, rows())


class TestExits(unittest.TestCase):
    def test_shared_and_single(self):
        for three, duration in ((False, 1095), (True, 1263)):
            self.assertEqual(sum(s for s, _, _ in exits.schedule(three)), duration)
            self.assertEqual(run(three), (12, 12, 12, ["200 ms"] * 12))

    def test_half_second_inclusive(self):
        self.assertEqual(run(lag=500)[:3], (12, 12, 12))
        self.assertEqual(run(lag=501)[:3], (0, 12, 12))

    def test_no_covered_minute(self):
        self.assertEqual(run(hole=True)[:3], (12, 12, 1))
        self.assertEqual(run(extra=True), (24, 24, 1, ["200 ms"] * 12))

    def test_absent_count_is_not_empty(self):
        self.assertEqual(run(drop=True), (0, 0, 0, ["unscored"] * 12))


if __name__ == "__main__":
    unittest.main()
