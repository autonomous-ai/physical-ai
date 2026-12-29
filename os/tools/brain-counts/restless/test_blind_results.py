from collections import Counter
from hashlib import sha256
from itertools import product
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import blind_results as results


def day(stamp, size, heard, held=0):
    grades = "\n".join(f"{i:02} Y -" for i in range(1, size + 1))
    key = "\n".join(f"{i:02}  {'a+c' if i <= held else 'a'}  "
                    f"{'heard' if i <= heard else 'unheard'}" for i in range(1, size + 1))
    return dict(day=stamp, build="a" * 40, openings=size, key=key,
                rooms16=grades, reviewer5=grades, arena=grades)


def frozen(offset):
    record = day(f"2026-12-{30 + offset}", 24, 0)
    record["sample"] = f"print-{offset}"
    chosen = set(range(17 + 4 * offset, 21 + 4 * offset))
    record["key"] = "\n".join(f"{i:02} a+c {'heard' if i <= 14 or i in chosen else 'unheard'}"
                               for i in range(1, 25))
    record["reviewer5"] = "\n".join(f"{i:02} {'Y' if i <= 16 else 'N'} -" for i in range(1, 25))
    record["arena"] = "\n".join(f"{i:02} {'Y' if i in chosen else 'N'} -" for i in range(24, 0, -1))
    for role in results.READERS:
        header = f"@ {record['day']} {record['build']} {record['sample']} {role}"
        record[role] = f"{header}\n{record[role]}\nsalt test{offset}\n"
    return record


def manifest(days):
    return [dict(d, **{r: sha256(d[r].encode()).hexdigest() for r in (*results.READERS, "key")})
            for d in days]


class Seals(unittest.TestCase):
    def setUp(self):
        self.days = [frozen(0), frozen(1)]
        self.seals = manifest(self.days)

    def test_day_and_line_order_do_not_change_count(self):
        for days in [self.days, self.days[::-1]]:
            counts = results.count(results.verified(days, self.seals))
            self.assertEqual(counts["a"], {"Y": 40, "N": 8, "heard": 36})

    def test_swapped_whole_files_and_reused_ballot(self):
        a, b = self.days
        for role in (*results.READERS, "key"):
            with self.subTest(role=role), self.assertRaises(ValueError):
                results.verified([dict(a, **{role:b[role]}), dict(b, **{role:a[role]})], self.seals)
        with self.assertRaises(ValueError):
            results.verified([a, dict(b, arena=a["arena"])], self.seals)

    def test_different_snapshot_or_role_or_newline(self):
        a, b = self.days
        for update in [dict(sample=b["sample"]), dict(build="c" * 40), dict(openings=23),
                       dict(arena=a["reviewer5"]), dict(key=a["key"]+"\n")]:
            with self.assertRaises(ValueError):
                results.verified([dict(a, **update), b], self.seals)

    def test_missing_and_duplicate_days(self):
        with self.assertRaises(ValueError):
            results.verified(self.days[:1], self.seals)
        with self.assertRaises(ValueError):
            results.verified(self.days, self.seals + self.seals)

    def test_one_print_cannot_supply_two_separately_sealed_days(self):
        a = dict(day("2026-12-30", 10, 10), sample="print-A")
        a["arena"] = a["reviewer5"] = a["rooms16"].replace(" Y", " N", 1)
        b = dict(a, day="2026-12-31")

        def seal(record):
            result = dict(record)
            for role in (*results.READERS, "key"):
                header = f"@ {record['day']} {record['build']} {record['sample']} {role}"
                result[role] = header + "\n" + record[role]
            return result

        one = [seal(a)]
        tally = results.count(results.verified(one, manifest(one)))
        self.assertIn("too few", results.spoken_report(tally["spoken"]))
        for records in ([seal(a), seal(b)], [seal(b), seal(a)]):
            with self.assertRaisesRegex(ValueError, "sample"):
                results.verified(records, manifest(records))
        distinct = [seal(a), seal(dict(b, sample="print-B"))]
        tally = results.count(results.verified(distinct, manifest(distinct)))
        self.assertIn("heard 20, better quiet 2, held", results.spoken_report(tally["spoken"]))

    def test_bad_header_even_with_its_own_digest(self):
        a, b = self.days
        days = [dict(a, arena=b["arena"]), b]
        with self.assertRaises(ValueError):
            results.verified(days, manifest(days))


