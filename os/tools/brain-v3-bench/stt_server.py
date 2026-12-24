"""Speech to text on our own GPU, with the socket the voice already speaks (desk trial 6, the PM's 23 Dec
07:40 item 2): Parakeet TDT 0.6B behind our proxy, in place of Deepgram's route.

The voice (`net/stt.rs`) and `stt_arm_deepgram.py` talk to it unchanged, with only the route different:
- in: 16 kHz mono 16-bit audio as binary frames; `{"type": "Finalize"}` and `{"type": "CloseStream"}` as text;
- out: Deepgram's `Results` (`is_final`, `speech_final`, `from_finalize`, `start`, `duration`,
  `channel.alternatives[0].transcript` and `words`), `SpeechStarted` (`timestamp`) and a closing `Metadata`.

How it streams: the model has no streaming mode, so the open stretch of speech (since the last final) is
decoded again every `--every` seconds of new audio (0.48 s, as trial 6's arm did) and said as an interim
result. A pause of `endpointing` ms (the query's, 300 by default) ends the stretch: its last decode is said as
final with `speech_final`; a stretch starts 0.3 s before its first loud frame, so a soft onset is kept.
`Finalize` says whatever is open as final with `from_finalize`, at once. A stretch
longer than `--longest` seconds is said as final where it stands, so one decode never grows without bound.

A pause is the level falling under the room's: each 20 ms frame's level against a floor that follows the
quietest frames, speech at `--over` dB above it (and never under `--least` dBFS).

One whole file, without a socket (for a try by hand):
- `POST /v1/audio/transcriptions` with a 16 kHz mono 16-bit WAV file as the body, up to 5 minutes: the answer is
  `{"text": ..., "duration": ...}`.

    curl --data-binary @clip.wav http://127.0.0.1:8765/v1/audio/transcriptions

`GET /metrics` answers counts and times in Prometheus' text format (calls and uploads, seconds of audio, errors,
how late final words were, model pass time and size, clips waiting). Never words, names or addresses: the only
label is an error's kind, from a fixed list.

It listens on a private address only (`--listen`, default loopback): the proxy in front of it checks the key,
as for every model. It keeps nothing: no audio and no words are written or logged, only counts and times.

    stt_server.py [--listen 127.0.0.1:8765] [--device cuda] [--model nvidia/parakeet-tdt-0.6b-v2] [--workers 1]
                  [--boost "Lamp" --boost "Hey Lamp"] [--boost-weight 1.0]

Needs `nemo_toolkit[asr]` and torch for the model (`Parakeet`); everything else is the standard library, so
the test (`stt-server-test.py`) runs it with a stand-in decoder and no GPU.
"""
import argparse
import array
import asyncio
import base64
import concurrent.futures
import contextlib
import hashlib
import io
import json
import math
import multiprocessing
import multiprocessing.connection
import operator
import queue
import signal
import struct
import sys
import threading
import time
import urllib.parse
import wave

RATE = 16000
FRAME = RATE // 50  # 20 ms
GUID = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
PATH = "/ws/audio/transcriptions"
# The largest frame taken from a client: 1 s of audio is 32 KB, so this is far above any real one.
MOST_FRAME = 1 << 20
# One whole file, posted: 5 minutes, so one decode never grows without bound, and room for a WAV's header.
POST_PATH = "/v1/audio/transcriptions"
MOST_FILE_S = 300
MOST_FILE = MOST_FILE_S * RATE * 2 + 4096
# Frames read from a socket and not yet taken: read as they arrive, so a call that falls behind shows as late.
MOST_QUEUED = 256


