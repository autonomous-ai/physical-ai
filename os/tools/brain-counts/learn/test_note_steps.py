"""Invented inputs only. Run python3 -B -m unittest test_note_steps from this folder."""
import datetime as dt
import gzip
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import note_steps
import page_fact


class Notes(unittest.TestCase):
    def test_ids_snapshots_and_quiet_intervals(self):
        start = dt.datetime(2026, 12, 28, 1, 52)
        note = "The cup fell."
        line = "- 01:52 " + note + "\n"

        def row(second, topic, **body):
            return json.dumps(dict(t=topic, at=int(start.timestamp() * 1000) + 1000 * second, b=body)) + "\n"

        def step(second, name, count, **fields):
            return row(second, "thought/step", id=name, answers={"notes": note, "thought": note},
                       actions=[dict(kind="note", what=note)] * count, **fields)

        first = step(1, "a", 1, cause="change", cause_id="x", seen_at_us=10)
        data = (first + first + row(1, "world/events", kind="touch", at_us=10)
                + step(2, "b", 2, cause="clock", seen_at_us=11)
                + step(3, "c", 1, cause="clock", withheld="care")
                + row(4, "memory/today", day="2026-12-27", text=line * 9)
                + row(5, "memory/today", day="2026-12-28", text=line * 2)
                + row(140, "memory/today", day="2026-12-28", text=line * 3 + "- 01:53 Unseen.\n"))
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)
            with gzip.open(path / "bus.jsonl.gz", "wt") as out:
                out.write(data + "{")
            report = dict(note_steps.rows([path], start, 2))
        self.assertNotIn(note, str(report))
        self.assertEqual(report["input"], {"malformed": 1})
        counts = report["01:52"]
        for key, value in dict(steps=3, touch=1, change=1, clock=2, same_thought=1, same_notes=1,
                               new_frame=1, notes=3, steps_with_note=2, withheld=1, page_lines_seen=3,
                               largest_page_repeat=3, steps_for_it=2, same_minute_matches=3).items():
            self.assertEqual(counts[key], value, key)
        self.assertEqual(report["01:53"]["page_lines_seen"], 1)
        self.assertNotIn("bus", report["01:53"])

    def test_only_the_fact_changes(self):
        pairs = list(page_fact.questions())
        self.assertEqual(len(pairs), 24)
        for a, b in zip(pairs[::2], pairs[1::2]):
            self.assertEqual(a[:2], b[:2])
            self.assertEqual(str(a[3]).replace("Notes you asked to be kept in the last 10 minutes",
                                               "Already on your page for today"), str(b[3]))

    def test_event_changes_only_the_action_description(self):
        confirmed = list(page_fact.questions())[1::2]
        new = list(page_fact.questions(event=True))
        self.assertEqual(len(new), 12)
        for a, b in zip(confirmed, new, strict=True):
            self.assertEqual(a[:2], b[:2])
            self.assertEqual(a[3][1:], b[3][1:])
            self.assertIn("new event", b[3][0]["content"])

    @patch.dict("os.environ", {"KEY": "made-up", "URL": "https://example.invalid"})
    @patch("urllib.request.urlopen")
    def test_private_scratch_is_not_a_day_note(self, call):
        reply = {"choices": [{"message": {"content": "my notes: I wonder.\nactions: none"}}]}
        call.return_value.__enter__.return_value.read.return_value = json.dumps(reply)
        self.assertEqual(page_fact.ask(next(page_fact.questions())[3]), "none")
