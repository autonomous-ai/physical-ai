#!/usr/bin/env python3
"""Can live speech to text tell the caller's words from the room's? (#12831, Hearing)

A made voice calls the lamp in the middle of public meeting talk, which goes on after it. Each
clip is streamed in real time to Deepgram twice: as the lamp asks today, and with
`diarize_model=latest`. Numbers only are written. Give it public sound only.

    whose_words.py make MEETING.wav OUT [--clips 24]      the clips; nothing is sent
    DEEPGRAM_API_KEY=... whose_words.py run OUT           streams them, 6 at a time
    whose_words.py table OUT                              the table
    whose_words.py selftest                               no network
"""
import argparse, base64, concurrent.futures as cf, json, os, pathlib, random, re, socket, ssl
import statistics as st, struct, subprocess, sys, tempfile, threading, time, wave
import numpy as np

RATE, FRAME = 16_000, 1_600  # 100 ms a frame
VOICES = ["Daniel", "Karen", "Moira", "Rishi", "Samantha"]
ASKS = ["Hey Lamp, what time is it in Tokyo right now?", "Hey Lamp, set a timer for ten minutes.",
        "Hey Lamp, what is the weather like tomorrow?", "Hey Lamp, how far away is the moon?",
        "Hey Lamp, tell me a short story about a fox.", "Hey Lamp, turn the light a little warmer."]
BEFORE_S, AFTER_S, OVER_DB = 6, 10, (0, 6, 12)
QUERY = ("model=nova-3-general&encoding=linear16&sample_rate=16000&channels=1&language=en"
         "&smart_format=true&interim_results=true&endpointing=300&vad_events=true&keyterm=Lamp")

def read(path):
    with wave.open(str(path)) as w:
        assert (w.getframerate(), w.getnchannels(), w.getsampwidth()) == (RATE, 1, 2), "16 kHz mono 16-bit"
        return np.frombuffer(w.readframes(w.getnframes()), "<i2").astype(np.float64)

def write(path, x):
    with wave.open(str(path), "w") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(RATE)
        w.writeframes(np.clip(x, -32768, 32767).astype("<i2").tobytes())