class Parakeet:
    """`nvidia/parakeet-tdt-0.6b-v2`, from its official release: the model's own features, encoder and greedy
    decoding over the audio given, as `transcribe` runs them, without its data loader. `boost` is phrases the
    decoding leans towards, the server's key terms, by `weight`."""

    def __init__(self, name, device, boost=(), weight=1.0):
        import torch  # noqa: F401
        import nemo.collections.asr as nemo_asr
        self.torch = torch
        self.model = nemo_asr.models.ASRModel.from_pretrained(name, map_location=device)
        self.model.eval()
        self.model.preprocessor.featurizer.dither = 0.0
        self.model.preprocessor.featurizer.pad_to = 0
        self.device = device
        if boost:
            from omegaconf import open_dict
            decoding = self.model.cfg.decoding.copy()
            with open_dict(decoding):
                decoding.greedy.boosting_tree = {"key_phrases_list": list(boost)}
                decoding.greedy.boosting_tree_alpha = weight
            self.model.change_decoding_strategy(decoding, verbose=False)

    def __call__(self, samples):
        return self.many([samples])[0]

    def many(self, clips):
        """Several clips in one pass of the model, each padded to the longest; its words, in the same order."""
        import numpy as np
        torch = self.torch
        audios = [np.frombuffer(c, dtype=np.int16).astype(np.float32) / 32768.0 for c in clips]
        padded = np.zeros((len(audios), max(len(a) for a in audios)), dtype=np.float32)
        for row, a in zip(padded, audios):
            row[:len(a)] = a
        signal = torch.from_numpy(padded).to(self.device)
        length = torch.tensor([len(a) for a in audios], device=self.device)
        with torch.inference_mode():
            feats, feats_len = self.model.preprocessor(input_signal=signal, length=length)
            enc, enc_len = self.model.encoder(audio_signal=feats, length=feats_len)
            hyps = self.model.decoding.rnnt_decoder_predictions_tensor(encoder_output=enc,
                                                                      encoded_lengths=enc_len)
        # Older releases answer (best, all); a row may itself be its n best.
        hyps = hyps[0] if isinstance(hyps, tuple) else hyps
        rows = [h[0] if isinstance(h, (list, tuple)) else h for h in hyps]
        return [" ".join((getattr(h, "text", h) or "").split()) for h in rows]


class Metrics:
    """What `GET /metrics` answers: counts and times only. Names and labels are all here; nothing a client sends
    becomes one."""

    COUNTERS = {"stt_calls_total": "Websocket calls finished, however they ended.",
                "stt_uploads_total": "Posted files answered.",
                "stt_audio_seconds_total": "Seconds of audio taken, calls and uploads.",
                "stt_errors_total": "Requests refused, connections lost, and failures, by kind."}
    GAUGES = {"stt_calls_open": "Websocket calls open now.",
              "stt_clips_waiting": "Clips waiting for a model pass now."}
    HISTOGRAMS = {
        "stt_final_latency_seconds": ("A call's final words: from the audio (or Finalize) that ended the stretch "
                                      "reaching the server to the words being sent; the pause itself not counted.",
                                      (0.05, 0.1, 0.25, 0.5, 1, 2, 5, 10, 30)),
        "stt_decode_seconds": ("One pass of the model.", (0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1, 2.5, 5)),
        "stt_batch_size": ("Clips in one pass of the model.", (1, 2, 4, 8, 16, 32))}
    KINDS = ("refused", "connection_lost", "failed")

    def __init__(self, workers=1):
        # Every number in one flat array, so worker processes forked after this count into the same ones.
        keys = [name for name in self.COUNTERS if name != "stt_errors_total"] + list(self.KINDS) + ["open"]
        keys += [("waiting", i) for i in range(workers)]
        for name, (_, bounds) in self.HISTOGRAMS.items():
            keys += [(name, bound) for bound in bounds] + [(name, "sum"), (name, "count")]
        self.at = {key: i for i, key in enumerate(keys)}
        self.workers = workers
        self.values = multiprocessing.get_context("fork").Array("d", len(keys))
        self.lock = self.values.get_lock()

    def _add(self, key, by):
        self.values[self.at[key]] += by

    def add(self, name, by=1):
        with self.lock:
            self._add(name, by)

    def error(self, kind):
        self.add(kind)

    def waiting(self, worker, clips):
        with self.lock:
            self.values[self.at["waiting", worker]] = clips

    def observe(self, name, value):
        with self.lock:
            for bound in self.HISTOGRAMS[name][1]:
                if value <= bound:
                    self._add((name, bound), 1)
            self._add((name, "sum"), value)
            self._add((name, "count"), 1)

    @contextlib.contextmanager
    def call(self):
        self.add("open")
        try:
            yield
        finally:
            with self.lock:
                self._add("open", -1)
                self._add("stt_calls_total", 1)

    @contextlib.contextmanager
    def errors_counted(self):
        try:
            yield
        except (ConnectionError, asyncio.IncompleteReadError, OSError):
            self.error("connection_lost")
            raise
        except Exception:
            self.error("failed")
            raise

    def text(self):
        lines = []

        def number(key):
            value = self.values[self.at[key]]
            return int(value) if value == int(value) else round(value, 6)

        def head(name, help_, kind):
            lines.extend((f"# HELP {name} {help_}", f"# TYPE {name} {kind}"))

        with self.lock:
            for name, help_ in self.COUNTERS.items():
                head(name, help_, "counter")
                if name == "stt_errors_total":
                    lines.extend(f'{name}{{kind="{kind}"}} {number(kind)}' for kind in self.KINDS)
                else:
                    lines.append(f"{name} {number(name)}")
            waiting = sum(number(("waiting", i)) for i in range(self.workers))
            for name, value in (("stt_calls_open", number("open")), ("stt_clips_waiting", waiting)):
                head(name, self.GAUGES[name], "gauge")
                lines.append(f"{name} {value}")
            for name, (help_, bounds) in self.HISTOGRAMS.items():
                head(name, help_, "histogram")
                lines.extend(f'{name}_bucket{{le="{bound}"}} {number((name, bound))}' for bound in bounds)
                count = number((name, "count"))
                lines.extend((f'{name}_bucket{{le="+Inf"}} {count}', f"{name}_sum {number((name, 'sum'))}",
                              f"{name}_count {count}"))
        return "\n".join(lines) + "\n"


