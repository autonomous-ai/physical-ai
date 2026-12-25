"""Run with python3 -B -I visits-test.py. Only the scene maker and the recording checker run here."""
import datetime
import json
import random
import runpy
import unittest
from collections import Counter
from pathlib import Path

here = Path(__file__).resolve().parent
visits = runpy.run_path(str(here / "made-scene.py"))["visits"]
result = runpy.run_path(str(here / "check.py"))["visit_result"]


def sample(seed):
    return visits(random.Random(f"visits-{seed}"), seed, datetime.date(2026, 12, 25))


def prompt(profile, time=""):
    day = datetime.datetime.fromisoformat(profile["last"]).strftime("%A %-d %B")
    return (f"Who is with you now, from before.\n{profile['name']} enjoys {profile['hobby']}.\n"
            f"on {day} (the day before was elsewhere):\n  - they said: {profile['place']} {time}")


def request(text):
    return {"body": {"messages": [{"role": "system", "content": text}]}}


class Returns(unittest.TestCase):
    def test_matrix(self):
        seen, counts = set(), Counter()
        for seed in range(1, 101):
            events, turns, cases = sample(seed)
            self.assertEqual((events, turns, cases), sample(seed))
            frame, = cases
            counts[frame["kind"]] += 1
            seen.add(tuple(events))
            for person in frame["profiles"]:
                for field in ("name", "hobby", "place"):
                    self.assertNotIn(person[field], json.dumps([events, turns]))
        self.assertEqual(len(seen), 100)
        self.assertEqual(counts, dict(hour=20, morning=20, week=20, two=20, stranger=20))

    def test_old_visit_takes_the_exchange_day(self):
        for seed in (2, 3):
            _, _, (case,) = sample(seed)
            ask = case["asks"][0]
            page = prompt(case["profiles"][0])
            self.assertEqual(result(case, ask, request(page)), [])
            self.assertIn("conversation date missing or wrong", result(case, ask, request(page.replace("on ", "after "))))
            self.assertIn("conversation missing", result(case, ask, request(page.split("on ")[0])))

    def test_hour_needs_more_than_a_date(self):
        _, _, (case,) = sample(1)
        ask = case["asks"][0]
        page = prompt(case["profiles"][0])
        self.assertEqual(result(case, ask, request(page)), ["date only for the one-hour return"])
        self.assertEqual(result(case, ask, request(page + " an hour ago")), [])

    def test_switch_and_stranger(self):
        for seed in (4, 5):
            _, _, (case,) = sample(seed)
            a, b = case["profiles"]
            ask = case["asks"][1]
            right = "" if ask["who"] is None else prompt(b, "an hour ago")
            self.assertEqual(result(case, ask, request(right)), [])
            for piece in ("hobby", "name", "place", "person"):
                self.assertTrue(result(case, ask, request(right + " " + a[piece])))


if __name__ == "__main__":
    unittest.main()
