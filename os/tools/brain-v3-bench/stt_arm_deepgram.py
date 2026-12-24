#!/usr/bin/env python3
"""Desk trial 6's Deepgram arm: each clip streamed in real time over Deepgram's websocket protocol, with
the voice's own query (`second_provider/net/stt.rs`): nova-3-general, linear16 at 16 kHz, English,
smart_format, interim results, endpointing 300 ms, VAD events, and the lamp's name as a key term. After a
clip's last sample it sends `Finalize`, as the voice does at a line's end, takes the final words, then
`CloseStream`. Python's own library only.

    stt_arm_deepgram.py SET_DIR OUT.tsv --url WSS_URL --key-file PATH [--key-var NAME] [--limit N]
                        [--keyterm Lamp] [--auth Token]

--url: the listen socket without its query: Deepgram's `wss://api.deepgram.com/v1/listen`, or through the
company's relay its `<base>/ws/audio/transcriptions`, as the voice builds it. --key-file: the key is read from
this file and sent as `Authorization: <auth> <key>`; it is never printed, logged or written. A file of one
line is the key itself; an env file (`NAME=value` lines, such as a relay's key file) needs --key-var, the
name whose value is the key. A key with a space or a line break in it is refused.

A clip that fails ends the run, but the rows of the clips before it are written first.

first_s: when the first reply with words came, from the stream's start; final_s: when the last final words
came after `Finalize`. Both in audio time, as the clip is sent in real time from its first sample.
"""
import argparse
import base64
import json
import os
import socket
import ssl
import struct
import sys
import threading
import time
import urllib.parse
import wave
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stt_common  # noqa: E402

FRAME_S = 0.02
QUERY = [("model", "nova-3-general"), ("encoding", "linear16"), ("sample_rate", "16000"), ("channels", "1"),
         ("language", "en"), ("smart_format", "true"), ("interim_results", "true"), ("endpointing", "300"),
         ("vad_events", "true")]
# How long a clip waits for `Finalize`'s final words, then for the socket to close (the voice's own).
FINALIZE_S, FINISH_S = 1.0, 15.0


class Socket:
    """A websocket client, enough for Deepgram: binary and text frames out (masked), text frames in, pings
    answered, a close."""

    def __init__(self, url, headers, timeout=10.0):
        u = urllib.parse.urlsplit(url)
        port = u.port or (443 if u.scheme == "wss" else 80)
        raw = socket.create_connection((u.hostname, port), timeout=timeout)
        self.sock = ssl.create_default_context().wrap_socket(raw, server_hostname=u.hostname) \
            if u.scheme == "wss" else raw
        key = base64.b64encode(os.urandom(16)).decode()
        path = (u.path or "/") + (f"?{u.query}" if u.query else "")
        lines = [f"GET {path} HTTP/1.1", f"Host: {u.hostname}:{port}", "Upgrade: websocket",
                 "Connection: Upgrade", f"Sec-WebSocket-Key: {key}", "Sec-WebSocket-Version: 13"]
        lines += [f"{k}: {v}" for k, v in headers.items()]
        self.sock.sendall(("\r\n".join(lines) + "\r\n\r\n").encode())
        head = b""
        while b"\r\n\r\n" not in head:
            chunk = self.sock.recv(4096)
            if not chunk:
                raise ConnectionError("closed during the handshake")
            head += chunk
        head, self.pending = head.split(b"\r\n\r\n", 1)
        status = head.split(b"\r\n", 1)[0].decode(errors="replace")
        if " 101 " not in f"{status} ":
            # The status line only: a body may echo what was sent.
            raise ConnectionError(f"refused: {status}")
        self.lock = threading.Lock()
        self.sock.settimeout(None)

    def send(self, payload, opcode):
        """One masked frame: 0x1 text, 0x2 binary, 0x8 close, 0xA pong."""
        mask = os.urandom(4)
        n = len(payload)
        head = bytes([0x80 | opcode])
        if n < 126:
            head += bytes([0x80 | n])
        elif n < 65536:
            head += bytes([0x80 | 126]) + struct.pack("!H", n)
        else:
            head += bytes([0x80 | 127]) + struct.pack("!Q", n)
        body = bytes(b ^ mask[i % 4] for i, b in enumerate(payload))
        with self.lock:
            self.sock.sendall(head + mask + body)

    def _read(self, n):
        while len(self.pending) < n:
            chunk = self.sock.recv(65536)
            if not chunk:
                raise ConnectionError("closed")
            self.pending += chunk
        out, self.pending = self.pending[:n], self.pending[n:]
        return out

    def receive(self):
        """The next text message; None when the server closed."""
        parts = []
        while True:
            b0, b1 = self._read(2)
            opcode, n = b0 & 0x0F, b1 & 0x7F
            if n == 126:
                n = struct.unpack("!H", self._read(2))[0]
            elif n == 127:
                n = struct.unpack("!Q", self._read(8))[0]
            mask = self._read(4) if b1 & 0x80 else None
            data = self._read(n)
            if mask:
                data = bytes(b ^ mask[i % 4] for i, b in enumerate(data))
            if opcode == 0x8:
                return None
            if opcode == 0x9:
                self.send(data, 0xA)
                continue
            if opcode in (0x1, 0x2, 0x0):
                parts.append(data)
                if b0 & 0x80:
                    return b"".join(parts).decode("utf-8", errors="replace")

    def close(self):
        try:
            self.send(struct.pack("!H", 1000), 0x8)
        except OSError:
            pass
        self.sock.close()