class Batcher:
    """One thread runs the model: the decodes waiting when it comes free go in one pass, up to `most` of them
    and `most_s` seconds of audio once padded, so a long one does not pad many others to its length. Called
    like a decoder, from any thread; `submit` answers with a future instead."""

    def __init__(self, many, most=32, gather_s=0.01, most_s=960.0, metrics=None, worker=0):
        self.many, self.most, self.gather_s, self.metrics, self.worker = many, most, gather_s, metrics, worker
        self.held = None  # the one that did not fit the last pass
        self.most_bytes = round(most_s * RATE) * 2
        self.waiting = queue.SimpleQueue()
        threading.Thread(target=self._run, daemon=True).start()

    def submit(self, samples):
        answer = concurrent.futures.Future()
        self.waiting.put((samples, answer))
        self._count()
        return answer

    def __call__(self, samples):
        return self.submit(samples).result()

    def _count(self):
        if self.metrics:
            self.metrics.waiting(self.worker, self.waiting.qsize() + (self.held is not None))

    def _run(self):
        while True:
            batch = [self.held or self.waiting.get()]
            self.held, longest = None, len(batch[0][0])
            until = time.monotonic() + self.gather_s
            while len(batch) < self.most:
                try:
                    asked = self.waiting.get(timeout=max(0.0, until - time.monotonic()))
                except queue.Empty:
                    break
                if (len(batch) + 1) * max(longest, len(asked[0])) > self.most_bytes:
                    self.held = asked
                    break
                batch.append(asked)
                longest = max(longest, len(asked[0]))
            self._count()
            # An asker that went away takes no part; one taken now can no longer be cancelled under us.
            batch = [(samples, answer) for samples, answer in batch if answer.set_running_or_notify_cancel()]
            if not batch:
                continue
            try:
                began = time.monotonic()
                texts = self.many([samples for samples, _ in batch])
                if self.metrics:  # before the answers, so an asker finds its own pass counted
                    self.metrics.observe("stt_decode_seconds", time.monotonic() - began)
                    self.metrics.observe("stt_batch_size", len(batch))
                if len(texts) != len(batch):
                    raise RuntimeError(f"{len(texts)} answers for {len(batch)} clips")
                for (_, answer), text in zip(batch, texts):
                    answer.set_result(text)
            except Exception as error:  # each asker gets it, and the thread goes on
                for _, answer in batch:
                    if not answer.done():
                        answer.set_exception(error)


