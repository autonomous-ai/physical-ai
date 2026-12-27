import base64
import json
import tempfile
import unittest
from pathlib import Path

from windows import count


def score(start, own="unknown"):
    return ("ears/classes", start + 1_200_000, dict(
        status="scored", own_voice=own, scores=dict(laughter=.1, music=.6),
        window=dict(start_us=start, end_us=start + 1_000_000, completed_us=start + 1_100_000)))


def played(at):
    return ("speaker/played", at + 20_000, {
        "from": 0, "to": 960, "of": "ask", "start_us": at, "end_us": at + 20_000})


class Windows(unittest.TestCase):
    def read(self, *events, mac=False):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "bus.jsonl"
            with path.open("w") as f:
                for topic, at, body in events:
                    if mac:
                        row = dict(t=topic, at=100000 + at // 1000, b=body)
                    else:
                        row = dict(header=dict(topic=topic, at_us=at),
                                   payload_b64=base64.b64encode(json.dumps(body).encode()).decode())
                    print(json.dumps(row), file=f)
            return count(path)

    def test_laugh_precedes_reply_even_with_a_late_speaker_report(self):
        c = self.read(("voice/state", 2_000_000, {"state": "speaking"}),
                      score(1_000_000), played(2_000_000), score(1_000_000, "present"))
        self.assertEqual(c["laugh.only_at_completion.speaking"], 1)
        self.assertEqual(c["laugh.speaking.clear"], 1)
        self.assertEqual(c["music.windows"], 0)
        self.assertEqual(c["all.windows"], 1)

    def test_reply_starts_between_classification_and_publication(self):
        c = self.read(("voice/state", 2_150_000, {"state": "speaking"}),
                      played(2_150_000), score(1_000_000))
        self.assertEqual(c["laugh.only_at_completion.speaking"], 0)
        self.assertEqual(c["laugh.only_at_publication.speaking"], 1)

    def test_tail_equal_to_start_and_a_missing_clock(self):
        events = [played(480_000), ("voice/state", 800_000, {"state": "resting"}),
                  score(1_000_000)]
        c = self.read(*events, mac=True)
        self.assertEqual(c["laugh.only_at_capture.unmeasured"], 1)
        c = self.read(("call/verdict", 100_000, {"at_us": 100_000}), *events, mac=True)
        self.assertEqual(c["laugh.only_at_capture.quiet"], 1)
        self.assertEqual(c["aligned_rows"], 3)

    def test_missing_speaker_is_not_silence(self):
        c = self.read(score(1_000_000))
        self.assertEqual(c["laugh.no_playback_data"], 1)
        self.assertEqual(c["laugh.unmeasured.clear"], 0)
