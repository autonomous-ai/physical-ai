#!/usr/bin/env python3
"""stt_end.py on a stand-in service that is behind the speaker, as Deepgram was on 1 line in 5: the first
`Finalize` after 0.4 s of silence is answered short, a later one or `CloseStream` in full."""
import json
import queue
import sys
import tempfile
import threading
import time
import unittest
import wave
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stt_arm_deepgram  # noqa: E402
import stt_end  # noqa: E402

SPEECH_S, GAP_S, BEHIND_S = 0.6, 0.4, 0.8


class Behind:
    """Each `Finalize` is answered at once; the first short, unless the service had the pause to catch up."""

    open = 0

    def __init__(self, url, headers):
        self.at = []
        Behind.open += 1
        Tests.most = max(Tests.most, Behind.open)
        Behind.last = self
        self.out, self.audio, self.asked, self.told = queue.Queue(), 0, 0, 0.0
        assert headers == {"Authorization": "Token made-up"}

    def answer(self, to, words, after=0.0):
        reply = {"type": "Results", "is_final": True, "from_finalize": True, "start": self.told,
                 "duration": to - self.told, "channel": {"alternatives": [{"transcript": words}]}}
        self.told = to
        threading.Timer(after, self.out.put, [json.dumps(reply)]).start()

    def send(self, payload, opcode):
        if opcode == 0x2:
            self.audio += len(payload) / 2 / stt_end.RATE
            self.at.append(time.monotonic())
            return
        kind = json.loads(payload)["type"]
        if kind == "CloseStream":
            if self.told < self.audio:
                self.answer(self.audio, "time is it", 0.2)
            threading.Timer(0.3, self.out.put, [None]).start()
        else:
            self.asked += 1
            if self.asked == 1:
                self.answer(self.audio - BEHIND_S, "What")
            else:
                self.answer(self.audio, "time is it")

    def receive(self):
        return self.out.get()

    def close(self):
        Behind.open -= 1
        self.out.put(None)


class Tests(unittest.TestCase):
    most = 0

    def setUp(self):
        self.real, stt_arm_deepgram.Socket = stt_arm_deepgram.Socket, Behind
        self.listen, stt_end.LISTEN_S = stt_end.LISTEN_S, 0.6

    def tearDown(self):
        stt_arm_deepgram.Socket, stt_end.LISTEN_S = self.real, self.listen

    def test_each_way_of_ending_a_line_behind_the_speaker(self):
        pcm = b"\1\0" * int(SPEECH_S * stt_end.RATE)
        ran = {way: stt_end.run("ws://x", {"Authorization": "Token made-up"}, pcm, SPEECH_S, GAP_S, way)
               for way in stt_end.WAYS}
        self.assertEqual([way for way in stt_end.WAYS if ran[way]["short"]], ["now", "close", "again", "only"])
        self.assertIsNone(ran["only"]["whole_s"], "nothing more comes by itself")
        self.assertEqual(ran["only"]["words"], "What")
        for way in ("now", "close", "again", "early"):
            self.assertEqual(ran[way]["words"], "What time is it", way)
        self.assertLess(ran["again"]["whole_s"], 0.15)
        self.assertLess(ran["early"]["whole_s"], 0.15)
        self.assertGreater(ran["now"]["whole_s"], 0.19)

    def test_a_burst_goes_at_once_when_it_is_over(self):
        pcm = b"\1\0" * int(SPEECH_S * stt_end.RATE)
        started = time.monotonic()
        stt_end.run("ws://x", {"Authorization": "Token made-up"}, pcm, SPEECH_S, GAP_S, "now", 0.5)
        at = [t - started for t in Behind.last.at]
        self.assertGreaterEqual(at[0], 0.5)
        self.assertLess(at[24] - at[0], 0.1, "the first 0.5 s together")
        self.assertGreaterEqual(at[-1], SPEECH_S + GAP_S - 0.01, "the rest as it is heard")

    def test_the_table_has_counts_and_no_words(self):
        with tempfile.TemporaryDirectory() as d:
            d = Path(d)
            with wave.open(str(d / "a.wav"), "wb") as w:
                w.setnchannels(1), w.setsampwidth(2), w.setframerate(stt_end.RATE)
                w.writeframes(b"\1\0" * int(SPEECH_S * stt_end.RATE))
            (d / "manifest.tsv").write_text("file\tvoice\tkind\ttext\tspeech_end_s\n"
                                            f"a.wav\tv\tq\tWhat time is it\t{SPEECH_S}\n")
            (d / "key").write_text("made-up\n")
            out = StringIO()
            with redirect_stdout(out):
                stt_end.main([str(d), "--url", "ws://x", "--key-file", str(d / "key")])
        rows = {line.split("\t")[0]: line.split("\t")[1:] for line in out.getvalue().splitlines()}
        self.assertEqual(rows["only"][:4], ["1", "1", "1", "1"], "short, never whole, other words")
        self.assertEqual(rows["now"][:4], ["1", "1", "0", "0"])
        self.assertEqual(rows["early"][:4], ["1", "0", "0", "0"])
        self.assertNotIn("What", out.getvalue())
        self.assertEqual(self.most, 1, "one stream at a time")
        self.assertNotIn("made-up", out.getvalue())

    def test_a_service_that_gives_no_words_gets_no_more_streams(self):
        class Down(Behind):
            opened = 0

            def __init__(self, url, headers):
                super().__init__(url, headers)
                Down.opened += 1
                self.out.put(None)

            def send(self, payload, opcode):
                pass

        stt_arm_deepgram.Socket = Down
        with tempfile.TemporaryDirectory() as d:
            d = Path(d)
            for name in ("a.wav", "b.wav"):
                with wave.open(str(d / name), "wb") as w:
                    w.setnchannels(1), w.setsampwidth(2), w.setframerate(stt_end.RATE)
                    w.writeframes(bytes(3200))
            (d / "manifest.tsv").write_text("file\tvoice\tkind\ttext\tspeech_end_s\n"
                                            "a.wav\tv\tq\tx\t0.1\nb.wav\tv\tq\tx\t0.1\n")
            (d / "key").write_text("made-up\n")
            with redirect_stdout(StringIO()), redirect_stderr(StringIO()) as told:
                stt_end.main([str(d), "--url", "ws://x", "--key-file", str(d / "key")])
        self.assertEqual(Down.opened, 1)
        self.assertIn("stopped at a.wav", told.getvalue())


if __name__ == "__main__":
    unittest.main()