def level_db(frame):
    """A frame's level in dBFS (16-bit samples as bytes)."""
    samples = array.array("h", frame)
    if sys.byteorder != "little":
        samples.byteswap()
    if not samples:
        return -120.0
    power = sum(map(operator.mul, samples, samples)) / len(samples)
    return 10 * math.log10(power / (32768.0 ** 2)) if power > 0 else -120.0


class Pauses:
    """Speech or not, frame by frame: a level `over` dB above the room's floor, and at least `least` dBFS.
    The floor starts at `start` dBFS, falls at once to a quieter frame and rises slowly (1 dB a second), so a
    line begun with the stream is still speech, and speech never lifts the floor to itself."""

    def __init__(self, over=12.0, least=-65.0, start=-70.0):
        self.over, self.least, self.floor = over, least, start

    def speech(self, frame):
        db = level_db(frame)
        self.floor = db if db < self.floor else self.floor + 0.02
        return db >= max(self.floor + self.over, self.least)


class Stream:
    """One socket's audio and what is said about it. `say` takes each message (a dict); `decode` is the
    model, bytes of 16-bit audio in, words out. Times are audio time, seconds from the first sample.

    `frames` and `ending` are the same work as `audio` and `finalize`, as steps: each yields the audio it needs
    decoded and takes the words back, so a server can wait for the model without a thread of its own."""

    def __init__(self, decode, say, endpoint_s=0.3, every_s=0.48, longest_s=30.0, pauses=None, before_s=0.3):
        self.decode, self.say = decode, say
        # A stretch begins this much before its first loud frame: a soft onset ("hey") is under the bar.
        self.before = round(before_s * RATE) // FRAME
        self.recent = []
        self.endpoint = round(endpoint_s * RATE)
        self.every = round(every_s * RATE)
        self.longest = round(longest_s * RATE)
        self.pauses = pauses or Pauses()
        self.pending = b""
        self.heard = 0  # samples taken in all
        self.open_at = None  # where the open stretch began, in samples
        self.open = bytearray()
        self.quiet = 0  # samples of pause since the last speech
        self.decoded_at = 0  # the open stretch's length at its last interim
        self.text = ""
        self.speaking = False

    def audio(self, data):
        self._run(self.frames(data))

    def finalize(self):
        self._run(self.ending())

    def _run(self, steps):
        try:
            asked = next(steps)
            while True:
                asked = steps.send(self.decode(asked))
        except StopIteration:
            pass

    def frames(self, data):
        self.pending += data
        while len(self.pending) >= FRAME * 2:
            frame, self.pending = self.pending[:FRAME * 2], self.pending[FRAME * 2:]
            yield from self._frame(frame)

    def ending(self):
        yield from self._final(from_finalize=True)

    def _frame(self, frame):
        at = self.heard
        self.heard += FRAME
        speech = self.pauses.speech(frame)
        if speech:
            self.quiet = 0
            if not self.speaking:
                self.speaking = True
                self.say({"type": "SpeechStarted", "channel": [0], "timestamp": round(at / RATE, 3)})
            if self.open_at is None:
                self.open_at = at - len(self.recent) * FRAME
                self.open = bytearray(b"".join(self.recent))
                self.recent = []
        elif self.open_at is not None:
            self.quiet += FRAME
        if self.open_at is None:
            if self.before:
                self.recent = (self.recent + [frame])[-self.before:]
            return
        self.open += frame
        length = len(self.open) // 2
        if not speech and self.quiet >= self.endpoint:
            self.speaking = False
            yield from self._final(speech_final=True)
        elif length >= self.longest:
            yield from self._final(speech_final=False)
        elif length - self.decoded_at >= self.every:
            self.decoded_at = length
            self.text = yield bytes(self.open)
            if self.text:
                self._results(self.text, is_final=False)

    def _results(self, text, is_final, speech_final=False, from_finalize=False):
        start = self.open_at / RATE
        duration = len(self.open) / 2 / RATE
        words = [{"word": w.strip(".,!?;:").lower(), "punctuated_word": w} for w in text.split()]
        self.say({"type": "Results", "channel_index": [0, 1], "start": round(start, 3),
                  "duration": round(duration, 3), "is_final": is_final, "speech_final": speech_final,
                  "from_finalize": from_finalize,
                  "channel": {"alternatives": [{"transcript": text, "words": words}]}})

    def _final(self, speech_final=False, from_finalize=False):
        """The open stretch said as final, decoded whole, then a new stretch begins."""
        if self.open_at is None:
            if from_finalize:
                self.say({"type": "Results", "start": round(self.heard / RATE, 3), "duration": 0.0,
                          "is_final": True, "speech_final": False, "from_finalize": True,
                          "channel": {"alternatives": [{"transcript": "", "words": []}]}})
            return
        text = (yield bytes(self.open)) or self.text
        self._results(text, is_final=True, speech_final=speech_final, from_finalize=from_finalize)
        self.open_at, self.open, self.quiet, self.decoded_at, self.text = None, bytearray(), 0, 0, ""