def context(size):
    return "\n".join(f"{n:02}  0.0 s  in view 0, near 0, facing 0  body none  "
                     "arrived last minute no  said before no" for n in range(1, size + 1))


class Reasons(unittest.TestCase):
    def test_all_64_ballots_leave_the_score_alone(self):
        for ballots in product(("Y -", "N -", "U -", "N unseen"), repeat=3):
            with self.subTest(ballots=ballots):
                d = day("2026-12-30", 1, 1, 1)
                for name, fields in zip(results.READERS, ballots):
                    d[name] = "01 " + fields
                d["context"] = context(1)
                t = results.count([d])
                grades = [b[0] for b in ballots]
                verdict = results.vote(*grades)
                self.assertEqual(t["spoken"], {verdict: 1})
                self.assertEqual(t["a"], t["c"])
                self.assertEqual(t["a"][verdict], 1)
                self.assertEqual(t["a"]["heard"], int(verdict == "Y"))
                self.assertEqual(t["reason"]["quiet"], grades.count("N"))
                self.assertEqual(t["reason"]["unseen"], ballots.count("N unseen"))
                self.assertEqual(t["reason"]["majority"], int(ballots.count("N unseen") >= 2))

    def test_sealed_reason_is_joined_by_number_and_day(self):
        a, b = frozen(0), frozen(1)
        for role in results.READERS:
            a[role] = a[role].replace("22 N -", "22 N unseen")
        b["reviewer5"] = b["reviewer5"].replace("22 N -", "22 N unseen")
        seals = manifest([a, b])
        for seal in seals:
            seal["context"] = context(24)
        t = results.count(results.verified([b, a], seals))
        self.assertEqual(t["reason"], {"quiet": 56, "unseen": 3, "majority": 1})
        self.assertEqual(t["a"]["N"], 8)
        altered = dict(a, arena=a["arena"].replace("N unseen", "N -"))
        with self.assertRaisesRegex(ValueError, "seal"):
            results.verified([altered, b], seals)

    def test_invalid_reasons_or_no_support_in_frozen_print(self):
        d = dict(day("2026-12-30", 1, 1), sample="print")
        for fields in ("Y unseen", "U unseen", "N", "Y", "N other", "N - unseen"):
            with self.subTest(fields=fields), self.assertRaises(ValueError):
                results.count([dict(d, rooms16="01 " + fields, context=context(1))])
        d.update(rooms16="01 N unseen", context=context(1))
        seals = manifest([d])
        # A context supplied alongside a vote cannot override the frozen one.
        for text in ("", context(2), context(1) + "  private", context(1).replace("01 ", "02 "),
                     context(1).replace("body none  ", "")):
            record = dict(seals[0], context=text, no_view=[1])
            with self.subTest(text=text), self.assertRaises(ValueError):
                results.count(results.verified([d], [record]))

    def test_zero_needs_a_current_face_reading(self):
        import blind_day
        from test_blind_day import ask
        for case, signals, allowed in [
                ("saw nobody", {"faces": {"at_us": 5_000_000}}, True),
                ("closed camera", {}, False),
                ("expired look", {"turn": {"state": "ended"}}, False),
                ("no reading", {"faces": None}, False)]:
            with self.subTest(case=case):
                state = dict(at_ms=5000, here=dict(someone=True, since_us=1),
                             people_in_view=0, signals=signals)
                rows = [ask(4900, "root"), (5000, "world/state", state)]
                line, = blind_day.render(rows, "blind")
                self.assertIn("in view 0," if allowed else "in view unknown,", line)
                self.assertEqual(results.unseen_allowed(line, 1), {1} if allowed else set())

    def test_three_readers_against_actual_public_rows(self):
        import blind_day
        from test_blind_day import ask
        def shoulders(score):
            return {"keypoints": [{}] * 5 + [dict(x=0.2, score=1), dict(x=0.8, score=score)]}
        d = dict(day("2026-12-30", 1, 1), sample="print", rooms16="01 N unseen")
        for faces in (0, 1, None):
            for signals, label in (({}, "none"), (None, "unknown"), (dict(body={}), "no points"),
                                   (dict(body=shoulders(0.8)), "somebody"),
                                   (dict(body=shoulders(0.1)), "faint")):
                if signals is not None:
                    signals["faces"] = dict(at_us=5_000_000)
                state = dict(at_ms=5000, here=dict(someone=True, since_us=1),
                             people_in_view=faces, signals=signals)
                rows = [ask(4900, "root"), (5000, "world/state", state)]
                line, = blind_day.render(rows, "blind")
                self.assertIn("body " + (label if faces is not None else "unknown"), line)
                seal, = manifest([d])
                seal["context"] = "# synthetic\n" + line + "\n"
                records = results.verified([d], [seal])
                if faces == 0 and label in ("none", "faint"):
                    self.assertEqual(results.count(records)["reason"]["unseen"], 1)
                else:
                    with self.assertRaisesRegex(ValueError, "unseen"):
                        results.count(records)


