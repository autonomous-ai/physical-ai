#!/usr/bin/env python3
"""At a pause `pai-hear` asks the reader for all words up to there, and only what it answers is told to the mind, some 0.3 to 0.4 s later. Before that the reader has sent words that may still change. Are they the right ones already? Then "are they done?" could be asked with them at once (#13392, 8260835759).

    RELAY_ENV=FILE python3 -B before_it_settles.py ask OUT.jsonl parakeet|nova FILE.wav ...      16 kHz, one channel, one sentence a file; to the reader at the speed it was spoken, two at a time
    python3 -B before_it_settles.py read OUT.jsonl ...                                           numbers alone, no word
    python3 -B before_it_settles.py --test

As the program does it: 0.2 s behind the last speech the reader is asked to settle what it has (`Finalize`), and the quiet goes on. The last speech is the file's last 10 ms above a twentieth of its loudest.
Of each file: did the words that stood there as it was asked, settled or not, say the same as the answer (letters alone, no commas, no capitals)? If not, did they before the answer came, and how long before it?
  sooner    the answer's time less the time from which the words stood as in the answer, but not before the pause was a pause
  nothing   others stood there as the pause was told: a question asked then would have been thrown away
Bars, set on 1 January before any run: of the files with words, others in at most one of five, and 0.2 s sooner or more in the middle of all of them, those with others counted as 0. Under 30 files, or a tenth unread: NOT COUNTED.
OUT.jsonl holds words and stays on the Mac it is made on."""
import json, os, re, statistics, sys, threading, time, urllib.parse, wave
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "brain-v3-bench"))
PATHS = {"parakeet": "/api/v1/ai/v1/ws/parakeet/audio/transcriptions", "nova": "/api/v1/ai/v1/ws/audio/transcriptions"}
RATE, BLOCK, PAUSE, PATIENCE = 16_000, 160, .2, 5.0
letters = lambda text: re.findall(r"[^\W_]+", (text or "").lower())


def spoken(pcm):
    """Where the last speech ends, in seconds."""
    samples = memoryview(pcm).cast("h")
    loud = [sum(one * one for one in samples[at:at + BLOCK]) ** .5 for at in range(0, len(samples) - BLOCK + 1, BLOCK)]
    most = max(loud, default=0)
    return (max((n for n, one in enumerate(loud) if one > most / 20), default=0) + 1) * BLOCK / RATE


def ask(socket, pcm, clock=time.monotonic, sleep=time.sleep):
    """What came, each with its time since the first sound: [at, words so far, whether it is the answer], and when it was asked."""
    done, settled, came = threading.Event(), [], []
    begins, asked = clock(), [None]

    def reads():
        while True:
            try:
                message = socket.receive()
            except (ConnectionError, OSError):
                return
            if message is None:
                return
            result = json.loads(message)
            if result.get("type") != "Results" or not result.get("channel", {}).get("alternatives"):
                continue
            text = (result["channel"]["alternatives"][0].get("transcript") or "").strip()
            if result.get("is_final") and text:
                settled.append(text)
            now = " ".join(settled if result.get("is_final") else [*settled, text])
            answer = bool(asked[0] is not None and result.get("from_finalize"))
            came.append((round(clock() - begins, 3), now, answer))
            if answer:
                return done.set()

    threading.Thread(target=reads, daemon=True).start()
    pause, sent = spoken(pcm) + PAUSE, 0
    while not done.is_set() and sent * BLOCK / RATE < pause + PATIENCE:
        block = pcm[sent * 2 * BLOCK:(sent + 1) * 2 * BLOCK]
        socket.send(block + bytes(2 * BLOCK - len(block)), 2)
        sent += 1
        if asked[0] is None and sent * BLOCK / RATE >= pause:
            asked[0] = round(clock() - begins, 3)
            socket.send(b'{"type":"Finalize"}', 1)
        sleep(max(0, begins + sent * BLOCK / RATE - clock()))
    socket.close()
    return {"asked": asked[0], "came": came, "answered": done.is_set()}


def one(row):
    """Its answer's delay, whether the words stood there as it was asked, and how much sooner they did."""
    if not row.get("answered"):
        return None
    at, words, _ = row["came"][-1]
    if not letters(words):
        return "no words"
    before = [(when, text) for when, text, answer in row["came"] if not answer]
    then = next((text for when, text in reversed(before) if when <= row["asked"]), "")
    since = at
    for when, text in reversed(before):
        if letters(text) != letters(words):
            break
        since = when
    return {"delay": at - row["asked"], "same": letters(then) == letters(words), "none": not letters(then), "sooner": at - max(since, row["asked"])}