def wav_samples(data):
    """A 16 kHz mono 16-bit WAV file's samples, or None for anything else."""
    try:
        with wave.open(io.BytesIO(data)) as f:
            if (f.getframerate(), f.getnchannels(), f.getsampwidth()) != (RATE, 1, 2):
                return None
            return f.readframes(f.getnframes())
    except (wave.Error, EOFError):
        return None


def accept_key(key):
    return base64.b64encode(hashlib.sha1((key + GUID).encode()).digest()).decode()


def unmask(data, mask):
    """`data` XOR the 4-byte mask repeated, as one big number rather than byte by byte."""
    n = len(data)
    key = (mask * (n // 4 + 1))[:n]
    return (int.from_bytes(data, "little") ^ int.from_bytes(key, "little")).to_bytes(n, "little")


async def read_frame(reader):
    """(opcode, payload) of one client frame, unmasked; the client's frames are masked, as the protocol asks."""
    b0, b1 = await reader.readexactly(2)
    n = b1 & 0x7F
    if n == 126:
        n = struct.unpack("!H", await reader.readexactly(2))[0]
    elif n == 127:
        n = struct.unpack("!Q", await reader.readexactly(8))[0]
    if n > MOST_FRAME:
        raise ConnectionError("frame too large")
    mask = await reader.readexactly(4) if b1 & 0x80 else None
    data = await reader.readexactly(n)
    if mask:
        data = unmask(data, mask)
    return b0 & 0x0F, b0 & 0x80, data


def frame(opcode, data):
    head = bytes([0x80 | opcode])
    n = len(data)
    if n < 126:
        head += bytes([n])
    elif n < 65536:
        head += bytes([126]) + struct.pack("!H", n)
    else:
        head += bytes([127]) + struct.pack("!Q", n)
    return head + data


class Server:
    """Each socket a `Stream`, its frames taken on the socket loop, which only waits on the model: decodes go
    through one `Batcher` thread, so those asked for together share a pass of the GPU. Each socket's audio is
    taken in order."""

    def __init__(self, decode, every_s=0.48, longest_s=30.0, log=sys.stderr, batch=32, metrics=None, worker=0):
        self.every_s, self.longest_s, self.log = every_s, longest_s, log
        many = getattr(decode, "many", lambda clips: [decode(c) for c in clips])
        self.metrics = metrics or Metrics()
        self.decode = Batcher(many, most=batch, metrics=self.metrics, worker=worker)

    async def handle(self, reader, writer):
        try:
            await self._handle(reader, writer)
        except (ConnectionError, asyncio.IncompleteReadError, asyncio.LimitOverrunError, OSError):
            pass
        finally:
            writer.close()

    async def _refuse(self, writer, status):
        self.metrics.error("refused")
        writer.write(f"HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".encode())
        await writer.drain()

    async def _answer(self, writer, status, said):
        body = (json.dumps(said) + "\n").encode()
        writer.write(f"HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {len(body)}\r\n"
                     "Connection: close\r\n\r\n".encode() + body)
        await writer.drain()

    async def _post(self, reader, writer, headers):
        """One file in, its words out."""
        length = headers.get("content-length", "")
        if not length.isdigit():
            return await self._refuse(writer, "411 Length Required")
        if int(length) > MOST_FILE:
            self.metrics.error("refused")
            return await self._answer(writer, "413 Content Too Large", {"error": f"at most {MOST_FILE_S} s"})
        if headers.get("expect", "").lower() == "100-continue":
            writer.write(b"HTTP/1.1 100 Continue\r\n\r\n")
        samples = wav_samples(await reader.readexactly(int(length)))
        if samples is None:
            self.metrics.error("refused")
            return await self._answer(writer, "400 Bad Request", {"error": "send a 16 kHz mono 16-bit WAV file"})

        began = time.monotonic()
        text = await asyncio.wrap_future(self.decode.submit(samples)) if samples else ""
        seconds = len(samples) / 2 / RATE
        self.metrics.add("stt_uploads_total")
        self.metrics.add("stt_audio_seconds_total", seconds)
        await self._answer(writer, "200 OK", {"text": text, "duration": round(seconds, 3)})
        print(f"stt_server: a file of {seconds:.1f} s of audio, answered in {time.monotonic() - began:.2f} s",
              file=self.log, flush=True)

    async def _handle(self, reader, writer):
        request = (await reader.readuntil(b"\r\n\r\n")).decode("latin-1")
        lines = request.split("\r\n")
        parts = lines[0].split(" ")
        headers = {k.strip().lower(): v.strip()
                   for k, _, v in (line.partition(":") for line in lines[1:] if line)}
        target = urllib.parse.urlsplit(parts[1] if len(parts) > 1 else "")
        if parts[0] == "GET" and target.path == "/metrics":
            body = self.metrics.text().encode()
            writer.write(("HTTP/1.1 200 OK\r\nContent-Type: text/plain; version=0.0.4; charset=utf-8\r\n"
                          f"Content-Length: {len(body)}\r\nConnection: close\r\n\r\n").encode() + body)
            return await writer.drain()
        if parts[0] == "POST" and target.path == POST_PATH:
            with self.metrics.errors_counted():
                return await self._post(reader, writer, headers)
        if target.path != PATH or "sec-websocket-key" not in headers:
            return await self._refuse(writer, "404 Not Found")
        query = dict(urllib.parse.parse_qsl(target.query))
        if (query.get("encoding", "linear16"), query.get("sample_rate", "16000"),
                query.get("channels", "1")) != ("linear16", "16000", "1"):
            return await self._refuse(writer, "400 Bad Request")
        endpointing = query.get("endpointing", "300")
        endpoint_s = int(endpointing) / 1000 if endpointing.isdigit() else 0.3
        writer.write(("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
                      f"Sec-WebSocket-Accept: {accept_key(headers['sec-websocket-key'])}\r\n\r\n").encode())
        with self.metrics.call(), self.metrics.errors_counted():
            await self._call(reader, writer, endpoint_s)

    async def _call(self, reader, writer, endpoint_s):
        """One socket's call, after the handshake."""
        began, decodes, took, out = time.monotonic(), [0], [0.0], []
        stream = Stream(None, out.append, endpoint_s=endpoint_s, every_s=self.every_s, longest_s=self.longest_s)

        async def drive(steps):
            asked = next(steps, None)
            while asked is not None:
                t0 = time.monotonic()
                text = await asyncio.wrap_future(self.decode.submit(asked))
                took[0] += time.monotonic() - t0
                decodes[0] += 1
                try:
                    asked = steps.send(text)
                except StopIteration:
                    break
        closing = False
        queued = asyncio.Queue(MOST_QUEUED)

        async def read():
            try:
                while True:
                    got = await read_frame(reader)
                    await queued.put((got, time.monotonic()))
            except Exception as error:  # the call's end, met in its turn
                await queued.put((error, time.monotonic()))

        reading = asyncio.create_task(read())
        try:
            while not closing:
                got, arrived = await queued.get()
                if isinstance(got, Exception):
                    raise got
                opcode, _, data = got
                if opcode == 0x2:
                    self.metrics.add("stt_audio_seconds_total", len(data) / 2 / RATE)
                    await drive(stream.frames(data))
                elif opcode == 0x1:
                    try:
                        kind = json.loads(data).get("type")
                    except (ValueError, AttributeError):
                        kind = None
                    if kind in ("Finalize", "CloseStream"):
                        await drive(stream.ending())
                    closing = kind == "CloseStream"
                elif opcode == 0x9:
                    writer.write(frame(0xA, data))
                elif opcode == 0x8:
                    closing = True
                while out:
                    said = out.pop(0)
                    if said.get("is_final") and said["channel"]["alternatives"][0]["transcript"]:
                        self.metrics.observe("stt_final_latency_seconds", time.monotonic() - arrived)
                    writer.write(frame(0x1, json.dumps(said).encode()))
                await writer.drain()
        finally:
            reading.cancel()
        writer.write(frame(0x1, json.dumps({"type": "Metadata", "duration": round(stream.heard / RATE, 3),
                                            "channels": 1}).encode()))
        writer.write(frame(0x8, struct.pack("!H", 1000)))
        await writer.drain()
        # Counts and times only: never the audio or the words.
        print(f"stt_server: a socket of {stream.heard / RATE:.1f} s of audio, {decodes[0]} decodes in "
              f"{took[0]:.2f} s, open {time.monotonic() - began:.1f} s", file=self.log, flush=True)


async def serve(server, host, port, shared=False):
    listening = await asyncio.start_server(server.handle, host, port, reuse_port=shared or None)
    async with listening:
        await listening.serve_forever()


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--listen", default="127.0.0.1:8765")
    p.add_argument("--model", default="nvidia/parakeet-tdt-0.6b-v2")
    p.add_argument("--device", default="cuda")
    p.add_argument("--every", type=float, default=0.48)
    p.add_argument("--longest", type=float, default=30.0)
    p.add_argument("--batch", type=int, default=32)
    p.add_argument("--workers", type=int, default=1)
    p.add_argument("--boost", action="append", default=[], metavar="PHRASE", help="a key term; may be repeated")
    p.add_argument("--boost-weight", type=float, default=1.0)
    a = p.parse_args(argv)
    sys.exit(run(a.workers, lambda worker, metrics: work(a, worker, metrics)))


def work(a, worker, metrics):
    """One process's serving: its own copy of the model, its share of the connections."""
    host, _, port = a.listen.rpartition(":")
    decode = Parakeet(a.model, a.device, a.boost, a.boost_weight)
    decode(b"\x00\x00" * RATE)  # the device's first-call cost, before any socket
    print(f"stt_server: {a.model} on {a.device}, listening on {a.listen} (worker {worker + 1} of {a.workers})",
          file=sys.stderr, flush=True)
    server = Server(decode, a.every, a.longest, batch=a.batch, metrics=metrics, worker=worker)
    asyncio.run(serve(server, host, int(port), shared=a.workers > 1))


def run(workers, work):
    """`work(worker, metrics)` in `workers` processes sharing the port and the numbers, until one ends or a stop
    is asked. One that ends takes the others with it, so whatever restarts the service restarts them all."""
    metrics = Metrics(workers)
    ctx = multiprocessing.get_context("fork")  # before torch is imported: each process loads its own
    procs = [ctx.Process(target=work, args=(i, metrics), daemon=True) for i in range(workers)]
    for proc in procs:
        proc.start()
    stopped = []

    def stop(signum, frame):
        stopped.append(signum)
        for proc in procs:
            proc.terminate()

    signal.signal(signal.SIGTERM, stop)
    signal.signal(signal.SIGINT, stop)
    multiprocessing.connection.wait([proc.sentinel for proc in procs])
    for proc in procs:
        proc.terminate()
    for proc in procs:
        proc.join(10)
    return 0 if stopped else 1


if __name__ == "__main__":
    main()
