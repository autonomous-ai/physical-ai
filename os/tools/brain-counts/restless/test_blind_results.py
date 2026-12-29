from collections import Counter
from itertools import product
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import blind_results as results


def day(stamp, size, heard, held=0):
    grades = "\n".join(f"{i:02} Y" for i in range(1, size + 1))
    key = "\n".join(f"{i:02}  {'a+c' if i <= held else 'a'}  "
                    f"{'heard' if i <= heard else 'unheard'}" for i in range(1, size + 1))
    return dict(day=stamp, build="a" * 40, openings=size, key=key,
                rooms16=grades, reviewer5=grades, arena=grades)


class Three(unittest.TestCase):
    def test_all_27_votes(self):
        for votes in product("YNU", repeat=3):
            expected = next((k for k, n in Counter(votes).items() if n >= 2), "split")
            with self.subTest(votes=votes):
                self.assertEqual(results.vote(*votes), expected)

    def test_two_days_and_independent_thresholds(self):
        first = day("2026-12-30", 19, 18, 19)
        last = day("2026-12-31", 1, 0)
        self.assertIn("too few", results.report(results.count([first])["a"]))
        counts = results.count([first, last])
        self.assertIn("worth it 20, heard 18, held", results.report(counts["a"]))
        self.assertIn("worth it 19, heard 18, too few", results.report(counts["c"]))
        lower = day("2026-12-30", 19, 17, 19)
        counts = results.count([lower, day("2026-12-31", 1, 0, 1)])
        for group in ("a", "c"):
            self.assertIn("worth it 20, heard 17, missed", results.report(counts[group]))

    def test_numbered_join_keeps_unknown_and_split_out(self):
        data = day("2026-12-30", 5, 3, 3)
        data.update(rooms16="01 U\n02 Y\n03 U\n04 Y\n05 N",
                    reviewer5="05 N\n04 Y\n03 Y\n02 N\n01 U",
                    arena="03 Y\n04 N\n05 U\n01 N\n02 U")
        counts = results.count([data])
        self.assertEqual(counts["a"], {"Y": 2, "heard": 1, "split": 1, "U": 1, "N": 1})
        self.assertEqual(counts["c"], {"Y": 1, "heard": 1, "split": 1, "U": 1})

    def test_against_mixed_sampler_key(self):
        import blind_day
        from test_blind_day import day as scenes
        key = blind_day.render(list(scenes()), "key")
        data = day("2026-12-30", len(key), 0)
        data["key"] = "\n".join(key)
        counts = results.count([data])
        self.assertEqual(counts["a"], {"Y": 24, "heard": 12})
        self.assertEqual(counts["c"], {"Y": 8, "heard": 4})

    def test_duplicate_field(self):
        with self.assertRaises(ValueError):
            results.unique_fields([("arena", "01 Y"), ("arena", "01 N")])

    def test_no_rounding_before_comparison(self):
        self.assertIn("missed", results.report(Counter(Y=201, heard=180)))
        self.assertIn("held", results.report(Counter(Y=201, heard=181)))

    def test_rejects_mixed_builds_or_a_day_twice(self):
        first = day("2026-12-30", 10, 9)
        for other in [first, dict(first, day="2026-12-31", build="b" * 40)]:
            with self.assertRaises(ValueError):
                results.count([first, other])

    def test_refuse_incomplete_or_duplicate_input(self):
        data = day("2026-12-30", 2, 1)
        for change in [dict(arena="01 U"), dict(rooms16="1 Y\n01 N"), dict(openings=3),
                       dict(reviewer5="01 Y\n03 N"), dict(key="01 a heard\n01 a unheard"),
                       dict(key="01 c heard\n02 a unheard"), dict(arena="01 ?\n02 Y")]:
            with self.assertRaises(ValueError):
                results.count([dict(data, **change)])


if __name__ == "__main__":
    unittest.main()
