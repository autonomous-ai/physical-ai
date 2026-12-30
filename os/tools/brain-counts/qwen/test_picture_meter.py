"""Synthetic records only. No device, network or saved lamp data."""
import contextlib
import gzip
import io
import json
from pathlib import Path
import tempfile
import unittest

import picture_meter as meter


def ask(key, at, size=90, cause="change", model="Qwen", turn=1):
    return {"by": "stream", "what": "asked", "id": key, "at_ms": at,
            "words": {"text": "PRIVATE"}, "facts": {"cause": cause, "model": model,
            "round": turn, "pictures_kb": size}}


def encode(rows):
    return b"".join(json.dumps(row).encode() + b"\n" for row in rows)


class TestPictureMeter(unittest.TestCase):
    def sample(self, rows, end=3_600_000, extra=b""):
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, "day.one.jsonl").write_bytes(encode(rows) + extra)
            return meter.read_record(tmp, 0, end)

    def test_cross_midnight(self):
        self.assertEqual(meter.time_ms("2026-12-31T00:01") - meter.time_ms("2026-12-30T23:59"), 120000)
        self.assertEqual(meter.time_ms("1970-01-01T07:00"), 0)

    def test_overlap_gzip_and_partial_replies(self):
        rows = [ask("a", 0, 102, "clock"), ask("b", 300, 40), ask("c", 1000),
                ask("d", 130, 0, "skills"), ask("d", 131, None, "skills", turn=2),
                ask("e", 10, 0, "once"), ask("f", 200, 99, model="other"),
                {"by": "stream", "what": "answered", "id": "a", "at_ms": 800, "facts": {"ended": "failed"}}]
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, "day.1.jsonl").write_bytes(encode(rows[:2]))
            Path(tmp, "day.2.jsonl.gz").write_bytes(gzip.compress(encode(rows[4:])) +
                                                    gzip.compress(encode(rows[:4][::-1])))
            s = meter.read_record(tmp, 0, 1000)
        self.assertTrue(s.usable())
        self.assertEqual((s.asks[meter.STEP], s.sizes[meter.STEP]), (2, 142))
        self.assertEqual(s.causes, dict(change=1, clock=1, skills=1, once=1))
        self.assertEqual(s.audit, {"duplicates": 2, "other rounds": 1, "other model": 1})

    def test_savings_are_hours_not_raw_totals(self):
        a = self.sample([ask("PRIVATE", 0, 100), ask("b", 3_600_000)])
        b = self.sample([ask("PRIVATE", 0, 60), ask("b", 1_800_000)], 1_800_000)
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            meter.compare([("old", a), ("new", b)])
        self.assertIn("-20.0%", output.getvalue())
        self.assertNotIn("PRIVATE", output.getvalue())

    def test_bad_input_never_claims_savings(self):
        base = self.sample([ask("a", 0), ask("z", 3_600_000)])
        for broken in (self.sample([ask("a", 0)]),
                       self.sample([ask("a", 0), ask("z", 3_600_000)], extra=b"not json"),
                       self.sample([ask("a", 0), ask("a", 0, 3), ask("z", 3_600_000)]),
                       self.sample([ask("a", 0, None), ask("z", 3_600_000)]),
                       self.sample([ask("a", 0, -1), ask("z", 3_600_000)]),
                       self.sample([ask("a", 0, cause="PRIVATE"), ask("z", 3_600_000)]),
                       self.sample([ask("a", 0, model=None), ask("z", 3_600_000)]),
                       self.sample([{"at_ms": 0}, {"at_ms": 3_600_000}])):
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                meter.compare([("old", base), ("new", broken)])
            self.assertNotIn("%", output.getvalue())
            self.assertNotIn("PRIVATE", output.getvalue())

    def test_skill_checks_include_dropped_unanswered_and_second_calls(self):
        def skill(key, at, turn=1):
            row = ask(key, at, 0, "skills", turn=turn)
            if turn == 2:
                row["facts"] = {"round": 2}
            row["words"] = {"messages": [
                {"role": "system", "content": {"part": "ref"}},
                {"role": "user", "content": "PRIVATE\n🚦"},
            ]}
            return row

        def end(key, how):
            return {"id": key, "at_ms": 4_000_000, "by": "stream", "what": "answered",
                    "facts": {"ended": how, "round": 1}}
        content = "PRIVATE answer"
        rows = [end("gone", "over_it_happened"), end("done", "whole"), end("fail", "failed"),
                skill("done", 2, 2), skill("gone", 0), skill("gone", 0),
                skill("done", 1), skill("fail", 4), skill("missing", 9),
                {"what": "part", "is": "ref", "text": content}]
        s = self.sample(rows)
        name = "whether a skill fits"
        self.assertEqual((s.asks[name], s.retries[name]), (4, 1))
        self.assertEqual(s.outcomes[name], {"whole": 1, "other end": 1, "failed": 1, "unmatched": 1})
        messages = skill("a", 0)["words"]["messages"]
        messages[0]["content"] = content
        amount = sum(meter.encoded(msg) for msg in messages)
        self.assertEqual(s.skill_bytes, {"whole": 2 * amount, "other end": amount,
                                        "failed": amount, "unmatched": amount})
        self.assertEqual(self.sample(rows[:-1]).skill_bytes["unknown"], 5)
        captured = io.StringIO()
        with contextlib.redirect_stdout(captured):
            meter.compare([("old", s)])
        self.assertNotIn("PRIVATE", captured.getvalue())

    def test_repeat_start_belongs_to_its_own_window(self):
        first = ask("pair", -1, 0, "skills")
        second = ask("pair", 0)
        second["facts"] = {"round": 2}
        edge = ask("after", 1000)
        name = "whether a skill fits"
        rows = [second, edge, first, second, first]
        s = self.sample(rows, 1000)
        self.assertTrue(s.usable())
        self.assertEqual((s.asks[name], s.retries[name]), (0, 1))
        self.assertEqual(s.skill_bytes["unknown"], 1)
        self.assertFalse(self.sample([second, edge], 1000).usable())
        first["facts"]["model"] = "other"
        other = self.sample(rows + [ask("step", 10)], 1000)
        self.assertTrue(other.usable())
        self.assertEqual(other.retries[name], 0)

    def test_adjacent_windows_count_each_send_once(self):
        import meter as hourly
        first = ask("pair", 59_999, 0, "skills")
        second = ask("pair", 60_000)
        second["facts"] = {"round": 2}
        name = "whether a skill fits"
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, "day.1.jsonl").write_bytes(encode([second, ask("edge", 120_000)]))
            Path(tmp, "day.2.jsonl.gz").write_bytes(gzip.compress(encode([first, second, first, ask("s", 0)])))
            journal = Path(tmp, "j.txt")
            journal.write_text("".join(
                f"{t}.000000 lamp x[1]: pai-mind: an ask: {what}, told 1 bytes, "
                "functions 0, lines 1; 500 tokens, 0 known from before, 50 in the answer; "
                "headers at 900 ms, begun at 900 ms\n" for t, what in ((1, "a step"), (61, name), (62, name))))

            def sends(start, stop):
                row = hourly.side("edge", start, stop, tmp, [journal, journal])
                self.assertFalse(row["wrong"])
                return row["rows"][name]["begun"] * row["hours"]

            self.assertEqual([sends(0, 60_000), sends(60_000, 120_000), sends(0, 120_000)], [1, 1, 2])

    def test_answer_crossing_start_does_not_create_an_ask(self):
        import meter as hourly
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, "day.1.jsonl").write_bytes(encode([
                ask("old", -100), ask("inside", 300), ask("end", 60000)]))
            journal = Path(tmp, "j.txt")
            journal.write_text("".join(
                f"{t}.000000 lamp x[1]: pai-mind: an ask: a step, told 1 bytes, functions 0, "
                "lines 1; 500 tokens, 0 known from before, 50 in the answer; "
                "headers at 900 ms, begun at 900 ms\n" for t in (1, 2)))
            measured = hourly.side("crossing", 0, 60000, tmp, [journal])
            step = measured["rows"][meter.STEP]
            self.assertEqual((step["begun"], step["answered"], step["read"]), (60, 120, 30000))

    def test_empty_hour_is_flagged(self):
        s = self.sample([ask("a", 0), ask("end", 7_200_000)], 7_200_000)
        self.assertFalse(s.usable())
        self.assertEqual(s.audit["empty hours"], 1)

    def test_image_bound(self):
        self.assertEqual(meter.image_bound("where a thing is", 130, 0), (130, "upper"))
        for kind in ("what it sees", "a moment kept", "a step"):
            self.assertEqual(meter.image_bound(kind, 50, 200), (200, "upper"))
            self.assertEqual(meter.image_bound(kind, 50, 200, 0), (0, "exact"))
        self.assertEqual(meter.image_bound("new kind", 80, 90), (None, "unknown"))


if __name__ == "__main__":
    unittest.main()
