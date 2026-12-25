#!/usr/bin/env python3
"""Tests for desk trial 6's tools that need Python's own library only: the scoring, the real-time clock, and
the Deepgram arm against a stand-in websocket server on loopback. No model, no recording, no key.

    python3 -B -I os/tools/brain-v3-bench/stt-test.py
"""
import base64
import csv
import hashlib
import json
import socket
import struct
import sys
import tempfile
import threading
import unittest
import wave
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stt_acts  # noqa: E402
import stt_arm_deepgram  # noqa: E402
import stt_common  # noqa: E402
import stt_score  # noqa: E402

GUID = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"


class Fake:
    """One Deepgram stand-in connection: checks the handshake and the key's header, answers the first audio
    frame with an interim reply, and `Finalize` with the final words."""

    def __init__(self, key):
        self.server = socket.socket()
        self.server.bind(("127.0.0.1", 0))
        self.server.listen(1)
        self.port = self.server.getsockname()[1]
        self.key, self.seen = key, {"audio": 0, "texts": [], "auth": None, "path": None}
        threading.Thread(target=self.run, daemon=True).start()

    def frame(self, conn, data, opcode=0x1):
        n = len(data)
        head = bytes([0x80 | opcode]) + (bytes([n]) if n < 126 else bytes([126]) + struct.pack("!H", n))
        conn.sendall(head + data)

    def read(self, conn, buf, n):
        while len(buf[0]) < n:
            buf[0] += conn.recv(65536)
        out, buf[0] = buf[0][:n], buf[0][n:]
        return out

    def run(self):
        conn, _ = self.server.accept()
        head = b""
        while b"\r\n\r\n" not in head:
            head += conn.recv(4096)
        head, rest = head.split(b"\r\n\r\n", 1)
        lines = head.decode().split("\r\n")
        self.seen["path"] = lines[0].split(" ")[1]
        fields = dict(l.split(": ", 1) for l in lines[1:])
        self.seen["auth"] = fields.get("Authorization")
        accept = base64.b64encode(hashlib.sha1((fields["Sec-WebSocket-Key"] + GUID).encode()).digest()).decode()
        conn.sendall(("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
                      f"Sec-WebSocket-Accept: {accept}\r\n\r\n").encode())
        buf = [rest]
        while True:
            b0, b1 = self.read(conn, buf, 2)
            n = b1 & 0x7F
            if n == 126:
                n = struct.unpack("!H", self.read(conn, buf, 2))[0]
            mask = self.read(conn, buf, 4)
            data = bytes(b ^ mask[i % 4] for i, b in enumerate(self.read(conn, buf, n)))
            op = b0 & 0x0F
            if op == 0x2:
                self.seen["audio"] += 1
                if self.seen["audio"] == 1:
                    self.reply(conn, "hey", False, False)
            elif op == 0x1:
                kind = json.loads(data)["type"]
                self.seen["texts"].append(kind)
                if kind == "Finalize":
                    self.reply(conn, "Hey Lamp, what time is it?", True, True)
                elif kind == "CloseStream":
                    self.frame(conn, struct.pack("!H", 1000), 0x8)
                    conn.close()
                    return
            elif op == 0x8:
                conn.close()
                return

    def reply(self, conn, words, final, from_finalize):
        self.frame(conn, json.dumps({"type": "Results", "is_final": final, "from_finalize": from_finalize,
                                     "channel": {"alternatives": [{"transcript": words}]}}).encode())


