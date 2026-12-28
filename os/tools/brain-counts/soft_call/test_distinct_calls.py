"""Two plays share the first play's six-second observation tail."""
import gzip
import io
import json
import tempfile
import unittest
from collections import Counter
from contextlib import redirect_stdout
from pathlib import Path

from check_calls import case_plays
from distinct_calls import audit, examine
from test_check_calls import event, sentence


def turn(line, at):
    return [event("hearing/turn", at, line=line, state="speaking"),
            event("hearing/line", at+350, line=line, words="private"),
            event("mind/decision", at+1100, cause_id=line, said=True)]


def pair(events, other="Hey Lamp"):
    return {"said": [sentence(1000), sentence(4000, other)], "events": events}


def statuses(c, bus=None):
    owners = Counter(k for _, _, ids, *_ in case_plays(c, 1) for k in ids)
    return [(kind, result) for kind, result, *_ in examine(c, 1, owners, bus or {}, set())]


class TestDistinct(unittest.TestCase):
    def test_two_credits_one_reply(self):
        self.assertEqual(statuses(pair(turn("second", 4150))),
                         [("overlap", "no-separate-answer"), ("overlap", "turn")])

    def test_two_distinct_replies(self):
        self.assertEqual(statuses(pair(turn("one", 1400) + turn("two", 4300))),
                         [("mixed", "turn"), ("overlap", "turn")])

    def test_unaddressed_followup_keeps_its_reply(self):
        self.assertEqual(statuses(pair(turn("two", 4200), "follow up")),
                         [("overlap", "no-separate-answer")])

    def test_late_first_report_cannot_move_a_turn(self):
        self.assertEqual(statuses(pair(turn("one", 3900))),
                         [("overlap", "turn"), ("overlap", "no-separate-answer")])

    def test_bus_only_and_ambiguous(self):
        c = pair(turn("one", 1100)[:2] + turn("two", 4100)[1:])
        self.assertEqual(statuses(c, {"one": [(9000, "played")]}),
                         [("overlap", "turn"), ("overlap", "reading")])
        c["events"].extend(turn("three", 4450))
        self.assertEqual(statuses(c)[1][1], "multiple-text")

    def test_anonymous_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            c = pair(turn("private-a", 1400) + turn("private-b", 4300))
            with gzip.open(folder/"cases.jsonl.gz", "wt") as f:
                print(json.dumps(c), file=f)
            with gzip.open(folder/"bus.jsonl.gz", "wt") as f:
                for row in c["events"]:
                    print(json.dumps(row), file=f)
            out = io.StringIO()
            with redirect_stdout(out):
                self.assertEqual(audit(folder, 1), {"mixed": 1, "overlap": 1, "turn": 2})
            self.assertNotIn("private", out.getvalue())
