"""Offline only, including the streaming response parser."""
import contextlib
import io
import json
import random
import unittest
from unittest.mock import patch

import first_repeat as probe


class FirstRepeat(unittest.TestCase):
    def test_timing_and_controls(self):
        clock, sent, gaps = 0, [], []

        def sleep(seconds):
            nonlocal clock
            gaps.append(seconds)
            clock += seconds

        def ask(system, words):
            nonlocal clock
            sent.append((system, words))
            clock += 2
            if len(sent) % 2 == 0 or len(sent) == 1:
                return 700, 11000, 0
            return {
                10: (699, 11000, 5500),
                15: (700, 11000, None),
                20: (701, None, None),
            }[gaps[-1]]

        pairs = probe.run(ask, sleep, lambda: clock, random.Random(3))
        self.assertEqual((len(sent), clock), (37, 270 + 37 * 2))
        self.assertEqual(len(set(s for s, _ in sent[1:])), 18)
        self.assertEqual(len({tuple(gaps[n:n+3]) for n in range(0, 18, 3)}), 6)
        for (a, x), (b, y) in zip(sent[1::2], sent[2::2]):
            self.assertEqual(a, b)
            self.assertNotEqual(x, y)
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            probe.tell(pairs)
        report = out.getvalue()
        self.assertIn("0/6 | 6/6 | 6/6 | 700 / 699 | 11000 (6/6) | 6/6", report)
        self.assertIn("0/6 | 0/6 | 0/6 | 700 / 700 | 11000 (6/6) | unknown", report)
        self.assertIn("700 / 701 | unknown | unknown", report)
        self.assertNotIn(probe.QUESTION, report)

    def test_paused_machine_stops_before_repeat(self):
        with self.assertRaises(ValueError):
            probe.run(lambda *_: None, lambda _: None, iter([0, 11]).__next__)

    @patch.dict("os.environ", KEY="fixture", URL="https://example.invalid")
    @patch("urllib.request.urlopen")
    def test_stream_and_refusal(self, opened):
        def stream(*chunks):
            return io.BytesIO(b"".join(b"data: " + json.dumps(c).encode() + b"\n" for c in chunks))

        def piece(content):
            return {"choices": [{"delta": {"content": content}}]}

        usage = {"prompt_tokens": 11000, "prompt_tokens_details": {"cached_tokens": 10000}}
        opened.return_value = stream(piece("Y"), piece("es."), {"choices": [], "usage": usage})
        self.assertEqual(probe.call("test", "test", yes_or_no=True)[1:], (11000, 10000))
        self.assertEqual(json.loads(opened.call_args.args[0].data)["max_tokens"], 5)
        for chunks in (("Y", "es, there is."), (" **NO**", " — none."), ("  ", "Yes!")):
            opened.return_value = stream(*map(piece, chunks), {"choices": [], "usage": usage})
            self.assertEqual(probe.call("test", "test", yes_or_no=True)[1:], (11000, 10000))
        # Even a refusal after the first word must end the run.
        opened.return_value = stream(piece("Yes"), {"choices": [{"delta": {"refusal": "stop"}}]})
        with self.assertRaises(ValueError):
            probe.call("test", "test", yes_or_no=True)
        for chunk in (piece("I cannot"), piece("Yesterday"), piece("Nobody"), piece("..."), {"choices": [{"delta": {"refusal": "no"}}]},
                      {"choices": [{"finish_reason": "content_filter"}]}):
            opened.reset_mock()
            opened.return_value = stream(chunk)
            with self.assertRaises(ValueError):
                probe.run(lambda *args: probe.call(*args, yes_or_no=True))
            self.assertEqual(opened.call_count, 1)

    @patch.dict("os.environ", KEY="fixture", URL="https://example.invalid")
    @patch("urllib.request.urlopen")
    def test_full_streamed_run_with_longer_repeats(self, opened):
        def service(request, timeout):
            words = json.loads(request.data)["messages"][-1]["content"]
            parts = ["Y", "es", ", there", " is."] if words.startswith("Once more") else ["Yes."]
            chunks = [{"choices": [{"delta": {"content": part}}]} for part in parts]
            return io.BytesIO(b"".join(b"data: " + json.dumps(c).encode() + b"\n" for c in chunks))

        opened.side_effect = service
        clock = 0

        def wait(seconds):
            nonlocal clock
            clock += seconds

        pairs = probe.run(lambda *args: probe.call(*args, yes_or_no=True), wait, lambda: clock)
        self.assertEqual(opened.call_count, 37)
        self.assertEqual([len(pairs[g]) for g in probe.GAPS], [6, 6, 6])