class Spoken(unittest.TestCase):
    def test_saying_everything_fails_even_when_every_worthwhile_line_was_heard(self):
        data = day("2026-12-30", 30, 30, 30)
        votes = data["rooms16"].replace(" Y", " N", 10)
        data.update(reviewer5=votes, arena=votes)
        counts = results.count([data])
        for group in ("a", "c"):
            self.assertIn("worth it 20, heard 20, held", results.report(counts[group]))
        self.assertEqual(counts["spoken"], {"N": 10, "Y": 20})
        self.assertIn("heard 30, better quiet 10, missed", results.spoken_report(counts["spoken"]))

    def test_twentieth_spoken_can_be_on_next_day(self):
        first = day("2026-12-30", 24, 19, 24)
        votes = first["rooms16"].replace(" Y", " N", 2)
        first.update(rooms16=votes, reviewer5=votes)
        self.assertIn("too few", results.spoken_report(results.count([first])["spoken"]))
        second = day("2026-12-31", 1, 1)
        for grade, expected in [("Y", "2, held"), ("N", "3, missed")]:
            second.update(rooms16=f"01 {grade} -", arena=f"01 {grade} -")
            days = [dict(d, sample="print-" + d["day"]) for d in (second, first)]
            counts = results.count(results.verified(days, manifest(days)))
            self.assertIn("heard 20, better quiet " + expected, results.spoken_report(counts["spoken"]))

    def test_unknown_and_split_are_heard_once_and_silence_is_excluded(self):
        data = day("2026-12-30", 4, 3, 2)
        data.update(rooms16="01 U -\n02 Y -\n03 N -\n04 N -",
                    reviewer5="04 N -\n03 N -\n02 N -\n01 U -",
                    arena="03 Y -\n04 Y -\n01 N -\n02 U -")
        self.assertEqual(results.count([data])["spoken"], {"U": 1, "split": 1, "N": 1})

    def test_zero_and_no_rounding(self):
        self.assertIn("too few", results.spoken_report(Counter()))
        self.assertIn("missed", results.spoken_report(Counter(N=21, Y=188)))
        self.assertIn("held", results.spoken_report(Counter(N=21, Y=189)))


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
        data.update(rooms16="01 U -\n02 Y -\n03 U -\n04 Y -\n05 N -",
                    reviewer5="05 N -\n04 Y -\n03 Y -\n02 N -\n01 U -",
                    arena="03 Y -\n04 N -\n05 U -\n01 N -\n02 U -")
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
            results.unique_fields([("arena", "01 Y -"), ("arena", "01 N -")])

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
        for change in [dict(arena="01 U -"), dict(rooms16="1 Y -\n01 N -"), dict(openings=3),
                       dict(reviewer5="01 Y -\n03 N -"), dict(key="01 a heard\n01 a unheard"),
                       dict(key="01 c heard\n02 a unheard"), dict(arena="01 ?\n02 Y -")]:
            with self.assertRaises(ValueError):
                results.count([dict(data, **change)])


if __name__ == "__main__":
    unittest.main()