class Tests(unittest.TestCase):
    def test_normalize_counts_a_digit_and_its_word_alike(self):
        n = stt_score.normalize
        self.assertEqual(n("Hey Lamp, set a timer for five minutes."), "hey lamp set a timer for 5 minutes")
        self.assertEqual(n("set a timer for 5 minutes"), n("Set a timer for five minutes!"))
        self.assertEqual(n("It's 5:30, um, twenty five past [laughs]"), "its 5 30 25 past")
        self.assertEqual(n(""), "")

    def test_wer_is_the_corpus_edits_over_reference_words(self):
        pairs = [("hey lamp what time is it", "hey lamb what time is it"), ("good morning", "")]
        self.assertAlmostEqual(stt_score.wer(pairs), 3 / 8)
        self.assertEqual(stt_score.edits("a b c".split(), "a x c d".split()), 2)

    def test_percentile_and_score(self):
        self.assertEqual(stt_score.percentile([1, 2, 3, 4, 5], 50), 3)
        self.assertAlmostEqual(stt_score.percentile([0, 10], 90), 9)
        man = {"a": {"text": "Hey Lamp, good morning.", "kind": "hey", "speech_end_s": "1.0"},
               "b": {"text": "Lamp, what time is it?", "kind": "bare", "speech_end_s": "2.0"}}
        rows = [{"file": "a", "hyp": "hey lamp good morning", "first_s": "0.8", "final_s": "1.3"},
                {"file": "b", "hyp": "", "first_s": "", "final_s": ""}]
        s = stt_score.score(man, rows, 0.3)
        self.assertEqual((s["lamp"], s["hey"], s["empty"], s["times_lines"]), ([1, 2], [1, 1], 1, 2))  # "morning" and "time" are time words
        self.assertAlmostEqual(s["final"][0], 300)
        self.assertAlmostEqual(s["first"][0], 500)

    def test_the_clock_waits_for_the_audio_and_for_the_work_before(self):
        c = stt_common.Clock()
        self.assertAlmostEqual(c.step(0.16, 0.05), 0.21)
        self.assertAlmostEqual(c.step(0.32, 0.30), 0.62)
        self.assertAlmostEqual(c.step(0.48, 0.05), 0.67)

    def test_deepgram_streams_finalizes_and_closes_with_the_key_as_a_header(self):
        fake = Fake("k")
        pcm = b"\x00\x00" * (16000 // 2)
        text, first, final = stt_arm_deepgram.stream(
            f"ws://127.0.0.1:{fake.port}/v1/listen?model=nova-3-general", {"Authorization": "Token k"}, pcm,
            sleep=lambda s: None)
        self.assertEqual(text, "Hey Lamp, what time is it?")
        self.assertIsNotNone(first)
        self.assertGreaterEqual(final, first)
        self.assertEqual(fake.seen["auth"], "Token k")
        self.assertEqual(fake.seen["path"], "/v1/listen?model=nova-3-general")
        self.assertEqual(fake.seen["audio"], 25)  # 0.5 s in 20 ms frames
        self.assertEqual(fake.seen["texts"], ["Finalize", "CloseStream"])

    def test_deepgram_main_writes_the_arms_tsv_and_never_the_key(self):
        with tempfile.TemporaryDirectory() as d:
            d = Path(d)
            with wave.open(str(d / "l000.wav"), "wb") as w:
                w.setnchannels(1)
                w.setsampwidth(2)
                w.setframerate(16000)
                w.writeframes(b"\x00\x00" * 3200)
            (d / "manifest.tsv").write_text("file\tvoice\tkind\ttext\tspeech_end_s\n"
                                            "l000.wav\tv\they\tHey Lamp, what time is it?\t0.2\n")
            (d / "key").write_text("secret-key\n")
            fake = Fake("secret-key")
            out = d / "out.tsv"
            stt_arm_deepgram.main([str(d), str(out), "--url", f"ws://127.0.0.1:{fake.port}/v1/listen",
                                   "--key-file", str(d / "key")])
            rows = list(csv.DictReader(open(out, encoding="utf-8"), delimiter="\t"))
            self.assertEqual(rows[0]["hyp"], "Hey Lamp, what time is it?")
            self.assertEqual(fake.seen["auth"], "Token secret-key")
            self.assertIn("keyterm=Lamp", fake.seen["path"])
            self.assertNotIn("secret-key", out.read_text())

    def test_deepgram_reads_the_key_from_an_env_file_by_its_name(self):
        with tempfile.TemporaryDirectory() as d:
            env = Path(d) / "relay.env"
            env.write_text("BASE=https://relay.invalid\nexport THE_KEY='made-up'\n")
            self.assertEqual(stt_arm_deepgram.read_key(env, "THE_KEY"), "made-up")
            # Without the name, a file of lines is refused, and the refusal never shows the file.
            with self.assertRaises(SystemExit) as no_name:
                stt_arm_deepgram.read_key(env)
            self.assertNotIn("made-up", str(no_name.exception))
            self.assertNotIn("relay.invalid", str(no_name.exception))
            with self.assertRaises(SystemExit):
                stt_arm_deepgram.read_key(env, "MISSING")
            spaced = Path(d) / "spaced"
            spaced.write_text("made up\n")
            with self.assertRaises(SystemExit):
                stt_arm_deepgram.read_key(spaced)

    def test_deepgram_keeps_the_rows_done_before_a_clip_fails(self):
        with tempfile.TemporaryDirectory() as d:
            d = Path(d)
            for name in ("l000.wav", "l001.wav"):
                with wave.open(str(d / name), "wb") as w:
                    w.setnchannels(1)
                    w.setsampwidth(2)
                    w.setframerate(16000)
                    w.writeframes(b"\x00\x00" * 3200)
            (d / "manifest.tsv").write_text("file\tvoice\tkind\ttext\tspeech_end_s\n"
                                            "l000.wav\tv\they\tHey Lamp, what time is it?\t0.2\n"
                                            "l001.wav\tv\they\tHey Lamp, what time is it?\t0.2\n")
            (d / "key").write_text("secret-key\n")
            fake = Fake("secret-key")  # one connection: the second clip finds nobody listening
            out = d / "out.tsv"
            with self.assertRaises(SystemExit):
                stt_arm_deepgram.main([str(d), str(out), "--url", f"ws://127.0.0.1:{fake.port}/v1/listen",
                                       "--key-file", str(d / "key")])
            rows = list(csv.DictReader(open(out, encoding="utf-8"), delimiter="\t"))
            self.assertEqual([r["file"] for r in rows], ["l000.wav"])


class Acts(unittest.TestCase):
    KNOWN = ["cower", "light show", "light show calm", "music chill"]

    def test_a_name_is_the_longest_one_said_and_one_word_or_two(self):
        self.assertEqual(stt_acts.said("Light show calm, please.", self.KNOWN), {"light show calm"})
        self.assertEqual(stt_acts.said("The Lightshow!", self.KNOWN), {"light show"})

    def test_a_name_lost_and_a_name_nobody_said_are_told_apart(self):
        lines = [{"file": str(i), "text": t} for i, t in enumerate(
            ("Do your cower act.", "Do your light show calm act.", "Power down the screen."))]
        heard = {"0": "Do your power act.", "1": "Do your light show act.", "2": "Cower down the screen."}
        self.assertEqual(stt_acts.score(lines, heard, self.KNOWN),
                         (2, 0, ["cower"], ["cower", "light show calm"]))

    def test_no_line_of_the_rooms_talk_says_an_acts_name(self):
        self.assertEqual([t for t in stt_acts.ROOM if stt_acts.said(t, stt_acts.names())], [])


if __name__ == "__main__":
    unittest.main()
