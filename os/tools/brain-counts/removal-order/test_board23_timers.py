"""Run with python3 -IB test_board23_timers.py. Synthetic records only."""
import base64
import gzip
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from board23_timers import START, END, count

LINE = ("hearing/line", {"line": "secret", "words": "secret"})
DIRECT = {"verb": "set_timer"}
BACK = dict(DIRECT, looked_back=True)


def decision(*acts, key="secret", **fields):
    return "mind/decision", dict(id=key, cause_id=key, cause="line", acts=acts, **fields)


class Routes(unittest.TestCase):
    def test_appended_and_republished(self):
        full = decision(DIRECT, {"verb": "set_reminder"}, BACK)
        decisions, calls, _, next_seen = count([full, LINE, decision(), full, decision(DIRECT)])
        self.assertEqual(decisions, {"untyped": 1})
        self.assertEqual(calls, {("untyped", "direct"): 1, ("untyped", "look back"): 1})
        self.assertIsNone(next_seen)

    def test_accepted_separate_from_requests(self):
        full = decision(dict(BACK, setting="accepted"), dict(DIRECT, setting="full"), DIRECT)
        _, calls, accepted, _ = count([LINE, full, full])
        self.assertEqual(sum(calls.values()), 3)
        self.assertEqual(accepted, {("untyped", "look back"): 1})

    def test_exclusions(self):
        verdict = ("call/verdict", {"line": "k", "settled": True, "called": {"why": "typed"}})
        _, calls, _, _ = count([LINE, verdict, decision(BACK, key="k"), decision(BACK, key="own-1"),
                             decision(DIRECT, key="missing"), decision(DIRECT, also=["k"]),
                             decision(DIRECT, key="typed-22"), decision(BACK, key="typed-3", withheld="private")])
        self.assertEqual(calls, {("typed", "look back"): 1, ("typed", "direct"): 1,
                                 ("own callback", "look back"): 1, ("unmatched", "direct"): 2,
                                 ("unmatched", "look back"): 1})

    def test_conflict_or_bad_flag(self):
        for other in (BACK, dict(DIRECT, looked_back=0), dict(DIRECT, looked_back=None)):
            _, calls, _, _ = count([LINE, decision(DIRECT), decision(other)])
            self.assertEqual(calls, {("untyped", "unknown"): 1})

    def test_incomplete(self):
        for rows in ([LINE], [decision(DIRECT)]):
            with self.assertRaises(ValueError):
                count(rows)

    def test_file_formats_and_time_bounds(self):
        timers = [{"kind": "timer", "id": n, "set_unix_ms": t}
                  for n, t in enumerate([START - 1, START, END - 1, END])]
        timers[1]["yours"] = True
        timers.append(dict(timers[1], id=5, first_set_unix_ms=START - 5))
        events = [(START - 1, decision(BACK, key="own-before")), (START, LINE),
                  (START, decision(DIRECT)), (START, ("schedule/next", {"items": timers})),
                  (END - 1, ("schedule/next", {"items": timers})), (END - 1, decision(BACK, key="own-in")),
                  (END, decision(BACK, key="own-after"))]
        for fmt in ("plain", "string", "record"):
            with tempfile.TemporaryDirectory() as work:
                path = Path(work) / ("bus.jsonl" if fmt != "record" else "rec.jsonl.gz")
                with (gzip.open if fmt == "record" else open)(path, "wt") as out:
                    for at, (topic, body) in events:
                        if fmt == "record":
                            row = dict(header=dict(topic=topic, at_unix_ms=at),
                                       payload_b64=base64.b64encode(json.dumps(body).encode()).decode())
                        else:
                            row = dict(t=topic, at=at, b=body if fmt == "plain" else json.dumps(body))
                        print(json.dumps(row), file=out)
                text = subprocess.check_output([sys.executable, "-IB", str(Path(__file__).with_name(
                    "board23_timers.py")), work], text=True)
                self.assertIn("untyped | 1 | 1 | 0 | 0 | 1", text)
                self.assertIn("own callback | 1 | 0 | 1 | 0 | 1", text)
                self.assertIn("All requests 2 · distinct new timers seen on schedule/next 2 · yours 1", text)
                self.assertNotIn("secret", text)


if __name__ == "__main__":
    unittest.main()
