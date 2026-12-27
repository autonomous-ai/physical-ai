#!/usr/bin/env python3
"""The voice begins a second late, one short sentence in ten on the lamp (28 Dec). Does it do so for a Mac too?

    BASE=https://… KEY=… VOICE=<voice id> [MODEL=eleven_v4_turbo] python3 -B -I from_a_mac.py

BASE ends before `/text-to-speech` (the relay's own is `…/ai/v1/elevenlabs`).

**The lamp doesn't ask there:** the relay names it a nearer server for the voice (`relay/near`, contract 0.309), and all of its
1,961 sentences went to that one. So with `NEAR=yes` each sentence is asked at both doors, in turns which is first, on a kept
connection each: 240 requests, some 5,500 letters, some ten minutes. Where the nearer one is, isn't printed. 120 short sentences, all invented, one at a time on one kept connection, as `pai-speak`
asks for them (`service.rs`); some 2,700 letters. Every sixth waits 16 s first, the others 1 s: after a break the lamp's were
late twice as often. No sound is kept. Some eight minutes. Two in a row that fail end it, a refusal at once.

How it is read, written down before any run; with `NEAR` it goes for the nearer door, and the relay's own must have 2 or fewer. On the lamp some one in ten of such sentences is late (from 900 ms):
  6 and more late of 120    it is behind us both: the relay, or the voice's maker
  2 and fewer               it is the lamp's own way to that door: its Wi-Fi, its connections
  between                   this count can't say
Headers of the answer that tell a time are printed for the late ones beside the middle of the others, if there are any."""
import collections, http.client, json, os, re, socket, ssl, time, urllib.parse, urllib.request

RATE, LATE_MS, BREAK_S = 24000, 900, 16
BEGIN = ["Sure.", "Yes, I do.", "Good morning.", "Let me see.", "Of course.", "Oh, a boat.", "It's Monday.", "Not yet.", "I like that.", "Here I am."]
END = ["What a day.", "It rains.", "Look at that.", "Take your time.", "Nearly there.", "I'm listening.", "That's a lot.", "Shall we?", "Quite so.", "Tell me more.",
       "Well done.", "One moment."]
LINES = [f"{a} {b}" for b in END for a in BEGIN]


def header_times(reply):
    """What the answer itself says it took: only the numbers of headers that are named for a time."""
    told = {}
    for name, value in reply.getheaders():
        if re.search(r"tim(e|ing)|latency|duration", name, re.I):
            for part in value.split(","):
                number = re.search(r"dur=([\d.]+)|^\s*([\d.]+)\s*(?:ms)?\s*$", part)
                if number:
                    told[f"{name.lower()} {part.split(';')[0].strip() if 'dur=' in part else ''}".strip()] = float(number[1] or number[2])
    return told


def nearer():
    """The voice's nearer server, asked for as `pai-cloud` does (`relay_near.rs`). None if the relay names none."""
    base = os.environ["BASE"].rstrip("/").removesuffix("/elevenlabs")
    ask = urllib.request.Request(os.environ.get("ROUTES", f"{base}/relay/routes"),
                                 headers={"authorization": f"Bearer {os.environ['KEY']}", "User-Agent": "brain-counts/1.0"})
    with urllib.request.urlopen(ask, timeout=20) as reply:
        url = (json.load(reply).get("data") or {}).get("speech")
    # The key goes there: only over TLS.
    if not (isinstance(url, str) and url.startswith("https://")):
        return None
    # As `service.rs` has it: the maker's own path on a relay.
    return f"{url.rstrip('/')}/elevenlabs"


class Way:
    def __init__(self, base):
        self.url = urllib.parse.urlsplit(base.rstrip("/"))
        self.line = None

    def ask(self, words):
        opened = self.line is None
        if opened:
            self.line = http.client.HTTPSConnection(self.url.netloc, timeout=20, context=ssl.create_default_context())
            self.line.connect()
            self.line.sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        path = f"{self.url.path}/text-to-speech/{os.environ['VOICE']}/stream?output_format=pcm_{RATE}"
        body = json.dumps({"text": words, "model_id": os.environ.get("MODEL", "eleven_v4_turbo"), "voice_settings": {"speed": 1.0}}).encode()
        began = time.monotonic()
        try:
            self.line.request("POST", path, body, {"content-type": "application/json", "xi-api-key": os.environ["KEY"], "User-Agent": "brain-counts/1.0"})
            reply = self.line.getresponse()
            answered = time.monotonic()
            got = len(reply.read())
        except (OSError, http.client.HTTPException):
            self.line.close()
            self.line = None
            raise
        whole = time.monotonic()
        if reply.will_close:
            self.line.close()
            self.line = None
        ms = lambda a, b: round((b - a) * 1000)
        return reply.status, {"answered": ms(began, answered), "whole": ms(answered, whole), "bytes": got, "opened": opened, "says": header_times(reply)}


def middle(values):
    values = sorted(values)
    return values[len(values) // 2] if values else None


def told(rows):
    rested = [row for row in rows if row["rested"]]
    late = [row for row in rows if row["answered"] >= LATE_MS]
    print(f"{len(rows)} sentences: answered after {middle([row['answered'] for row in rows])} ms in the middle, late (from {LATE_MS} ms) {len(late)}")
    print(f"  after {BREAK_S} s of quiet: late {sum(row in late for row in rested)} of {len(rested)}; the others {sum(row not in rested for row in late)} of {len(rows) - len(rested)}")
    print("  connections opened:", sum(row["opened"] for row in rows))
    print("  by 100 ms:", dict(sorted(collections.Counter(row["answered"] // 100 * 100 for row in rows).items())))
    usual = [row for row in rows if row not in late]
    for row in late:
        print(f"  late: {row['answered']} ms, all of it {row['whole']} ms after that{', after a break' if row['rested'] else ''}", row["says"] or "")
    for name in sorted({name for row in usual for name in row["says"]}):
        print(f"  the others say {name}: {middle([row['says'][name] for row in usual if name in row['says']])}")


def main(ways):
    rows, failed = {name: [] for name in ways}, 0
    for at, words in enumerate(LINES):
        rested = at % 6 == 5
        time.sleep(BREAK_S if rested else 1)
        for name in (list(ways) if at % 2 else reversed(list(ways))):
            try:
                status, row = ways[name].ask(words)
            except (OSError, http.client.HTTPException) as error:
                failed += 1
                print(f"no answer, {name}:", type(error).__name__, flush=True)
                if failed == 2:
                    print("**Two in a row had no answer.**")
                    return rows
                continue
            if status != 200:
                print(f"**Refused, {name} ({status}).**")
                return rows
            failed = 0
            rows[name].append(row | {"rested": rested})
    return rows


if __name__ == "__main__":
    doors = {"the relay's own door": Way(os.environ["BASE"])}
    if os.environ.get("NEAR") == "yes":
        near = nearer()
        if near is None:
            raise SystemExit("The relay names no nearer server for the voice here: nothing asked.")
        doors["the nearer door"] = Way(near)
    counted = main(doors)
    for door, asked in counted.items():
        if asked:
            print(f"\n**{door}**")
            told(asked)
    print(f"\nUsed: {sum(map(len, counted.values()))} sentences, {sum(len(LINES[at]) for asked in counted.values() for at in range(len(asked)))} letters.")
