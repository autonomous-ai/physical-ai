#!/usr/bin/env python3
"""How long the words of a pause take, from this computer: each clip in real time in blocks of 10 ms with pai-hear's own
query, `Finalize` 0.2 s after its last sound, and the time until every word up to there is settled. Asked again, as
pai-hear does, while an answer stops short. Prints times and counts only, never a word, an address or the key.
Python's own library only.

    pause_words.py CLIPS --base WSS_OR_HTTPS_BASE --key-file PATH [--key-var NAME] [--count 12]

CLIPS: a folder of WAV files, 16 kHz, mono, 16 bit, that begin and end as they like. --base: what stands before
`/ws/audio/transcriptions` and `/ws/parakeet/audio/transcriptions`. --key-file: one line with the key, or an env file
with --key-var.
"""
import argparse
import array
import base64
import glob
import json
import os
import select
import socket
import ssl
import statistics
import struct
import threading
import time
import urllib.parse
import wave

PATHS = {"parakeet": "/ws/parakeet/audio/transcriptions", "nova": "/ws/audio/transcriptions"}
QUERY = [("model", "nova-3-general"), ("encoding", "linear16"), ("sample_rate", "16000"), ("channels", "1"),
         ("language", "en"), ("smart_format", "true"), ("interim_results", "true"), ("endpointing", "300"),
         ("vad_events", "true"), ("keyterm", "Lamp"), ("keyterm", "Hey Lamp")]
BLOCK = 320  # bytes: 10 ms


class Socket:
    """A websocket client, enough for Deepgram: binary and text frames out (masked), text frames in, pings
    answered, a close."""

    def __init__(self, url, headers, timeout=10.0):
        u = urllib.parse.urlsplit(url)
        port = u.port or (443 if u.scheme == "wss" else 80)
        raw = socket.create_connection((u.hostname, port), timeout=timeout)
        raw.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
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

    def _some(self):
        """What has come. One thread writes while another reads, and one encrypted connection bears only one at a time
        (Pipeline, on the lamp's Python 3.11)."""
        while True:
            select.select([self.sock], [], [], 0.05)
            with self.lock:
                buffered = isinstance(self.sock, ssl.SSLSocket) and self.sock.pending()
                if buffered or select.select([self.sock], [], [], 0)[0]:
                    return self.sock.recv(65536)

    def _read(self, n):
        while len(self.pending) < n:
            chunk = self._some()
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


def key_of(path, name):
    lines = open(path).read().split("\n")
    if name:
        lines = [l.split("=", 1)[1].strip().strip("\"'") for l in lines if l.startswith(name + "=")]
    return lines[0].strip()


def clip(path):
    """Its sound up to its last loud 10 ms, and how long that is."""
    with wave.open(path) as w:
        assert (w.getframerate(), w.getnchannels(), w.getsampwidth()) == (16000, 1, 2), "16 kHz, mono, 16 bit"
        sound = array.array("h", w.readframes(w.getnframes()))
    loud = [sum(x * x for x in sound[i:i + 160]) for i in range(0, len(sound) - 160, 160)]
    last = max(i for i, x in enumerate(loud) if x > max(loud) * 1e-3) + 1
    return sound[:last * 160].tobytes(), last * 0.01


def one(url, key, path):
    """(seconds from the ask to the first answer, to the settled words, asks)"""
    sound, end = clip(path)
    sound += bytes(BLOCK * 200)
    sock = Socket(url + "?" + urllib.parse.urlencode(QUERY, quote_via=urllib.parse.quote),
                  {"Authorization": "Token " + key})
    asked, first, here, through, asks = [None], [None], [None], [0.0], [0]

    def ask():
        asks[0] += 1
        sock.send(b'{"type":"Finalize"}', 1)

    def reads():
        while True:
            try:
                message = sock.receive()
            except (ConnectionError, OSError):
                return
            if message is None:
                return
            said, now = json.loads(message), time.monotonic()
            if said.get("type") != "Results":
                continue
            if said.get("is_final"):
                through[0] = max(through[0], said.get("start", 0) + said.get("duration", 0))
            if asked[0] and not here[0]:
                if said.get("from_finalize") and not first[0]:
                    first[0] = now
                if through[0] >= end - 0.05:
                    here[0] = now
                elif said.get("from_finalize") and asks[0] < 6:
                    ask()

    threading.Thread(target=reads, daemon=True).start()
    start, pause = time.monotonic(), round((end + 0.2) * 100)
    for i in range(len(sound) // BLOCK):
        time.sleep(max(0, start + i * 0.01 - time.monotonic()))
        sock.send(sound[i * BLOCK:(i + 1) * BLOCK], 2)
        if i == pause:
            asked[0] = time.monotonic()
            ask()
        if here[0]:
            break
    sock.close()
    since = [t[0] - asked[0] if t[0] else None for t in (first, here)]
    return *since, asks[0]


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("clips")
    p.add_argument("--base", required=True)
    p.add_argument("--key-file", required=True)
    p.add_argument("--key-var")
    p.add_argument("--count", type=int, default=12)
    a = p.parse_args()
    key = key_of(a.key_file, a.key_var)
    base = a.base.rstrip("/").replace("https://", "wss://", 1)
    clips = sorted(glob.glob(os.path.join(a.clips, "*.wav")))[:a.count]
    host = urllib.parse.urlsplit(base)
    trips = []
    for _ in range(5):
        t = time.monotonic()
        socket.create_connection((host.hostname, host.port or 443), 10).close()
        trips.append(time.monotonic() - t)
    print(f"there and back {statistics.median(trips):.3f} s")
    for who, path in PATHS.items():
        got = [one(base + path, key, c) for c in clips]
        here = sorted(g[1] for g in got if g[1] is not None)
        first = [g[0] for g in got if g[0] is not None]
        if not here:
            print(who, "never settled, of", len(got))
            continue
        print(f"{who}: {len(here)} of {len(got)} | first answer {statistics.median(first):.2f} | words settled: least "
              f"{here[0]:.2f} middle {statistics.median(here):.2f} nine in ten {here[int(len(here) * 0.9)]:.2f} | asked "
              f"more than once {sum(g[2] > 1 for g in got)}")


if __name__ == "__main__":
    main()