def stream(url, headers, pcm, rate=16000, clock=time.monotonic, sleep=time.sleep):
    """(text, first_s, final_s) for one clip of 16-bit PCM bytes, sent in real time."""
    sock = Socket(url, headers)
    finals, first, last, done = [], [None], [None], threading.Event()
    finalized = threading.Event()
    start = [None]

    def reader():
        while True:
            try:
                message = sock.receive()
            except (ConnectionError, OSError):
                break
            if message is None:
                break
            at = clock() - start[0]
            try:
                reply = json.loads(message)
            except ValueError:
                continue
            if reply.get("type") != "Results":
                continue
            words = ((reply.get("channel") or {}).get("alternatives") or [{}])[0].get("transcript", "").strip()
            if words and first[0] is None:
                first[0] = at
            if reply.get("is_final") and words:
                finals.append(words)
                last[0] = at
            if reply.get("from_finalize"):
                finalized.set()
        done.set()

    start[0] = clock()
    threading.Thread(target=reader, daemon=True).start()
    step = int(rate * FRAME_S) * 2
    for i in range(0, len(pcm), step):
        due = start[0] + (i // 2) / rate
        wait = due - clock()
        if wait > 0:
            sleep(wait)
        sock.send(pcm[i:i + step], 0x2)
    sock.send(json.dumps({"type": "Finalize"}).encode(), 0x1)
    finalized.wait(FINALIZE_S)
    sock.send(json.dumps({"type": "CloseStream"}).encode(), 0x1)
    done.wait(FINISH_S)
    sock.close()
    return " ".join(finals), first[0], last[0]


def read_key(path, name=None):
    """The key from `path`: the value of `name` in an env file, or a one-line file whole. Never shown, not
    even in an error."""
    text = Path(path).read_text(encoding="utf-8")
    if name:
        values = [line.split("=", 1)[1] for line in text.splitlines()
                  if line.split("=", 1)[0].strip().removeprefix("export ").strip() == name and "=" in line]
        if len(values) != 1:
            raise SystemExit(f"--key-var {name}: found {len(values)} times in the key file (want once)")
        key = values[0].strip().strip("'\"")
    else:
        key = text.strip()
        if "=" in key or "\n" in key:
            raise SystemExit("the key file has lines or a NAME=value: give --key-var, the name of the key's line")
    if not key or any(c.isspace() for c in key):
        raise SystemExit("the key is empty or has a space or a line break in it: refused")
    return key


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("set_dir")
    p.add_argument("out")
    p.add_argument("--url", required=True)
    p.add_argument("--key-file", required=True)
    p.add_argument("--key-var", help="the NAME of the key's line in an env file")
    p.add_argument("--auth", default="Token")
    p.add_argument("--keyterm", action="append", default=None)
    p.add_argument("--limit", type=int)
    a = p.parse_args(argv)
    key = read_key(a.key_file, a.key_var)
    query = QUERY + [("keyterm", t) for t in (a.keyterm or ["Lamp"])]
    url = a.url + "?" + urllib.parse.urlencode(query)
    headers = {"Authorization": f"{a.auth} {key}"}
    rows = []
    items = stt_common.manifest(a.set_dir)[: a.limit]
    for n, item in enumerate(items):
        with wave.open(str(Path(a.set_dir) / item["file"]), "rb") as w:
            if (w.getframerate(), w.getnchannels(), w.getsampwidth()) != (16000, 1, 2):
                raise SystemExit(f"{item['file']}: not 16 kHz mono 16-bit")
            pcm = w.readframes(w.getnframes())
        t0 = time.monotonic()
        try:
            text, first, final = stream(url, headers, pcm)
        except (ConnectionError, OSError) as e:
            # The clips done so far are kept; the error's own words only: never the key or the request.
            stt_common.write(a.out, rows)
            raise SystemExit(f"{item['file']}: {type(e).__name__}: {str(e)[:120]}")
        took = time.monotonic() - t0
        rows.append((item["file"], text, stt_common.seconds(first), stt_common.seconds(final), f"{took:.3f}"))
        if n % 50 == 0:
            print(f"{n}/{len(items)}", file=sys.stderr, flush=True)
    stt_common.write(a.out, rows)


if __name__ == "__main__":
    main()