def report(rows, out=print):
    some = [one(row) for row in rows]
    unread, empty, some = some.count(None), some.count("no words"), [row for row in some if isinstance(row, dict)]
    if len(some) < 30 or unread * 10 > len(rows):
        return out(f"{len(some)} with words, {unread} of {len(rows)} unread: NOT COUNTED")
    middle = lambda values: statistics.median(values)
    ninth = lambda values: sorted(values)[int(.9 * len(values))]
    same, none = sum(row["same"] for row in some), sum(row["none"] for row in some)
    others = len(some) - same - none
    out(f"{len(some)} with words, {empty} without, {unread} unread. From the ask to the answer: middle {middle([row['delay'] for row in some]):.2f} s, nine in ten {ninth([row['delay'] for row in some]):.2f}")
    out(f"as the pause was told: the same words {same}, others {others}, none yet {none}; the same before the answer came: {sum(row['sooner'] > 0 for row in some)}")
    out(f"sooner: middle {middle([row['sooner'] for row in some]):.2f} s, nine in ten {ninth([row['sooner'] for row in some]):.2f}; where they were the same at once {middle([row['sooner'] for row in some if row['same']] or [0]):.2f}")
    held = others * 5 <= len(some) and middle([row["sooner"] for row in some]) >= .2
    out(f"**{'HELD' if held else 'MISSED'}:** others in {others} of {len(some)}, one in five allowed; {middle([row['sooner'] for row in some]):.2f} s sooner in the middle, 0.20 wanted")


def asks(out, who, files):
    import stt_arm_deepgram as arm
    key = os.environ["RELAY_ENV"]
    query = [pair for pair in arm.QUERY if pair[0] not in ("language", "keyterm")] + [("language", "en"), ("keyterm", "Lamp"), ("keyterm", "Hey Lamp")]
    base = arm.read_key(key, "LAMP_SENSOR_RELAY_BASE").rstrip("/").replace("https://", "wss://", 1)
    headers = {"Authorization": "Token " + arm.read_key(key, "LAMP_SENSOR_RELAY_KEY")}

    def run(path):
        with wave.open(path) as file:
            if (file.getframerate(), file.getnchannels(), file.getsampwidth()) != (RATE, 1, 2):
                sys.exit(f"{os.path.basename(path)}: 16 kHz, one channel, 16 bits, please")
            pcm = file.readframes(file.getnframes())
        try:
            return {"file": os.path.basename(path), **ask(arm.Socket(base + PATHS[who] + "?" + urllib.parse.urlencode(query, quote_via=urllib.parse.quote), headers), pcm)}
        except (ConnectionError, OSError) as error:
            return {"file": os.path.basename(path), "answered": False, "why": type(error).__name__}

    with ThreadPoolExecutor(2) as pool, open(out, "w") as file:
        for row in pool.map(run, files):
            file.write(json.dumps(row) + "\n")
    print(f"{len(files)} files asked")


class Fake:
    """A reader that is `behind` seconds behind the sound, whose last word changes as it settles where `changes`."""

    def __init__(self, behind, changes):
        self.sent, self.asked, self.over = 0, None, False
        self.behind, self.changes, self.told = behind, changes, 0

    def send(self, payload, opcode):
        if opcode == 1:
            self.asked = self.sent
        self.sent += opcode == 2

    def close(self):
        self.over = True

    def receive(self):
        result = lambda text, final, answer=False: json.dumps({"type": "Results", "is_final": final, "from_finalize": answer, "channel": {"alternatives": [{"transcript": text}]}})
        while not self.over:
            time.sleep(.001)
            if not self.told and self.sent * .01 > .5 + self.behind:
                self.told = 1
                return result("turn the lamb" if self.changes else "turn the lamp", False)
            if self.asked and (self.sent - self.asked) * .01 > .3:
                return result("Turn the lamp.", True, True)
        raise ConnectionError


def test():
    pcm = b"".join(int(8_000 if n % 2 else -8_000).to_bytes(2, "little", signed=True) for n in range(8_000)) + bytes(3_200)
    assert spoken(pcm) == .5
    rows = [ask(Fake(behind, changes), pcm) for behind, changes in ((.05, False), (.35, False), (.05, True))]
    first, late, other = map(one, rows)
    assert first["same"] and .25 < first["sooner"] < .45 and abs(first["sooner"] - first["delay"]) < .01, first
    assert not late["same"] and late["none"] and .05 < late["sooner"] < .25, late
    assert not other["same"] and not other["none"] and other["sooner"] == 0, other
    row = lambda sooner, text="a b": {"asked": 1.0, "answered": True, "came": [[1.4 - sooner, text, False], [1.4, "A, b.", True]]}
    for some, wanted in (([row(.4)] * 32 + [row(.4, "a c")] * 8, "**HELD"), ([row(.4)] * 30 + [row(.4, "a c")] * 10, "**MISSED"), ([row(.1)] * 40, "**MISSED"), ([row(.4)] * 20, "20 with words"), ([row(.4)] * 40 + [{"answered": False}] * 6, "40 with words")):
        told = []
        report(some, told.append)
        assert told[-1].startswith(wanted), (wanted, told)
    print("all as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) > 4 and sys.argv[1] == "ask" and sys.argv[3] in PATHS:
        asks(sys.argv[2], sys.argv[3], sys.argv[4:])
    elif len(sys.argv) > 2 and sys.argv[1] == "read":
        report([json.loads(row) for path in sys.argv[2:] for row in open(path)])
    else:
        sys.exit(__doc__)
