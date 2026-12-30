"""Offline tests for again.py. Only invented records and replies."""
import contextlib
import gzip
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import again
import with_me


def recording(folder, count):
    """Exercise the real reader with packed messages as sent by Conversation::ask."""
    was = with_me.texts(with_me.HERE / "was")
    opening = "\n\n".join(was.values())
    rows = [{"what": "part", "is": "opening", "text": opening}]
    empty = {"people_in_view": 0, "here": {"someone": False}}
    scenes = [
        ({}, ""), ({"people_in_view": 0}, ""), (dict(empty, people_in_view=1), ""),
        (dict(empty, here={"someone": True}), ""), (dict(empty, conversation_open=True), ""),
        (dict(empty, facing_lamp=1), ""), (empty, "Your voice is answering them: waiting.\n"),
    ] + [(empty, "")] * count
    for i, (world, extra) in enumerate(scenes):
        messages = [
            {"role": "system", "content": {"part": "opening"}},
            {"role": "user", "content": "Your time so far, oldest first:\n  - my notes: leave alone"},
            {"role": "user", "content": f'At {i}: nothing new.\nYour notes from your last step: "old"'},
            {"role": "user", "content": f"A new moment (clock).\nThe picture: {json.dumps(world)}\n{extra}"},
        ]
        info = dict(by="stream", id=i, at_ms=1000 * i)
        rows.append(dict(info, what="facts", words={"world": world}))
        rows.append(dict(info, what="asked", facts={"round": 1, "cause": "clock"}, words={"messages": messages}))
        rows.append(dict(info, what="answered", facts={"ended": "whole"}, words={"text": "seeing: a desk\nactions: none"}))
    with gzip.open(Path(folder) / "day.1.jsonl.gz", "wt") as file:
        for row in rows:
            print(json.dumps(row), file=file)
    return again.cases(with_me.moments(folder, 0, 100_000), was, with_me.texts(with_me.LAMP / "thought"))


class Timing(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name
        self.out = io.StringIO()
        capture = contextlib.ExitStack()
        self.addCleanup(capture.close)
        capture.enter_context(contextlib.redirect_stdout(self.out))

    def test_all_thirty_distinct_only_empty_each_twice(self):
        todo = recording(self.folder, 30)
        with patch.object(with_me, "call", return_value="again in: 30\nactions: none") as ask:
            again.run(todo)
        self.assertEqual(ask.call_count, 60)
        for n in range(30):
            plan = n >= 15
            step = 7 + 2 * (n % 15) + int(plan)
            expected = again.AHEAD[n % 15][0] if plan else "old"
            for call in ask.call_args_list[2 * n:2 * n + 2]:
                messages = call.args[0]
                self.assertIn("twelve short lines", messages[0]["content"])
                self.assertEqual(messages[0]["content"].count(again.FIELD), 1)
                self.assertTrue(messages[1]["content"].endswith("my notes: leave alone"))
                self.assertEqual(messages[-2]["content"], f'At {step}: nothing new.\nYour notes from your last step: "{expected}"')
        self.assertIn("half a minute or more 30/30", self.out.getvalue())
        self.assertIn("on time 26/30, late 4", self.out.getvalue())
        self.assertNotIn("leave alone", self.out.getvalue())

    def test_busy_or_unknown_cannot_fill_the_last_slot(self):
        with patch.object(with_me, "call") as ask, self.assertRaises(SystemExit):
            recording(self.folder, 29)
        ask.assert_not_called()

    def test_missing_is_never_on_time(self):
        replies = ["again in: 30"] * 60
        replies[30:32] = [TimeoutError(), "again in: 1\nagain in: 30"]
        with patch.object(with_me, "call", side_effect=replies):
            again.run(recording(self.folder, 30))
        self.assertIn("ahead: asked 30/30, a number in 28/30, unread 2, not asked 0", self.out.getvalue())
        self.assertIn("on time 26/30, late 2", self.out.getvalue())

    def test_on_the_boundary_and_below(self):
        todo = recording(self.folder, 30)
        replies = ["again in: 30"] * 26 + ["again in: 0"] * 2 + ["unread"] * 2
        replies.extend(f"again in: {due}" for _, due in again.AHEAD for _ in range(2))
        with patch.object(with_me, "call", side_effect=replies):
            again.run(todo)
        self.assertIn("read 58/60, quiet 26/30, on time 30/30 held", self.out.getvalue())
        replies[30] = "again in: 10.1"
        with patch.object(with_me, "call", side_effect=replies):
            again.run(todo)
        self.assertIn("read 58/60, quiet 26/30, on time 29/30 missed", self.out.getvalue())

    def test_interrupted(self):
        with patch.object(with_me, "call", side_effect=TimeoutError), self.assertRaises(SystemExit):
            again.run(recording(self.folder, 30))
        self.assertIn("unread 2, not asked 28", self.out.getvalue())
        self.assertIn("unread 0, not asked 30", self.out.getvalue())

    def test_one_complete_delay(self):
        for value in ["1 min 30 s", "10 or later", "-10 s", "1e309 s", "9" * 400, "10\nagain in: later"]:
            self.assertIsNone(again.seconds("again in: " + value))
        self.assertEqual(again.seconds("again in: 1.5 seconds"), 1.5)
        self.assertEqual(again.seconds("again in: 0"), 0)