def loud(x):
    """RMS of its loudest half of 100 ms pieces, so pauses don't count."""
    n = len(x) // FRAME
    r = np.sort(np.sqrt((x[:n * FRAME].reshape(n, FRAME) ** 2).mean(1)))[n // 2:]
    return float(np.sqrt((r ** 2).mean())) or 1.0

def spoken(voice, text):
    """A made voice, to a file only."""
    with tempfile.TemporaryDirectory() as d:
        out = pathlib.Path(d) / "a.wav"
        subprocess.run(["say", "-v", voice, "-o", str(out), "--data-format=LEI16@16000", text], check=True)
        x = read(out)
    on = np.flatnonzero(np.abs(x) > 200)
    return x[on[0]:on[-1] + 1]

def make(meeting, out, clips):
    room, out, rng = read(meeting), pathlib.Path(out), random.Random(1)
    out.mkdir(parents=True, exist_ok=True)
    rows = []
    for i in range(clips):
        voice, ask, over = VOICES[i % len(VOICES)], ASKS[i % len(ASKS)], OVER_DB[i % len(OVER_DB)]
        call = spoken(voice, ask)
        size = BEFORE_S * RATE + len(call) + AFTER_S * RATE
        for _ in range(200):  # a stretch with talk on both sides of the call
            at = rng.randrange(len(room) - size)
            part = room[at:at + size].copy()
            end = BEFORE_S * RATE + len(call)
            if min(loud(part[:BEFORE_S * RATE]), loud(part[end:end + 3 * RATE])) > 0.5 * loud(room):
                break
        part *= 1500 / loud(part)
        call *= 1500 * 10 ** (over / 20) / loud(call)
        part[BEFORE_S * RATE:end] += call
        write(out / f"{i:03}.wav", part)
        rows.append(dict(clip=i, voice=voice, over_db=over, ask=ask, from_s=BEFORE_S, to_s=end / RATE))
    (out / "clips.json").write_text(json.dumps(rows, indent=1))
    print(f"{clips} clips in {out}; {sum(BEFORE_S + AFTER_S + r['to_s'] - r['from_s'] for r in rows) / 60:.1f} min of sound")

class Socket:
    """As much of a websocket as this needs."""
    def __init__(self, host, path, key):
        raw = socket.create_connection((host, 443), 10)
        self.s = ssl.create_default_context().wrap_socket(raw, server_hostname=host)
        self.s.sendall((f"GET {path} HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
                        f"Sec-WebSocket-Key: {base64.b64encode(os.urandom(16)).decode()}\r\n"
                        f"Sec-WebSocket-Version: 13\r\nAuthorization: Token {key}\r\n\r\n").encode())
        self.f = self.s.makefile("rb")
        status = self.f.readline().decode()
        while self.f.readline().strip():
            pass
        if " 101 " not in status:
            raise RuntimeError(status.strip())
        self.s.settimeout(30)
        self.lock = threading.Lock()

    def send(self, op, data):
        mask, n = os.urandom(4), len(data)
        head = bytes([0x80 | op]) + (bytes([0x80 | n]) if n < 126 else bytes([0xFE]) + struct.pack(">H", n))
        body = np.frombuffer(data, "u1") ^ np.resize(np.frombuffer(mask, "u1"), n)
        with self.lock:
            self.s.sendall(head + mask + body.tobytes())

    def get(self):
        """The next text, or None once it is over."""
        text = b""
        while True:
            head = self.f.read(2)
            if len(head) < 2:
                return None
            n = head[1] & 127
            if n > 125:
                n = int.from_bytes(self.f.read(2 if n == 126 else 8), "big")
            data, op = self.f.read(n), head[0] & 15
            if op == 8:
                return None
            if op == 9:
                self.send(10, data)
            elif op in (0, 1):
                text += data
                if head[0] & 0x80:
                    return text.decode()

def stream(path, key, who):
    """The words of the finals, and when each result came after the sound it is about was sent."""
    x = read(path).astype("<i2")
    sock = Socket("api.deepgram.com", "/v1/listen?" + QUERY + ("&diarize_model=latest" if who else ""), key)
    began = time.monotonic()
    def feed():
        for n in range(0, len(x), FRAME):
            time.sleep(max(0, began + (n + FRAME) / RATE - time.monotonic()))
            sock.send(2, x[n:n + FRAME].tobytes())
        sock.send(1, b'{"type":"CloseStream"}')
    feeder = threading.Thread(target=feed, daemon=True); feeder.start()
    words, late = [], []
    while (text := sock.get()) is not None:
        said = json.loads(text)
        if said.get("type") != "Results":
            continue
        best = said["channel"]["alternatives"][0]
        if best["transcript"]:
            late.append(time.monotonic() - began - said["start"] - said["duration"])
            if said["is_final"]:
                words += [(w["word"], w["start"], w["end"], w.get("speaker")) for w in best["words"]]
    return words, late

def plain(text):
    return re.sub(r"[^a-z0-9 ]", "", text.lower()).split()

def judge(row, words):
    """How well the speakers' numbers part the caller from the room."""
    ask = set(plain(row["ask"]))
    during = [w for w in words if w[1] < row["to_s"] and w[2] > row["from_s"]]
    theirs = [w for w in during if set(plain(w[0])) & ask]
    after = [w for w in words if w[1] >= row["to_s"]]
    before = [w for w in words if w[2] <= row["from_s"]]
    if not theirs or theirs[0][3] is None:
        return dict(heard=len(theirs), of=len(plain(row["ask"])))
    numbers = [w[3] for w in theirs]
    caller = max(set(numbers), key=numbers.count)
    others = before + after
    return dict(heard=len(theirs), of=len(plain(row["ask"])), one=numbers.count(caller) / len(numbers),
                others=len(others), taken=sum(w[3] == caller for w in others),
                after=len(after), after_taken=sum(w[3] == caller for w in after),
                # With no other's word taken for theirs, the caller is known to have finished.
                known_done=bool(after) and all(w[3] != caller for w in after))

def run(out):
    out, key = pathlib.Path(out), os.environ["DEEPGRAM_API_KEY"]
    rows = json.loads((out / "clips.json").read_text())
    def one(job):
        row, who = job
        try:
            words, late = stream(out / f"{row['clip']:03}.wav", key, who)
        except (OSError, RuntimeError) as error:
            return dict(row, who=who, error=type(error).__name__ + ": " + str(error)[:80])
        return dict(row, who=who, late_ms=round(1000 * st.median(late)) if late else None, **judge(row, words))
    with cf.ThreadPoolExecutor(6) as pool:
        done = list(pool.map(one, [(row, who) for row in rows for who in (False, True)]))
    (out / "results.json").write_text(json.dumps(done, indent=1))
    table(out)

def table(out):
    done = json.loads((pathlib.Path(out) / "results.json").read_text())
    failed = [r for r in done if "error" in r]
    print(f"{len(done)} streams, {len(failed)} failed", *{r["error"] for r in failed})
    for who in (False, True):
        late = [r["late_ms"] for r in done if r["who"] == who and r.get("late_ms") is not None]
        if late:
            print(f"numbered: {who}; a result comes {st.median(late):.0f} ms after its sound (median of {len(late)} clips)")
    print("| Caller over the room | Clips | Caller's words heard | with one number | others' words given that number | caller known to be done |")
    print("|---|---:|---:|---:|---:|---:|")
    for over in (*OVER_DB, None):
        rows = [r for r in done if r["who"] and "error" not in r and over in (None, r["over_db"])]
        told = [r for r in rows if "one" in r]
        if not told:
            continue
        others = sum(r["others"] for r in told)
        print(f"| {'all' if over is None else f'{over} dB'} | {len(rows)} | {sum(r['heard'] for r in rows)} of {sum(r['of'] for r in rows)} "
              f"| {100 * st.mean(r['one'] for r in told):.0f}% | {sum(r['taken'] for r in told)} of {others} "
              f"| {sum(r['known_done'] for r in told)} of {sum(r['after'] > 0 for r in told)} |")

def selftest():
    row = dict(ask="Hey Lamp, what time is it?", from_s=6, to_s=8)
    words = [("so", 1, 2, 0), ("Hey", 6, 6.2, 1), ("Lamp,", 6.2, 6.5, 1), ("budget", 6.5, 7, 0),
             ("time", 7, 7.5, 0), ("then", 9, 9.5, 0), ("we", 9.5, 10, 1)]
    got = judge(row, words)
    assert (got["heard"], got["of"], got["others"], got["taken"]) == (3, 6, 3, 1), got
    assert abs(got["one"] - 2 / 3) < 1e-9 and not got["known_done"]
    assert judge(row, words[:6])["known_done"]
    assert "one" not in judge(row, [(*w[:3], None) for w in words])
    print("selftest: ok")

if __name__ == "__main__":
    p = argparse.ArgumentParser(); p.add_argument("do"); p.add_argument("paths", nargs="*"); p.add_argument("--clips", type=int, default=24)
    a = p.parse_args()
    {"make": lambda: make(*a.paths, a.clips), "run": lambda: run(*a.paths), "table": lambda: table(*a.paths), "selftest": selftest}[a.do]()
