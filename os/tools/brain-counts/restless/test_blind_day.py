import contextlib
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import blind_day as blind


def state(at, visit, age=100, **kw):
    return at, "world/state", dict(at_ms=at, here=dict(someone=True, since_us=visit),
                                  people=[dict(here_s=age, near=True, visit={"id": "stay"})], **kw)


def ask(at, name, **kw):
    return at, "act/request", {"from": "thought", "id": name,
                               "action": {"kind": "talk", "what": "private umbrella"}, **kw}


def day():
    for i in range(24):
        at = 500_000 * (i + 1)
        key = f"private-{i}"
        visit = (at - 100_000) * 1000
        for seconds in range(61, 0, -1):
            yield state(at - seconds * 1000, visit, age=100-seconds)
        yield state(at - 100, visit)
        yield ask(at, key)
        yield state(at + 200, visit)
        if i % 3 == 0:
            yield at + 250, "mind/decision", dict(cause_id=key, quiet="others_are_talking")
        if i % 2 == 0:
            yield at + 300, "act/progress", dict(kind="speech", status="done", id=key, heard=8)


class TestDay(unittest.TestCase):
    def test_complete_cohort_and_key(self):
        rows = list(day())
        chosen = blind.cohort(rows)
        self.assertEqual(len(chosen), 24)
        self.assertNotEqual([m["first"] for m in chosen], sorted(m["first"] for m in chosen))
        data = blind.render(rows, "blind")
        self.assertEqual(data, blind.render(rows, "blind"))
        self.assertEqual([line.split()[0] for line in data], [f"{i:02d}" for i in range(1, 25)])
        self.assertTrue(all("arrived last minute no  said before no" in s for s in data))
        for secret in ["private", "heard", "held", "others_are_talking", "a+c"]:
            self.assertNotIn(secret, " ".join(data))
        key = blind.render(rows, "key")
        self.assertEqual(sum(s.endswith("  heard") for s in key), 12)
        self.assertEqual(sum("a+c" in s for s in key), 8)
        self.assertEqual(sum("a+c  heard" in s for s in key), 4)
        self.assertNotIn("private", " ".join(key))
        self.assertEqual(data, blind.render([r for r in rows if r[1] in {"act/request", "world/state"}], "blind"))

    def test_arrival_on_monotonic_clock_and_second_arrival(self):
        times = list(range(239_000, 301_000, 1000))
        worlds = [state(at, 240_000_000)[2] for at in times]
        i = len(times) - 1
        self.assertEqual(blind.arrival(times, worlds, i, 300_000), "no")
        worlds[-3]["people"][0]["here_s"] = 57
        self.assertEqual(blind.arrival(times, worlds, i, 300_000), "yes")
        worlds[-3]["people"][0]["here_s"] = 58
        self.assertEqual(blind.arrival(times, worlds, i, 300_000), "no")
        worlds[-1]["here"]["since_us"] += 1000
        self.assertEqual(blind.arrival(times, worlds, i, 300_000), "yes")
        self.assertEqual(blind.arrival(times, worlds, i, 300_001), "no")
        worlds[-1]["here"]["since_us"] = 301_000_000
        self.assertEqual(blind.arrival(times, worlds, i, 300_000), "unknown")
        self.assertEqual(blind.arrival([5], [{}], 0, 5), "unknown")

    def test_already_gone_at_opening_and_no_future_look(self):
        rows = [state(t, 5) for t in range(155_000, 215_000, 1000)]
        rows.extend([ask(214_990, "x"), state(215_000, 5), state(215_001, 5, age=0)])
        rows[45] = state(200_000, 5, age=2)
        self.assertIn("arrived last minute yes", blind.render(rows, "blind")[0])
        rows[45] = state(200_000, 5)
        self.assertIn("arrived last minute no", blind.render(rows, "blind")[0])

    def test_said_before(self):
        def said(text="private umbrella", when=10, **kw):
            return blind.repeated("private umbrella", 20, [(when, dict(text=text, **kw))], {"own"})
        self.assertEqual(said(by="lamp"), "yes")
        self.assertEqual(said("Private umbrella!"), "yes")
        self.assertEqual(said(when=20), "no")
        self.assertEqual(said(when=21), "no")
        self.assertEqual(said(by="person"), "no")
        self.assertEqual(said(ask="own"), "no")
        self.assertEqual(said(cut=True), "unknown")
        self.assertEqual(said(private_read=True), "unknown")
        self.assertEqual(blind.repeated("你好", 20, [(1, {"text":"再见"})], set()), "no")

    def test_same_day_repeat_after_other_visit(self):
        rows = [state(100_000, 1), (101_000, "voice/line", dict(by="lamp", text="private umbrella")),
                state(300_000, 2), ask(301_000, "x"), state(301_250, 2)]
        line, = blind.render(rows, "blind")
        self.assertIn("said before yes", line)
        self.assertNotIn("private", line)

    def test_blocked_and_missing_records_do_not_get_a_success_rate(self):
        rows = [state(200_000, 5), ask(201_000, "x"),
                state(202_000, 5, signals={"in_need_us": 4})]
        for sample in [rows, [], [rows[1]]]:
            with self.assertRaises(ValueError):
                blind.render(sample, "blind")

    def test_no_lookahead_or_private_text(self):
        rows = [state(200_000, 5), ask(201_000, "x", withheld="private"),
                state(210_000, 5), ask(210_001, "x-again-1")]
        result, = blind.render(rows, "holder")
        self.assertNotIn("private", result)
        self.assertIn("said before unknown", result)
        self.assertIn("[unknown]", result)

    def test_following_visitor_is_excluded(self):
        rows = [state(200_000, 5), ask(201_000, "x"), state(202_000, 6)]
        self.assertFalse(blind.cohort(rows))

    def test_real_reader_and_terminal_guard(self):
        with tempfile.TemporaryDirectory() as folder:
            p = Path(folder) / "input.jsonl"
            p.write_text("".join(json.dumps(dict(t=k, at=t, b=b)) + "\n" for t, k, b in day()))
            with patch.object(sys, "argv", ["blind", folder]), contextlib.redirect_stdout(io.StringIO()) as out:
                blind.main()
            self.assertEqual(out.getvalue().splitlines(), blind.render(list(day()),"blind"))
            with patch.object(sys, "argv", ["blind", "--holder", folder]), contextlib.redirect_stdout(io.StringIO()), \
                    contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                blind.main()


if __name__ == "__main__":
    unittest.main()
