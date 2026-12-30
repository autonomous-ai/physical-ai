#!/usr/bin/env python3
"""Spoken into the lamp's answer, the first words are lost. Would reading from more sound before the line bring them back?

    python3 -B -I first_words.py CLIPS.tsv [--reader HOST:PORT]     prints counts, lengths and loudness only, no word
    python3 -B -I first_words.py --test

CLIPS.tsv, a clip a line, tab between: name, the bus record (`pai-bus record`: it holds mic2/over_voice and hearing/line), what the person
said, what the lamp was saying, and if the record has more than one line, the line's id. The record and the words stay where they are.
Each clip's line is read twice by the reader's live socket, from mic2/over_voice: from 0.3 s before the line began and from 2 s before,
both to 0.5 s after its last speech. Counted: the person's words that came back (in their order), in the first half of them and in the rest,
the name "lamp" on its own, and words of the lamp's own sentence that came in.
Without --reader nothing is sent anywhere: only each cut's length, and how loud the sound is that the longer cut has and the shorter
hasn't, over the record's quiet, is printed. That says whether anything is there to be read, not that it is speech: the lamp's own voice
is in this sound too.
Bar (Hear 2, 8232559998, 3): six of the ten lost words back."""
import argparse, base64, gzip, json, math, os, re, socket, struct, sys

RATE, BEFORE, AFTER = 16_000, (0.3, 2.0), 0.5


ONES = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split()
TENS = "twenty thirty forty fifty sixty seventy eighty ninety".split()
NUMBERS = {word: str(n) for n, word in enumerate(ONES)}
NUMBERS.update({ten: str(20 + 10 * n) for n, ten in enumerate(TENS)})
NUMBERS.update({f"{ten} {ONES[m]}": str(20 + 10 * n + m) for n, ten in enumerate(TENS) for m in range(1, 10)})


def words(text):
    """Lower case, and a number under 100 as digits: a reader writes "20" where the person's line has "twenty"."""
    said = re.sub(r"(?<=[a-z])-(?=[a-z])", " ", (text or "").lower())
    said = re.sub(rf"\b({'|'.join(sorted(NUMBERS, key=len, reverse=True))})\b", lambda one: NUMBERS[one[0]], said)
    return re.findall(r"[^\W_]+(?:'[^\W_]+)?", said)


def record(path):
    """(sound of mic2/over_voice as (end_us, bytes), lines by id as (start_us, last speech us))."""
    sound, lines = [], {}
    with (gzip.open(path, "rt", errors="replace") if path.endswith(".gz") else open(path, errors="replace")) as file:
        for text in file:
            if "mic2/over_voice" not in text[:600] and "hearing/line" not in text[:600]:
                continue
            try:
                one = json.loads(text)
                head, payload = one["header"], base64.b64decode(one["payload_b64"])
                if head["topic"] == "mic2/over_voice":
                    sound.append((head["at_us"], payload.split(b"\n", 1)[1]))
                elif head["topic"] == "hearing/line":
                    body = json.loads(payload)
                    start = body["start_us"]
                    last = max(body.get("until_us") or 0, start + ((body.get("sound") or {}).get("for_ms") or 0) * 1000)
                    lines[body["line"]] = (start, max(last, lines.get(body["line"], (0, 0))[1]))
            except (ValueError, KeyError, TypeError, IndexError):
                continue
    return sorted(sound), lines


