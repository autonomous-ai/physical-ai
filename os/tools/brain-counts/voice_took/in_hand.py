#!/usr/bin/env python3
"""How much of a sentence's sound has to be in hand before it may begin, so that no hole comes? Today it is 350 ms, always (`way.rs`, LEAD).

    BASE=https://… KEY=… VOICE=<voice id> [NEAR=yes] [MODEL=eleven_v4_turbo] python3 -B -I in_hand.py

As `from_a_mac.py` asks, on a kept connection, one after the other: 90 first pieces as the lamp gives them, short sentences and four words of a
longer one, all invented, some 1,700 letters, some two minutes. NEAR=yes: at the door the lamp really asks. No sound is kept, only when each piece
of it came. Two in a row that fail end it, a refusal at once.

Of each: `waits`, from its first sound until 350 ms are here (or all of it, if it is shorter), and `needs`, the least in hand with which it would
have played through. Then what each way to begin costs and breaks: a fixed lead, and one learned, as much as any of the sentences before it needed.

The bars, written before any run. Worth building only if `waits` is 100 ms or more in the middle. Built is the learned one, if it breaks at most
1 in 50 and begins 80 ms sooner in the middle. A Mac's way there is not the lamp's: if it is built, the lamp's own holes decide."""
import http.client, importlib.util, json, os, ssl, socket, time

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("mac", os.path.join(HERE, "from_a_mac.py"))
M = importlib.util.module_from_spec(spec)
spec.loader.exec_module(M)
LEAD_MS = 350
FOUR = ["It is warm and", "I think the cat", "You asked me about", "There are three of", "The train leaves at", "My light is a", "She said that the", "When you were out", "Let me tell you",
        "In the old town", "Nobody has seen the", "Two of them are", "I can see your", "Tomorrow it will be", "That was the best", "The soup needs a", "We could look for", "Your friend was here",
        "The blue one is", "I'd rather have a", "One of the birds", "If you like we", "Behind the lamp is", "Last night I was", "The answer is a", "Some people say that", "It takes about ten",
        "He plays the piano", "There was a small", "Every morning the sun"]
WORDS = [line for three in zip(M.LINES[:30], FOUR, M.LINES[30:60]) for line in three]


class Way(M.Way):
    def ask(self, words):
        """When each piece of its sound came, in ms from the request, and how much of the sound was here with it, in ms."""
        if self.line is None:
            self.line = http.client.HTTPSConnection(self.url.netloc, timeout=20, context=ssl.create_default_context())
            self.line.connect()
            self.line.sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        path = f"{self.url.path}/text-to-speech/{os.environ['VOICE']}/stream?output_format=pcm_{M.RATE}"
        body = json.dumps({"text": words, "model_id": os.environ.get("MODEL", "eleven_v4_turbo"), "voice_settings": {"speed": 1.0}}).encode()
        came, here, began = [], 0, time.monotonic()
        try:
            self.line.request("POST", path, body, {"content-type": "application/json", "xi-api-key": os.environ["KEY"], "User-Agent": "brain-counts/1.0"})
            reply = self.line.getresponse()
            while some := reply.read1(65536):
                here += len(some)
                came.append(((time.monotonic() - began) * 1000, here / 2 / M.RATE * 1000))
        except (OSError, http.client.HTTPException):
            self.line.close()
            self.line = None
            raise
        if reply.will_close:
            self.line.close()
            self.line = None
        return reply.status, came


def waits(came, lead=LEAD_MS):
    """From the first sound until `lead` of it is here, or all."""
    return next((at for at, here in came if here >= lead), came[-1][0]) - came[0][0]


def needs(came):
    """The least in hand with which it plays through: what is heard may never overtake what is here."""
    for begins in range(len(came)):
        if all(at - came[begins][0] <= before for (at, _), (_, before) in zip(came[begins + 1:], came[begins:])):
            return came[begins][1] if begins else 0
    return came[-1][1]


def breaks(came, lead):
    start = came[0][0] + waits(came, lead)
    return any(at > start and at - start > before + 1 for (_, before), (at, _) in zip(came, came[1:]))


def told(rows):
    middle = lambda values, of=0.5: sorted(values)[min(int(len(values) * of), len(values) - 1)]
    print(f"{len(rows)} first pieces: first sound after {middle([came[0][0] for came in rows]):.0f} ms in the middle, {middle([len(came) for came in rows])} pieces each, {middle([came[-1][1] for came in rows]):.0f} ms of sound")
    print(f"from there until {LEAD_MS} ms are in hand: the middle {middle([waits(came) for came in rows]):.0f} ms, nine in ten {middle([waits(came) for came in rows], 0.9):.0f}. In its first piece there are {middle([came[0][1] for came in rows]):.0f} ms")
    print(f"needed in hand: none {sum(needs(came) == 0 for came in rows)} of {len(rows)}, nine in ten {middle([needs(came) for came in rows], 0.9):.0f} ms, the most {max(needs(came) for came in rows):.0f}")
    print("\n| in hand before it begins | begins sooner, middle ms | nine in ten | a hole in |\n|---|---:|---:|---:|")
    for lead in (0, 100, 200, 350):
        sooner = [waits(came) - waits(came, lead) for came in rows]
        print(f"| {lead} ms | {middle(sooner):.0f} | {middle(sooner, 0.9):.0f} | {sum(breaks(came, lead) for came in rows)} of {len(rows)} |")
    learned, sooner, holes = LEAD_MS, [], 0
    for at, came in enumerate(rows):
        if at:
            learned = max(needs(before) for before in rows[:at])
        sooner.append(waits(came) - waits(came, learned))
        holes += breaks(came, learned)
    print(f"| learned | {middle(sooner):.0f} | {middle(sooner, 0.9):.0f} | {holes} of {len(rows)} |")


def main():
    base = M.nearer() if os.environ.get("NEAR") == "yes" else os.environ["BASE"]
    if base is None:
        raise SystemExit("The relay names no nearer server for the voice here: nothing asked.")
    way, rows, failed = Way(base), [], 0
    for words in WORDS:
        time.sleep(0.5)
        try:
            status, came = way.ask(words)
        except (OSError, http.client.HTTPException) as error:
            failed += 1
            print("no answer:", type(error).__name__, flush=True)
            if failed == 2:
                print("**Two in a row had no answer.**")
                break
            continue
        if status != 200:
            print(f"**Refused ({status}).**")
            break
        failed = 0
        if came:
            rows.append(came)
    if rows:
        told(rows)
    print(f"\nUsed: {len(rows)} sentences, {sum(map(len, WORDS[:len(rows)]))} letters.")


if __name__ == "__main__":
    main()
