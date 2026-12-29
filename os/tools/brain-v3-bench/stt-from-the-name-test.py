#!/usr/bin/env python3
"""stt_from_the_name.py on a stand-in service: one request answered after 0.5 s, and a live stream that is behind the speaker by what came in one go."""
import json
import queue
import sys
import tempfile
import threading
import time
import unittest
import wave
from contextlib import redirect_stderr, redirect_stdout
from http.server import BaseHTTPRequestHandler, HTTPServer
from io import StringIO
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stt_from_the_name as w  # noqa: E402

SAID = "Hey Lamp, what time is it?"


class Live:
    """It connects in 0.1 s. The first `Finalize` is answered short, the second whole."""

    def __init__(self, url, headers):
        time.sleep(0.1)
        assert headers == {"Authorization": "Token made-up"} and "keyterm=Hey+Lamp" in url
        self.out, self.heard, self.asked, self.pieces = queue.Queue(), 0.0, 0, []
        Live.last = self

    def send(self, payload, opcode):
        if opcode == 0x2:
            self.heard += len(payload) / 2 / w.RATE
            self.pieces.append(time.monotonic())
            return
        self.asked += 1
        words, to = ("Hey Lamp, what", self.heard - 0.5) if self.asked == 1 else ("time is it?", self.heard)
        reply = {"type": "Results", "is_final": True, "from_finalize": True, "start": 0.0, "duration": to, "channel": {"alternatives": [{"transcript": words}]}}
        threading.Timer(0.05, self.out.put, [json.dumps(reply)]).start()

    def receive(self):
        return self.out.get()

    def close(self):
        self.out.put(None)


class Whole(BaseHTTPRequestHandler):
    def do_POST(self):
        body = self.rfile.read(int(self.headers["Content-Length"]))
        assert body[:4] == b"RIFF" and self.headers["Authorization"] == "Token made-up" and "encoding" not in self.path and "model=" in self.path
        time.sleep(0.5)
        answer = json.dumps({"results": {"channels": [{"alternatives": [{"transcript": SAID}]}]}}).encode()
        self.send_response(200 if Whole.up else 503)
        self.send_header("Content-Length", str(len(answer)))
        self.end_headers()
        self.wfile.write(answer)

    def log_message(self, *_):
        pass


class Tests(unittest.TestCase):
    def setUp(self):
        self.real, w.arm.Socket, Whole.up = w.arm.Socket, Live, True
        self.server = HTTPServer(("127.0.0.1", 0), Whole)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.url = f"ws://127.0.0.1:{self.server.server_port}/listen"

    def tearDown(self):
        w.arm.Socket = self.real
        self.server.shutdown()
        self.server.server_close()

    def played(self, clips=2):
        with tempfile.TemporaryDirectory() as d:
            d = Path(d)
            rows = ["file\tvoice\tkind\ttext\tspeech_end_s\tname_sure_s"]
            for at in range(clips):
                with wave.open(str(d / f"{at}.wav"), "wb") as out:
                    out.setnchannels(1), out.setsampwidth(2), out.setframerate(w.RATE)
                    out.writeframes(b"\1\0" * int(1.0 * w.RATE))
                rows.append(f"{at}.wav\tv\they\t{SAID}\t0.8\t0.4")
            (d / "manifest.tsv").write_text("\n".join(rows) + "\n")
            (d / "key").write_text("made-up\n")
            told, wrong = StringIO(), StringIO()
            with redirect_stdout(told), redirect_stderr(wrong):
                w.main([str(d), "--url", self.url, "--key-file", str(d / "key")])
        return told.getvalue(), wrong.getvalue()

    def test_both_ways_are_timed_from_the_last_word(self):
        told, _ = self.played()
        rows = {line.split(" | ")[0].strip("| "): line.strip("| ").split(" | ") for line in told.splitlines() if line.startswith("| ")}
        self.assertEqual((rows["whole"][1:3], rows["live"][1:3]), (["2", "2"], ["2", "2"]))
        self.assertTrue(0.68 <= float(rows["whole"][3]) < 0.95, told)
        self.assertTrue(0.28 <= float(rows["live"][3]) < 0.55, told)
        self.assertEqual(Live.last.asked, 2, "asked once more where it stopped short")
        self.assertLess(Live.last.pieces[19] - Live.last.pieces[0], 0.1, "what came before the connection goes in one go")
        self.assertIn("too few calls for a verdict, 2 of 38", told)
        self.assertNotIn("time is it", told)

    def test_a_service_in_trouble_gets_no_more_calls(self):
        Whole.up = False
        told, wrong = self.played()
        self.assertIn("no call was played", told)
        self.assertEqual(wrong, "stopped at call 1: ConnectionError\n")

    def test_the_bars(self):
        clips = lambda live, right=40, late=0: [{"whole": (True, 1.5), "live": (at < right, 2.0 if at < late else live)} for at in range(40)]
        self.assertEqual([w.verdict(some)[-1] for some in (clips(1.1), clips(1.2), clips(1.1, right=38), clips(1.1, right=37), clips(1.1, late=5), clips(1.1)[:20])],
                         ["HELD", "MISSED, and closed", "HELD", "MISSED, and closed", "MISSED, and closed", "too few calls for a verdict, 20 of 38"])
        never = [{"whole": (True, 1.5), "live": (True, None if at < 5 else 1.0)} for at in range(40)]
        self.assertEqual(w.verdict(never)[-1], "MISSED, and closed")


if __name__ == "__main__":
    unittest.main()