def cut(sound, from_us, until_us):
    """The samples heard between the two; a block's time is its last sample's."""
    out = bytearray()
    for end_us, pcm in sound:
        start_us = end_us - len(pcm) // 2 * 1_000_000 // RATE
        first = max(0, (from_us - start_us) * RATE // 1_000_000)
        last = min(len(pcm) // 2, max(0, (until_us - start_us) * RATE // 1_000_000))
        out += pcm[first * 2:last * 2]
    return bytes(out)


def read(reader, pcm):
    host, port = reader.rsplit(":", 1)
    with socket.create_connection((host, int(port)), 60) as line, line.makefile("rb") as back:
        key = base64.b64encode(os.urandom(16)).decode()
        line.sendall((f"GET /ws/audio/transcriptions?encoding=linear16&sample_rate={RATE}&channels=1&endpointing=300 HTTP/1.1\r\nHost: x\r\n"
                      f"Upgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n").encode())
        assert b"101" in back.readline(), "the reader didn't take the socket"
        while back.readline() not in (b"\r\n", b""):
            pass

        def frame(op, data):
            size = bytes([0x80 | len(data)]) if len(data) < 126 else bytes([0x80 | 126]) + struct.pack("!H", len(data))
            line.sendall(bytes([0x80 | op]) + size + b"\0\0\0\0" + data)

        for at in range(0, len(pcm), 3200):
            frame(2, pcm[at:at + 3200])
        frame(1, b'{"type":"CloseStream"}')
        said = []
        while len(head := back.read(2)) == 2:
            op, size = head[0] & 15, head[1] & 127
            if size > 125:
                size = struct.unpack("!H" if size == 126 else "!Q", back.read(2 if size == 126 else 8))[0]
            data = back.read(size)
            if op == 8:
                break
            if op == 1:
                one = json.loads(data)
                if one.get("type") == "Results" and one.get("is_final"):
                    said.append(one["channel"]["alternatives"][0]["transcript"])
    return " ".join(said)


def levels(pcm):
    """The loudness of each 20 ms of it, in dB."""
    samples = struct.unpack(f"<{len(pcm) // 2}h", pcm)
    return [10 * math.log10(sum(v * v for v in samples[at:at + 320]) / 320 + 1) for at in range(0, len(samples) - 319, 320)]


def there(rows, out=print):
    """No reader: what the longer cut has and the shorter hasn't."""
    out("| clip | cut from 0.3 s, s | cut from 2 s, s | the part before 0.3 s: s | its loudest 100 ms over quiet, dB | of it 10 dB and more over quiet, s | the line's loudest 100 ms over quiet, dB |\n|---|---:|---:|---:|---:|---:|---:|")
    for name, path, _, _, *which in rows:
        sound, lines = record(path)
        line = lines.get(which[0]) if which else min(lines.values(), default=None)
        if not line:
            out(f"| {name} | no line | | | | | |")
            continue
        short, long = (cut(sound, line[0] - int(before * 1e6), line[1] + int(AFTER * 1e6)) for before in BEFORE)
        early = levels(long[:len(long) - len(short)])
        all_of = sorted(levels(b"".join(pcm for _, pcm in sound)))
        if not early or not short:
            out(f"| {name} | {len(short) / 2 / RATE:.1f} | {len(long) / 2 / RATE:.1f} | no mic2/over_voice there | | | |")
            continue
        quiet = all_of[len(all_of) // 10]
        loudest = lambda dbs: max(sum(dbs[at:at + 5]) / len(dbs[at:at + 5]) for at in range(max(1, len(dbs) - 4))) - quiet
        out(f"| {name} | {len(short) / 2 / RATE:.1f} | {len(long) / 2 / RATE:.1f} | {len(early) * 0.02:.1f} | {loudest(early):.0f} | {sum(db >= quiet + 10 for db in early) * 0.02:.1f} | {loudest(levels(short)):.0f} |")


def counted(heard, person, lamp):
    """(first half back, of them, rest back, of them, name back or None, the lamp's words that came in)."""
    heard, person, lamp = words(heard), words(person), set(words(lamp))
    # The most words of the person's, in their order, that the reading has.
    most = [[0] * (len(heard) + 1) for _ in range(len(person) + 1)]
    for i in reversed(range(len(person))):
        for j in reversed(range(len(heard))):
            most[i][j] = most[i + 1][j + 1] + 1 if person[i] == heard[j] else max(most[i + 1][j], most[i][j + 1])
    back, theirs, i, j = [], set(), 0, 0
    while i < len(person) and j < len(heard):
        if person[i] == heard[j] and most[i][j] == most[i + 1][j + 1] + 1:
            back.append(i)
            theirs.add(j)
            i, j = i + 1, j + 1
        elif most[i + 1][j] >= most[i][j + 1]:
            i += 1
        else:
            j += 1
    half = len(person) // 2
    name = "lamp" in heard if "lamp" in person else None
    own = sum(word in lamp for n, word in enumerate(heard) if n not in theirs)
    return sum(n < half for n in back), half, sum(n >= half for n in back), len(person) - half, name, own


def run(rows, reader, reads=read, out=print):
    sums = {before: [0] * 7 for before in BEFORE}
    out("| clip | from | first half back | rest back | name | the lamp's words in |\n|---|---|---:|---:|---|---:|")
    for name, path, person, lamp, *which in rows:
        sound, lines = record(path)
        line = lines.get(which[0]) if which else min(lines.values(), default=None)
        if not line:
            out(f"| {name} | no line: more sound before it can't help | | | | |")
            continue
        for before in BEFORE:
            pcm = cut(sound, line[0] - int(before * 1e6), line[1] + int(AFTER * 1e6))
            if not pcm:
                out(f"| {name} | {before} s: no mic2/over_voice in the record there | | | | |")
                continue
            first, of, rest, of_rest, called, own = counted(reads(reader, pcm), person, lamp)
            short = round(max(0, before - (line[0] - (sound[0][0])) / 1e6), 1)
            out(f"| {name} | {before} s{f' ({short} s of it not in the record)' if short else ''} | {first} of {of} | {rest} of {of_rest} | {'' if called is None else 'back' if called else 'lost'} | {own} |")
            add = (first, of, rest, of_rest, int(bool(called)), int(called is not None), own)
            sums[before] = [a + b for a, b in zip(sums[before], add)]
    for before, (first, of, rest, of_rest, called, names, own) in sums.items():
        out(f"\nfrom {before} s before: first halves {first} of {of}, rest {rest} of {of_rest}, name {called} of {names}, the lamp's words in {own}")


def test():
    import tempfile
    message = lambda topic, at, payload: json.dumps({"header": {"topic": topic, "at_us": at}, "payload_b64": base64.b64encode(payload).decode()}) + "\n"
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "bus.jsonl")
        with open(path, "w") as file:
            for n in range(1, 251):  # 5 s, 20 ms a block; the first 2.5 s are the lamp alone
                file.write(message("mic2/over_voice", n * 20_000, b'{"x":1}\n' + (1 if n <= 125 else 2).to_bytes(2, "little") * 320))
            file.write(message("hearing/line", 3_900_000, json.dumps({"line": "a", "start_us": 3_000_000, "sound": {"for_ms": 800}}).encode()))
        sound, lines = record(path)
        assert lines == {"a": (3_000_000, 3_800_000)}
        assert len(cut(sound, 2_700_000, 4_300_000)) == 25_600 * 2 and len(cut(sound, 1_000_000, 4_300_000)) == 52_800 * 2
        heard = lambda _, pcm: "the weather is hey lamp stop now" if len(pcm) > 60_000 else "weather stop now"
        said = []
        run([("one", path, "Hey Lamp, stop now.", "The weather is fine.")], "", heard, said.append)
        assert "| one | 0.3 s | 0 of 2 | 2 of 2 | lost | 1 |" in said and "| one | 2.0 s | 2 of 2 | 2 of 2 | back | 3 |" in said, said
        assert not any("weather" in line for line in said)
        assert words("Twenty-one, twenty minutes; someone") == words("21, 20 minutes; someone") == ["21", "20", "minutes", "someone"]
        said = []
        there([("one", path, "Hey Lamp, stop now.", "The weather is fine.")], said.append)
        assert said[1].startswith("| one | 1.6 | 3.3 | 1.7 |") and "weather" not in said[1], said
    print("all as it should be")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("clips", nargs="?"), asks.add_argument("--reader"), asks.add_argument("--test", action="store_true")
    given = asks.parse_args()
    if given.test:
        return test()
    if not given.clips:
        asks.error("which clips?")
    with open(given.clips) as file:
        rows = [line.rstrip("\n").split("\t") for line in file if line.strip() and not line.startswith("#")]
    there(rows)
    if given.reader:
        print()
        run(rows, given.reader)


if __name__ == "__main__":
    main()
