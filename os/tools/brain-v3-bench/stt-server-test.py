"""Tests for stt_server.py, with a stand-in decoder and no GPU: the stream's messages as the voice reads them,
and the socket driven by stt_arm_deepgram.py's own client, so the trial's Deepgram arm and the voice can use it
unchanged. Standard library only.

    python3 -B -I os/tools/brain-v3-bench/stt-server-test.py
"""
import asyncio
import concurrent.futures
import io
import json
import multiprocessing
import random
import socket
import sys
import threading
import unittest
import urllib.request
import wave
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stt_arm_deepgram  # noqa: E402
import stt_server  # noqa: E402

RATE = stt_server.RATE


def quiet(seconds):
    return b"\x00\x00" * round(seconds * RATE)


def voice(seconds, seed=1):
    """Noise at about -20 dBFS: speech by level, as the server judges it."""
    rng = random.Random(seed)
    return b"".join(rng.randint(-5000, 5000).to_bytes(2, "little", signed=True)
                    for _ in range(round(seconds * RATE)))


class Decoder:
    """Words for audio: one word for each started half second, so a longer stretch says more."""

    def __init__(self):
        self.calls = []

    def __call__(self, samples):
        self.calls.append(len(samples) // 2)
        return " ".join(["lamp"] * (len(samples) // 2 // (RATE // 2) + 1))


class StreamTest(unittest.TestCase):
    def run_stream(self, audio, finalize=False, **options):
        said, decoder = [], Decoder()
        stream = stt_server.Stream(decoder, said.append, **options)
        stream.audio(audio)
        if finalize:
            stream.finalize()
        return said, decoder

    def test_a_stretch_has_interims_then_one_final_at_the_pause(self):
        said, _ = self.run_stream(quiet(0.5) + voice(1.5) + quiet(0.5))
        kinds = [(m["type"], m.get("is_final"), m.get("speech_final")) for m in said]
        self.assertEqual(kinds[0], ("SpeechStarted", None, None))
        self.assertAlmostEqual(said[0]["timestamp"], 0.5, places=2)
        interims = [m for m in said if m["type"] == "Results" and not m["is_final"]]
        finals = [m for m in said if m["type"] == "Results" and m["is_final"]]
        self.assertEqual(len(interims), 4)  # 0.3 s before, 1.5 s and the 0.3 s pause, every 0.48 s
        self.assertEqual(len(finals), 1)
        final = finals[0]
        self.assertTrue(final["speech_final"])
        self.assertFalse(final["from_finalize"])
        # The stretch begins 0.3 s before its first loud frame, so a soft onset is decoded with it.
        self.assertAlmostEqual(final["start"], 0.2, places=2)
        # The voice reads these fields (net/stt.rs): words, and where the result ends.
        alternative = final["channel"]["alternatives"][0]
        self.assertEqual(alternative["transcript"].split(), [w["punctuated_word"] for w in alternative["words"]])
        self.assertGreaterEqual(final["start"] + final["duration"], 2.0)

    def test_a_pause_under_the_endpoint_keeps_one_stretch(self):
        said, _ = self.run_stream(voice(1.0) + quiet(0.2) + voice(1.0, seed=2) + quiet(0.4))
        finals = [m for m in said if m["type"] == "Results" and m["is_final"]]
        self.assertEqual(len(finals), 1)
        self.assertEqual(sum(m["type"] == "SpeechStarted" for m in said), 1)

    def test_two_stretches_are_two_finals_and_two_starts(self):
        said, _ = self.run_stream(voice(0.6) + quiet(0.5) + voice(0.6, seed=3) + quiet(0.5))
        finals = [m for m in said if m["type"] == "Results" and m["is_final"]]
        self.assertEqual(len(finals), 2)
        self.assertTrue(all(m["speech_final"] for m in finals))
        self.assertEqual(sum(m["type"] == "SpeechStarted" for m in said), 2)
        self.assertLessEqual(finals[0]["start"] + finals[0]["duration"], finals[1]["start"])

    def test_finalize_says_what_is_open_at_once(self):
        said, _ = self.run_stream(voice(0.7), finalize=True)
        final = said[-1]
        self.assertTrue(final["is_final"] and final["from_finalize"])
        self.assertFalse(final["speech_final"])
        self.assertTrue(final["channel"]["alternatives"][0]["transcript"])

    def test_finalize_with_nothing_open_still_answers(self):
        said, decoder = self.run_stream(quiet(0.5), finalize=True)
        self.assertEqual(len(said), 1)
        self.assertTrue(said[0]["from_finalize"])
        self.assertEqual(said[0]["channel"]["alternatives"][0]["transcript"], "")
        self.assertEqual(decoder.calls, [])

    def test_a_stretch_never_grows_past_the_longest(self):
        said, decoder = self.run_stream(voice(2.5), longest_s=1.0, every_s=10.0)
        finals = [m for m in said if m["type"] == "Results" and m["is_final"]]
        self.assertEqual(len(finals), 2)
        self.assertFalse(any(m["speech_final"] for m in finals))
        self.assertLessEqual(max(decoder.calls), RATE)

    def test_the_floor_follows_a_noisy_room(self):
        # A steady hum well above silence is the room, not speech, once the floor has met it.
        hum = voice(3.0, seed=4)
        pauses = stt_server.Pauses()
        pauses.floor = stt_server.level_db(hum[:640])
        said, _ = self.run_stream(hum, pauses=pauses)
        self.assertFalse(any(m["type"] == "SpeechStarted" for m in said))

    def test_odd_sized_frames_are_taken_whole(self):
        audio = quiet(0.3) + voice(0.8) + quiet(0.5)
        said, decoder = [], Decoder()
        stream = stt_server.Stream(decoder, said.append)
        for i in range(0, len(audio), 333):
            stream.audio(audio[i:i + 333])
        whole, _ = self.run_stream(audio)
        self.assertEqual([m["type"] for m in said], [m["type"] for m in whole])


def wav(audio, rate=RATE):
    out = io.BytesIO()
    with wave.open(out, "wb") as f:
        f.setnchannels(1)
        f.setsampwidth(2)
        f.setframerate(rate)
        f.writeframes(audio)
    return out.getvalue()


class BatcherTest(unittest.TestCase):
    def ask(self, batcher, clips):
        with concurrent.futures.ThreadPoolExecutor(len(clips)) as pool:
            return list(pool.map(batcher, clips))

    def test_decodes_asked_together_share_a_pass_and_each_gets_its_own_answer(self):
        passes = []

        def many(clips):
            passes.append(len(clips))
            return [str(len(c)) for c in clips]

        batcher = stt_server.Batcher(many, most=4, gather_s=0.5)
        clips = [voice(0.1 * n) for n in range(1, 5)]
        self.assertEqual(self.ask(batcher, clips), [str(len(c)) for c in clips])
        self.assertEqual(passes, [4])

    def test_a_pass_holds_no_more_padded_audio_than_its_most(self):
        passes = []

        def many(clips):
            passes.append(len(clips) * max(len(c) for c in clips))
            return ["" for _ in clips]

        batcher = stt_server.Batcher(many, most=8, gather_s=0.2, most_s=2.0)
        self.ask(batcher, [voice(0.9) for _ in range(5)] + [voice(3.0)])
        # A clip past the most on its own still goes, alone.
        self.assertTrue(all(p <= 2 * RATE * 2 or p == 3 * RATE * 2 for p in passes), passes)

    def test_an_asker_that_went_away_does_not_stop_the_others(self):
        go = threading.Event()

        def many(clips):
            go.wait(5)
            return ["ok" for _ in clips]

        batcher = stt_server.Batcher(many, most=1, gather_s=0.0)
        first, gone = batcher.submit(b"aa"), batcher.submit(b"bb")
        self.assertTrue(gone.cancel())
        go.set()
        self.assertEqual(first.result(5), "ok")
        self.assertEqual(batcher(b"cc"), "ok")

    def test_too_few_answers_is_every_askers_error_not_a_wait(self):
        batcher = stt_server.Batcher(lambda clips: [], gather_s=0.0)
        with self.assertRaises(RuntimeError):
            batcher.submit(b"aa").result(5)

    def test_a_failed_pass_is_each_askers_error_and_the_next_one_runs(self):
        def many(clips):
            if clips[0] == b"bad!":
                raise RuntimeError("no memory")
            return ["ok" for _ in clips]

        batcher = stt_server.Batcher(many, gather_s=0.0)
        with self.assertRaises(RuntimeError):
            batcher(b"bad!")
        self.assertEqual(batcher(b"good"), "ok")


class ProcessTest(unittest.TestCase):
    def test_unmasking_as_one_number_is_the_byte_by_byte_xor(self):
        rng = random.Random(7)
        for n in (0, 1, 3, 4, 5, 639, 640, 3200):
            data, mask = bytes(rng.randrange(256) for _ in range(n)), bytes(rng.randrange(256) for _ in range(4))
            self.assertEqual(stt_server.unmask(data, mask), bytes(b ^ mask[i % 4] for i, b in enumerate(data)))

    def test_forked_workers_count_into_the_same_numbers(self):
        metrics = stt_server.Metrics(workers=2)
        ctx = multiprocessing.get_context("fork")

        def count(worker):
            metrics.add("stt_uploads_total")
            metrics.waiting(worker, worker + 1)
            metrics.observe("stt_batch_size", 3)

        procs = [ctx.Process(target=count, args=(i,)) for i in range(2)]
        for p in procs:
            p.start()
        for p in procs:
            p.join(10)
        said = metrics.text().splitlines()
        self.assertIn("stt_uploads_total 2", said)
        self.assertIn("stt_clips_waiting 3", said)
        self.assertIn('stt_batch_size_bucket{le="4"} 2', said)
        self.assertIn("stt_batch_size_sum 6", said)


class SocketTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.log = io.StringIO()
        cls.decoder = Decoder()
        cls.loop = asyncio.new_event_loop()
        sock = socket.socket()
        sock.bind(("127.0.0.1", 0))
        cls.port = sock.getsockname()[1]
        sock.close()
        server = stt_server.Server(cls.decoder, log=cls.log)
        ready = threading.Event()

        def run():
            asyncio.set_event_loop(cls.loop)
            cls.listening = cls.loop.run_until_complete(
                asyncio.start_server(server.handle, "127.0.0.1", cls.port))
            ready.set()
            cls.loop.run_forever()

        threading.Thread(target=run, daemon=True).start()
        ready.wait(5)

    @classmethod
    def tearDownClass(cls):
        cls.loop.call_soon_threadsafe(cls.loop.stop)

    def url(self, path=stt_server.PATH, query=None):
        q = "&".join(f"{k}={v}" for k, v in (query or stt_arm_deepgram.QUERY))
        return f"ws://127.0.0.1:{self.port}{path}?{q}"

    def test_the_deepgram_arm_streams_a_clip_through_it(self):
        audio = quiet(0.4) + voice(1.2) + quiet(0.5) + voice(0.6, seed=5) + quiet(0.1)
        text, first, final = stt_arm_deepgram.stream(self.url(), {"Authorization": "Token test"}, audio,
                                                     sleep=lambda s: None)
        # Two stretches: the first ended by its pause (1.2 s and the 0.3 s endpoint: 4 words from the stand-in),
        # the second by `Finalize` (0.7 s: 2 words).
        self.assertEqual(len(text.split()), 4 + 2)
        self.assertIsNotNone(first)
        self.assertIsNotNone(final)
        self.assertLessEqual(first, final)
        # The journal line has counts and times, never the words.
        self.assertIn("decodes in", self.log.getvalue())
        self.assertNotIn("lamp", self.log.getvalue())

    def post(self, body):
        url = f"http://127.0.0.1:{self.port}{stt_server.POST_PATH}"
        try:
            with urllib.request.urlopen(urllib.request.Request(url, data=body, method="POST"), timeout=5) as answer:
                return answer.status, json.load(answer)
        except urllib.error.HTTPError as refused:
            return refused.code, json.load(refused)

    def test_a_posted_file_is_answered_with_its_words(self):
        # 1.2 s: 3 words from the stand-in.
        self.assertEqual(self.post(wav(voice(1.2))), (200, {"text": "lamp lamp lamp", "duration": 1.2}))
        self.assertIn("a file of 1.2 s of audio", self.log.getvalue())
        self.assertNotIn("lamp", self.log.getvalue())

    def test_a_file_that_is_not_16k_wav_is_refused(self):
        for body in (b"not audio", wav(voice(0.5), rate=8000)):
            status, answer = self.post(body)
            self.assertEqual(status, 400)
            self.assertIn("16 kHz", answer["error"])

    def metrics(self):
        with urllib.request.urlopen(f"http://127.0.0.1:{self.port}/metrics", timeout=5) as answer:
            self.assertTrue(answer.headers["Content-Type"].startswith("text/plain; version=0.0.4"))
            text = answer.read().decode()
        return text, {k: float(v) for k, v in (line.rsplit(" ", 1) for line in text.splitlines() if line[0] != "#")}

    def test_metrics_count_calls_uploads_and_errors_and_never_say_a_word(self):
        _, before = self.metrics()
        audio = quiet(0.4) + voice(1.2) + quiet(0.5)
        stt_arm_deepgram.stream(self.url(), {"Authorization": "Token test"}, audio, sleep=lambda s: None)
        self.post(wav(voice(1.2)))
        self.post(b"not audio")
        for _ in range(100):  # the call's own end is counted just after the client has its answer
            text, after = self.metrics()
            if after["stt_calls_total"] > before["stt_calls_total"] and not after["stt_calls_open"]:
                break
            threading.Event().wait(0.02)
        more = lambda name: after[name] - before[name]
        self.assertEqual(more("stt_calls_total"), 1)
        self.assertEqual(after["stt_calls_open"], 0)
        self.assertEqual(more("stt_uploads_total"), 1)
        self.assertAlmostEqual(more("stt_audio_seconds_total"), 2.1 + 1.2, places=2)
        self.assertEqual(more('stt_errors_total{kind="refused"}'), 1)
        self.assertEqual(more("stt_final_latency_seconds_count"), 1)
        self.assertEqual(more("stt_batch_size_count"), more("stt_decode_seconds_count"))
        self.assertGreater(more("stt_batch_size_count"), 0)
        self.assertEqual(after["stt_clips_waiting"], 0)
        for never in ("lamp", "127.0.0.1", "Token"):
            self.assertNotIn(never, text)

    def test_a_call_that_vanishes_is_counted_as_lost(self):
        _, before = self.metrics()
        sock = socket.create_connection(("127.0.0.1", self.port), timeout=5)
        sock.sendall((f"GET {stt_server.PATH} HTTP/1.1\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n").encode())
        self.assertIn(b"101", sock.recv(4096))
        self.assertEqual(self.metrics()[1]["stt_calls_open"], 1)
        sock.close()
        for _ in range(100):
            _, after = self.metrics()
            if not after["stt_calls_open"]:
                break
            threading.Event().wait(0.02)
        lost = 'stt_errors_total{kind="connection_lost"}'
        self.assertEqual(after[lost] - before[lost], 1)

    def test_another_path_or_encoding_is_refused(self):
        for url, status in ((self.url("/ws/other"), 404),
                            (self.url(query=[("encoding", "mulaw"), ("sample_rate", "8000")]), 400)):
            request = urllib.request.Request(url.replace("ws://", "http://"), headers={
                "Upgrade": "websocket", "Connection": "Upgrade", "Sec-WebSocket-Key": "dGhlIHNhbXBsZSBub25jZQ==",
                "Sec-WebSocket-Version": "13"})
            with self.assertRaises(urllib.error.HTTPError) as caught:
                urllib.request.urlopen(request, timeout=5)
            self.assertEqual(caught.exception.code, status)

    def test_the_handshake_key_is_the_protocols(self):
        # RFC 6455's own example.
        self.assertEqual(stt_server.accept_key("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=")


if __name__ == "__main__":
    unittest.main()
