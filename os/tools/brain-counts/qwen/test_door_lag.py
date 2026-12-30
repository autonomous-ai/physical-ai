"""Independent clock and sheet fixtures for door_lag. All times synthetic."""
import csv
import gzip
import io
import json
import pathlib
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stdout

from door_lag import Count, Index, Mark, check, marks, report, timestamp


def ask(key, at, **facts):
    return dict(by="stream", what="asked", id=key, at_ms=at,
                facts={"round": 1, "cause": "change", "model": "Qwen", **facts})


def reply(key, at, first=200, state="whole", **facts):
    return dict(by="stream", what="answered", id=key, at_ms=at,
                facts={"round": 1, "ended": state, "first_ms": first,
                       "last_ms": 280, "took_ms": 300, **facts})


def count(rows, sheet):
    result = Count()
    result.add(Index.read(rows), sheet)
    return result


class LagTest(unittest.TestCase):
    def test_retry_and_unrelated_fast_answer(self):
        rows = [ask("cut", 1100), reply("cut", 1400, 5, "failed"),
                ask("other", 1500), reply("other", 1800, 10),
                ask("retry", 9000), reply("retry", 9300)]
        sheet = marks(io.StringIO("event_id,at_ms,thought_id\na,1700000001000,retry\nb,1700000008000,retry\nc,1700000008000,\n"))
        for row in rows:
            row["at_ms"] += 1700000000000
        measured = count(rows, sheet)
        self.assertEqual(measured.samples, [(8000, 200, 8200), (1000, 200, 1200)])
        self.assertEqual(measured.status, {"whole": 2, "miss": 1})

    def test_duplicate_exports_and_reversed_order(self):
        rows = [reply("s", 350), ask("s", 50), ask("s", 70, round=2), reply("s", 90, round=2)]
        self.assertEqual(count(rows * 2, [Mark(0, "s", 50)]).samples, [(50, 200, 250)])
        for extra in (ask("s", 60), reply("s", 350, 100)):
            self.assertEqual(count(rows + [extra], [Mark(0, "s", None)]).status, {"conflict": 1})

    def test_exact_start_only(self):
        rows = [ask("x", 1700000000050), reply("x", 1700000000350)]
        sheet = "event_id,at_ms,asked_ms\na,1700000000050,1700000000050\nb,1700000000000,1700000000049\n"
        self.assertEqual(count(rows, marks(io.StringIO(sheet))).status,
                         {"whole": 1, "unresolved start": 1})
        self.assertEqual(count(rows + [ask("y", 1700000000050)], marks(io.StringIO(sheet))).status,
                         {"unresolved start": 2})
        self.assertEqual(count(rows, [Mark(0, "x", 40)]).samples, [])

    def test_missing_clock_and_wrong_links(self):
        rows = [ask("before", 5), reply("before", 305), ask("cut", 50), reply("cut", 350, 0, "cut"),
                ask("lost", 60), ask("foreign", 70, model="other"), ask("another", 80, cause="once")]
        for i, first in enumerate((None, 290, -1, False, 301)):
            rows += [ask(str(i), 100), reply(str(i), 400, first)]
        keys = ["before", "cut", "lost", "foreign", "another"] + list(map(str, range(5)))
        result = count(rows, [Mark(10, k, None) for k in keys])
        self.assertEqual(result.status, {"ask predates event": 1, "incomplete": 1, "missing end": 1,
                                         "unknown ask": 2, "bad clock": 5})
        self.assertEqual(result.samples, [])

    def test_bad_sheet(self):
        for sheet in ("", "event_id,at_ms,thought_id\n", "event_id,at_ms\na,50\n",
                      "event_id,at_ms,thought_id\na,1700000000030,x\na,1700000000030,x\n",
                      "event_id,at_ms,thought_id\na,1700000000050\n", "event_id,at_ms,thought_id\na,1700000000,x\n",
                      "event_id,at_ms,asked_ms\na,1700000000005,-1\n"):
            with self.assertRaises((csv.Error, ValueError)):
                list(marks(io.StringIO(sheet)))

    def test_total_percentiles_and_coverage(self):
        result = count([ask("x", 1000), reply("x", 1300)], [Mark(i, "x", None) for i in range(10)])
        self.assertEqual(result.percentiles(2), (1195, 1199))
        with redirect_stdout(io.StringIO()) as out:
            report(result, count([], [Mark(20, "", None)]))
        self.assertIn("door never", out.getvalue())

    def test_misses_count_as_latest_and_equal_sides_are_not_later(self):
        def side(lags, misses=0, status="miss"):
            each = Count(samples=[(ms, 0, ms) for ms in lags])
            each.status.update({"whole": len(lags), status: misses} if misses else {"whole": len(lags)})
            return each

        def said(*sides):
            with redirect_stdout(io.StringIO()) as out:
                return report(*sides), out.getvalue()
        lags = [2000 + 100 * n for n in range(40)]
        self.assertEqual(said(side(lags), side(lags))[0], "NOT SHOWN TO BE LATER")
        self.assertEqual(said(side(lags), side([ms * 2 for ms in lags]))[0], "LATER")
        # The slow ones are dropped: those left are faster, and it's later all the same.
        verdict, text = said(side(lags), side(lags[:28], 12))
        self.assertEqual(verdict, "LATER")
        self.assertIn("p90: before 5500, door never", text)
        self.assertEqual(said(side(lags), side(lags[:28], 12, "incomplete"))[0], None)

    def test_misses_and_bounds(self):
        from door_lag import bounds, comparison, NEVER

        def ranks(n, ms, miss=0):
            r = Count(samples=[(0, ms, ms)] * n)
            r.status.update({"whole": n, "miss": miss, "ask predates event": 100 - n - miss})
            return bounds(r, 90)

        self.assertEqual(comparison(ranks(97, 10000, 3), ranks(97, 8000, 3)), "NO LATER")
        self.assertEqual(comparison(ranks(100, 10000), ranks(60, 8000, 40)), "LATER")
        self.assertEqual(ranks(90, 8000, 10), (8000, 8000))
        self.assertEqual(ranks(89, 8000, 10), (8000, NEVER))
        self.assertEqual(comparison(ranks(100, 10000), ranks(89, 8000, 10)), "UNKNOWN")
        self.assertEqual(comparison(ranks(99, 10000), ranks(99, 8000)), "NO LATER")
        self.assertEqual(comparison(ranks(0, 0, 100), ranks(0, 0, 100)), "UNKNOWN")

    def test_friend(self):
        csv_text = "event_id,at_ms,thought_id,friend\na,1700000000000,,act\n"
        self.assertEqual(next(marks(io.StringIO(csv_text))).friend, "act")
        with self.assertRaises(ValueError):
            list(marks(io.StringIO(csv_text.replace("act", "invalid"))))

    def test_evidence_gap_is_neither_a_miss_nor_a_known_first_answer(self):
        from door_lag import bounds, NEVER
        header = "event_id,at_ms,thought_id,friend,coverage,uncertainty_ms\n"
        rows = [ask("x", 1700000000100), reply("x", 1700000000400)]
        sheet = header + ("a,1700000000000,,act,gap,0\n"
                          "b,1700000000000,x,no,gap,40\n"
                          "c,1700000000000,,act,full,0\n")
        measured = count(rows, marks(io.StringIO(sheet)))
        self.assertEqual(measured.status, {"miss": 1, "recording gap": 2})
        self.assertEqual(bounds(measured, 50), (0, NEVER))
        self.assertEqual(bounds(measured, 90), (NEVER, NEVER))
        for invalid in ("full,-1", "other,0", "full,"):
            with self.assertRaises(ValueError):
                list(marks(io.StringIO(header + "a,1700000000000,,act," + invalid)))

    def test_clock_bounds_can_change_order(self):
        from door_lag import bounds, comparison
        header = "event_id,at_ms,thought_id,friend,coverage,uncertainty_ms\n"
        rows = [ask("x", 1700000001000), reply("x", 1700000001300)]
        sheet = header + ("a,1700000000300,x,act,full,0\n"
                          "b,1700000000000,x,act,full,900\n")
        measured = count(rows, marks(io.StringIO(sheet)))
        self.assertEqual(bounds(measured, 50), (300, 900))
        self.assertEqual(bounds(measured, 90), (900, 2100))
        self.assertEqual(comparison((1500, 1500), bounds(measured, 90)), "UNKNOWN")

    def test_rounded_events_still_show_center_shuffle(self):
        def side(factor):
            result = Count(samples=[(i * factor, 0, i * factor) for i in range(2000, 6000, 100)],
                           errors=[500] * 40)
            result.status["whole"] = 40
            return result

        with redirect_stdout(io.StringIO()) as out:
            self.assertEqual(report(side(1), side(1)), "NOT SHOWN TO BE LATER")
            self.assertEqual(report(side(1), side(2)), "LATER")
        self.assertIn("maximum ±ms 500", out.getvalue())
        self.assertIn("Observed p50 and p90 together: UNKNOWN", out.getvalue())
        self.assertIn("comparable rounding", out.getvalue())
        broken = side(2)
        broken.status["recording gap"] = 1
        with redirect_stdout(io.StringIO()) as out:
            self.assertIsNone(report(side(1), broken))
        self.assertNotIn("Exploratory shuffle", out.getvalue())

    def test_window_start_and_end(self):
        data = Index.read([ask("x", 10), reply("x", 310, 0), ask("y", 20),
                           reply("y", 320, 100, "cut"), ask("z", 30)])
        with redirect_stdout(io.StringIO()):
            self.assertEqual(check(data, 10, 30), ({"whole": 1, "incomplete": 1}, 2, 0))
            self.assertEqual(check(data, 30, 31), ({"missing end": 1}, 0, 1))

    def test_cli_no_content(self):
        start = timestamp("2026-12-30", "15:50:04")
        rows = [ask("private-key", start), reply("private-key", start + 300)]
        with tempfile.TemporaryDirectory() as top:
            folder = pathlib.Path(top)
            with gzip.open(folder / "day.1.jsonl.gz", "wt") as f:
                for row in rows:
                    print(json.dumps(dict(row, words={"text": "private-words"})), file=f)
            sheet = folder / "private-file.csv"
            sheet.write_text(f"event_id,at_ms,thought_id\nprivate-id,{start-1000},private-key\n")
            after = folder / "private-later.csv"
            after.write_text(f"event_id,at_ms,thought_id\nprivate-id,{start-1200},private-key\n")
            cmd = [sys.executable, "-B", str(pathlib.Path(__file__).with_name("door_lag.py"))]
            for args, expected in ((["--check", top, "2026-12-30", "15:50:04", "16:50:04"], "Starts 1"),
                                   (["--old", top, sheet, "--new", top, after], "1200 / 1200")):
                output = subprocess.check_output(cmd + args, text=True)
                self.assertIn(expected, output)
                self.assertNotIn("private-", output)
            pair = ["--old", top, sheet, "--new", top, after]
            failed = subprocess.run(cmd + pair * 2, capture_output=True, text=True)
            self.assertNotEqual(failed.returncode, 0)
            self.assertFalse(failed.stdout)
            self.assertNotIn("private-", failed.stderr)
            extra = folder / "extra.csv"
            extra.write_text(f"event_id,at_ms,thought_id\nsecond,{start-2000},private-key\n")
            later = folder / "later.csv"
            later.write_text(f"event_id,at_ms,thought_id\nsecond,{start-3000},private-key\n")
            output = subprocess.check_output(cmd + pair + ["--old", top, extra, "--new", top, later], text=True)
            self.assertIn("1200 / 2200", output.split("Pooled events")[1])
            self.assertIn("1400 / 3200", output.split("Pooled events")[1])
