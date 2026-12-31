#!/usr/bin/env python3
"""Hours in which nobody stood at the lamp: how many touches was it told of all the same?

    python3 -B -I nobody.py FILE... [--from HH:MM[:SS]] [--to HH:MM[:SS]]
    python3 -B -I nobody.py --test

FILE: a folder with `bus.jsonl` (or `.gz`, `.xz`), that file, or one of `pai-bus record`. Several are taken as one stretch, whatever their order.
No model is asked, nothing is started or written. It prints counts, times of day and lengths: no word, no name, no id.

- **Touches told:** each contact on `controls/touch`, once, by its place (head, button, strip) and the most it was taken for; a pet is one too.
- **How long the pads were read:** `controls/touch_state` comes ten times a second; some recordings keep one a second. More than 3 s without it, or a
  pad's reader not ready, is not counted as quiet: nobody was listening there. Without this "0 touches" could mean a program that was off.
- **What the pads said and no touch came of:** a beat too short to be one (under 20 ms). Seen only with all ten states a second.
- **What they did:** stops asked for by a touch (`act/request`), and the ears of a sleeping lamp opened by one (`gate/senses`, `touched`).
- **A hand that the arm felt** (`body/hand`) stands beside it and is not judged here: it is `pai-body`'s, and no pad's.

**Bars, set before any run (28 Dec 2026):** 0 touches told, 0 stops by touch; and the pads read for 99 of 100 seconds, or the hour proves nothing.
The last line has the form of a ROW: each full quarter of an hour in which the pads were read is one case, right if no touch was told in it."""
import argparse, base64, collections, datetime, gzip, json, lzma, os, re, sys, tempfile  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
PACKED = ("", ".gz", ".xz")
TOUCH, STATE, PET, ASK, SENSES, HAND = "controls/touch", "controls/touch_state", "controls/pet", "act/request", "gate/senses", "body/hand"
WANTED = (TOUCH, STATE, PET, ASK, SENSES, HAND)
TOPIC = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"')
MOST = ("touch", "tap", "slide", "stroke", "hold")
GAP_S, QUARTER_S, READ = 3.0, 900, 0.99


DECODER = json.JSONDecoder()


def whole(folder):
    """The one file with all of the bus in `folder`; none if there is a file for each topic."""
    return next((path for path in (os.path.join(folder, "bus.jsonl" + packed) for packed in PACKED) if os.path.exists(path)), None)


def text_of(name):
    """The lines of `name`, by how it is packed and not by what it is called. In a way not known here: said, as it would read as an empty hour."""
    with open(name, "rb") as plain:
        head = plain.read(1024)
    way = gzip.open if head.startswith(b"\x1f\x8b") else lzma.open if head.startswith(b"\xfd7zXZ\0") else open
    if way is open and b"\0" in head:
        sys.exit(f"{os.path.basename(name)}: packed in a way this can't read; unpack it first")
    return way(name, "rt", errors="replace")


def opened(name):
    return text_of(os.path.isdir(name) and whole(name) or name)


def messages(name):
    """(wall seconds, topic, body) of what is wanted; the topic None for a line that can't be read."""
    with opened(name) as lines:
        try:
            for text in lines:
                found = TOPIC.search(text[:600]) or TOPIC.search(text[-300:])
                if not found or found[1] not in WANTED:
                    continue
                try:
                    if text[:1].isdigit():  # A list's record: `<arrival in ms> {header}{body}`.
                        came, _, rest = text.partition(" ")
                        header, end = DECODER.raw_decode(rest.lstrip())
                        yield int(came) / 1e3, header["topic"], DECODER.raw_decode(rest.lstrip()[end:].lstrip())[0]
                        continue
                    one = json.loads(text)
                    if "header" in one:
                        yield one["header"]["at_unix_ms"] / 1e3, one["header"]["topic"], json.loads(base64.b64decode(one["payload_b64"]))
                    else:
                        yield one["at"] / 1e3, one["t"], one["b"]
                except (ValueError, KeyError, TypeError):
                    yield 0, None, None
        except EOFError:        # one still being written
            return


def clock(at):
    return datetime.datetime.fromtimestamp(at, ZONE).strftime("%H:%M:%S")


class Hours:
    def __init__(self):
        self.touches, self.stops, self.ears, self.hands, self.blips = {}, {}, [], [], []
        self.read, self.bad, self.topics = [], 0, collections.Counter()
        self.first = self.last = None
        self.state_at = self.pads = self.blip = self.senses = self.pushed = None
        self.kept, self.away = True, collections.Counter()

    def take(self, at, topic, body):
        self.topics[topic] += 1
        if topic == STATE:
            self.state(at, body)
        elif topic == TOUCH:
            one = self.touches.setdefault((body["session_id"], body["source"], body["contact_id"]), [at, body["source"], body["gesture"], 0])
            one[2] = max(one[2], body["gesture"], key=MOST.index)
            one[3] = max(one[3], (body.get("released_us") or body["observed_us"]) - body["began_us"])
        elif topic == PET:
            self.touches.setdefault((body["session_id"], "head", body["contact_id"]), [at, "head", "touch", 0])
            one = self.touches[body["session_id"], "head", body["contact_id"]]
            one[3] = max(one[3], body["observed_us"] - body["began_us"])
        elif topic == ASK:
            if (body["action"]["kind"], body["action"].get("what")) == ("stop", "touch"):
                self.stops.setdefault(str(body.get("id", at)), at)
        elif topic == SENSES:
            why = body.get("why") if body.get("open") else None
            if why == "touched" and self.senses != why:
                self.ears.append(at)
            self.senses = why
        elif topic == HAND:
            if body.get("pushed") and not self.pushed:
                self.hands.append(at)
            self.pushed = body.get("pushed")

    def state(self, at, body):
        ready = bool(body["sources"]) and body.get("enabled") and all(s.get("ready") for s in body["sources"])
        if self.state_at is not None and self.kept and ready and 0 <= at - self.state_at <= GAP_S:
            if self.read and self.read[-1][1] == self.state_at:
                self.read[-1][1] = at
            else:
                self.read.append([self.state_at, at])
        self.away.update(s["source"] for s in body["sources"] if not s.get("ready"))
        self.state_at, self.kept = at, ready
        on = {(s["source"], s.get("contact_id")) for s in body["sources"] if s.get("active_mask")}
        if on and not self.pads:
            self.blips.append((at, body["session_id"], sorted(on, key=str)))
        elif on:
            self.blips[-1][2].extend(on)
        self.pads = on

    def untold(self):
        """What the pads said that no touch came of."""
        told = {(session, source, contact) for session, source, contact in self.touches}
        return [at for at, session, on in self.blips if not any((session, source, contact) in told for source, contact in on)]

    def quarters(self):
        """Of each full quarter of an hour since the first: when it began, how much of it the pads were read, how many touches were told."""
        at = self.first
        while at + QUARTER_S <= self.last + 1:
            until = at + QUARTER_S
            read = sum(max(0, min(z, until) - max(a, at)) for a, z in self.read)
            yield at, read / QUARTER_S, sum(at <= one[0] < until for one in self.touches.values())
            at = until


def seconds(text):
    parts = [float(x) for x in text.split(":")] + [0]
    return parts[0] * 3600 + parts[1] * 60 + parts[2]


def once(files):
    """`files` in their order, each record once: while one is packed anew it lies there both ways, and the older way is the whole one."""
    of = {}
    for file in sorted(files, key=lambda file: PACKED.index(next(packed for packed in reversed(PACKED) if file.endswith(packed)))):
        of.setdefault(re.sub(r"\.(gz|xz)$", "", file), file)
    return [of[name] for name in sorted(of)]


def each_file(names):
    """A folder with one file for each topic is all of its files."""
    for name in names:
        if os.path.isdir(name) and not whole(name):
            yield from once(os.path.join(at, one) for at, _, ones in os.walk(name) for one in ones if one.endswith(tuple(".jsonl" + packed for packed in PACKED)))
        else:
            yield name


def rows(files, first=None, last=None):
    """(wall seconds, topic, body) of what is wanted in all of `files`, by time; the topic None for a line that can't be read."""
    read = [list(messages(name)) for name in each_file(files)]
    # What was kept from before the recording began comes first, with its own old time. A file without the pads goes by those that have them.
    # Where nobody kept the pads, those that have the ears: that is said twice a second as well.
    begins = [next((at for at, topic, _ in one if topic == STATE), None) for one in read]
    if not any(begins):
        begins = [next((at for at, topic, _ in one if topic == SENSES), None) for one in read]
    known = [at for at in begins if at is not None]
    found = []
    for one, begun in zip(read, begins):
        begun = begun if begun is not None else min(known, default=None)
        for at, topic, body in one:
            if topic is None:
                found.append((0, len(found), None, None))
                continue
            if begun is None or at < begun:
                continue
            day = (at + 7 * 3600) % 86400
            a, z = (seconds(first) if first else 0), (seconds(last) if last else 86400)
            if (a <= day < z) if a <= z else (day >= a or day < z):
                found.append((at, len(found), topic, body))
    return [(at, topic, body) for at, _, topic, body in sorted(found, key=lambda r: r[:2])]


def read(files, first=None, last=None):
    hours = Hours()
    for at, topic, body in rows(files, first, last):
        if topic is None:
            hours.bad += 1
            continue
        hours.first = at if hours.first is None else hours.first
        hours.last = at
        hours.take(at, topic, body)
    return hours


def show(hours):
    whole = hours.last - hours.first
    heard = sum(z - a for a, z in hours.read)
    told, untold = sorted(hours.touches.values()), hours.untold()
    print(f"{clock(hours.first)} to {clock(hours.last)}, {whole / 60:.1f} min; lines that can't be read: {hours.bad}")
    missing = [t for t in WANTED if not hours.topics[t]]
    print(f"never said in it: {', '.join(missing) or 'none'}")
    share = heard / whole if whole else 0
    print(f"the pads were read {100 * share:.1f} of 100 s, bar {100 * READ:.0f}: {'held' if share >= READ else 'MISSED, it proves nothing'}")
    print(f"states of the pads kept: {hours.topics[STATE] / whole if whole else 0:.1f} a second")
    for source, times in hours.away.items():
        print(f"    {source}: not read in {times} of {hours.topics[STATE]} states")
    print(f"touches told: {len(told)}, bar 0: {'held' if not told else 'MISSED'}")
    for at, source, most, long_us in told:
        print(f"    {clock(at)} {source}: {most}, {long_us / 1e3:.0f} ms")
    print(f"stops by a touch: {len(hours.stops)}, bar 0: {'held' if not hours.stops else 'MISSED'}", *(clock(at) for at in hours.stops.values()))
    print(f"a sleeping lamp's ears opened by a touch: {len(hours.ears)}", *map(clock, hours.ears))
    print(f"the pads said something and no touch came of it: {len(untold)}", *map(clock, untold[:20]))
    print(f"beside it, not judged: the arm felt a hand {len(hours.hands)} times", *map(clock, hours.hands[:20]))
    quarters = list(hours.quarters())
    good = [q for q in quarters if q[1] >= READ]
    right = sum(not touched for _, _, touched in good)
    print(f"ROW | quarters of an hour with nobody there, no touch told | {right} of {len(good)} | virtual 0, lamp {len(good)}"
          + (f" | left out, the pads not read enough: {len(quarters) - len(good)}" if len(good) < len(quarters) else ""))
    return 0


def test():
    """A made night in both forms of recording: a tap, a beat of one state that nobody was told of, a button, a hand of the arm's, and a gap."""
    t0 = 1_798_474_000.0
    rows = []

    def say(at, topic, body):
        rows.append((t0 + at, topic, body))

    def pads(at, mask=0, contact=None, ready=True):
        say(at, STATE, {"session_id": "s", "enabled": True, "sources": [
            {"source": "primary", "ready": ready, "active_mask": 0},
            {"source": "head", "ready": ready, "active_mask": mask, "contact_id": contact}]})

    for n in range(0, 36000):
        at = n / 10
        if 2000 <= at < 2100:
            continue                    # the program was away
        pads(at, *((1, 7) if 100 <= at < 100.3 else (2, 8) if n == 5000 else (0, None)), ready=not 2990 <= at < 2995)
    touch = {"session_id": "s", "source": "head", "contact_id": 7, "began_us": 5_000_000, "observed_us": 5_020_000}
    say(100.02, TOUCH, {**touch, "gesture": "touch"})
    say(100.3, TOUCH, {**touch, "gesture": "tap", "observed_us": 5_250_000, "released_us": 5_250_000})
    say(100.03, ASK, {"id": "a", "action": {"kind": "stop", "what": "touch"}})
    say(100.04, ASK, {"id": "b", "action": {"kind": "stop", "what": "said"}})
    say(3000, TOUCH, {**touch, "source": "primary", "contact_id": 1, "gesture": "touch"})
    say(3000.1, SENSES, {"open": True, "why": "touched"})
    say(3000.2, SENSES, {"open": True, "why": "touched"})
    say(3100, HAND, {"pushed": True})
    say(3101, HAND, {"pushed": False})
    old = (t0 - 9000, TOUCH, {**touch, "contact_id": 99, "gesture": "touch"})
    rows.sort(key=lambda r: r[0])
    seen = []
    with tempfile.TemporaryDirectory() as folder:
        for form in ("list", "record", "xz"):
            name = os.path.join(folder, form)
            with {"list": open, "record": gzip.open, "xz": lzma.open}[form](name, "wt") as out:
                for at, topic, body in [old] + rows:
                    if form == "list":
                        one = {"t": topic, "at": round(at * 1000), "b": body}
                    else:
                        one = {"header": {"topic": topic, "at_unix_ms": round(at * 1000)}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}
                    print(json.dumps(one), file=out)
                print('{"t": "controls/touch", "at": 1', file=out)
            hours = read([name])
            seen.append((sorted((o[1], o[2], o[3]) for o in hours.touches.values()), len(hours.stops), len(hours.ears), len(hours.untold()), len(hours.hands),
                         hours.bad, round(sum(z - a for a, z in hours.read)), [(round(r, 2), n) for _, r, n in hours.quarters()]))
            part = read([name], clock(t0 + 200), clock(t0 + 1200))
            assert not part.touches and len(part.untold()) == 1 and abs(part.last - part.first - 1000) < 1, form
        thin = os.path.join(folder, "thin")
        with open(thin, "w") as out:
            for n, (at, topic, body) in enumerate(rows):
                if topic != STATE or n % 10 == 0:
                    print(json.dumps({"t": topic, "at": round(at * 1000), "b": body}), file=out)
        hours = read([thin])
        assert len(hours.touches) == 2 and 3480 <= sum(z - a for a, z in hours.read) <= 3497, "one state a second is enough"
        off = os.path.join(folder, "off")
        with open(off, "w") as out:
            for at, topic, body in rows:
                if topic == STATE and at < t0 + 5 or topic == HAND:
                    print(json.dumps({"t": topic, "at": round(at * 1000), "b": body}), file=out)
        hours = read([off])
        assert not hours.touches and sum(z - a for a, z in hours.read) < 6 and not [q for q in hours.quarters() if q[1] >= READ], "nobody read them"
    assert seen[0] == seen[1] == seen[2], seen
    test_packed()
    want = ([("head", "tap", 250_000), ("primary", "touch", 20_000)], 1, 1, 1, 1, 1)
    assert seen[0][:6] == want, seen[0]
    assert 3490 <= seen[0][6] <= 3496, seen[0][6]
    assert [n for _, n in seen[0][7]] == [1, 0, 0, 1][:len(seen[0][7])] and seen[0][7][2][0] < READ, seen[0][7]
    print("ok")
    return 0


def test_packed():
    """A folder with one packed file for each topic is found by its names, and what is packed in a way not known here isn't an empty hour."""
    line = json.dumps({"t": SENSES, "at": 1_798_474_000_000, "b": {"open": True}}) + "\n"
    with tempfile.TemporaryDirectory() as folder:
        for topic, way, packed in ("one", open, ""), ("two", gzip.open, ".gz"), ("three", lzma.open, ".xz"):
            with way(os.path.join(folder, topic + ".jsonl" + packed), "wt") as out:
                out.write(line)
        assert [topic for _, topic, _ in rows([folder])] == [SENSES] * 3
        # The second is being packed anew: what's there of the new one is not the whole.
        with open(os.path.join(folder, "two.jsonl.xz"), "wb") as out:
            out.write(lzma.compress(line.encode())[:20])
        assert [topic for _, topic, _ in rows([folder])] == [SENSES] * 3, "read twice, or from the half that is there"
        with open(os.path.join(folder, "four.jsonl"), "wb") as out:
            out.write(b"\x28\xb5\x2f\xfd\0\0" + bytes(90))
        try:
            rows([folder])
        except SystemExit as said:
            assert "four.jsonl" in str(said), said
        else:
            raise AssertionError("an unknown packing was read as an empty hour")


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("files", nargs="*")
    args.add_argument("--from", dest="first")
    args.add_argument("--to", dest="last")
    args.add_argument("--test", action="store_true")
    args = args.parse_args()
    if args.test:
        return test()
    hours = read(args.files, args.first, args.last)
    if hours.first is None:
        sys.exit("nothing of it in these files at that time")
    return show(hours)


if __name__ == "__main__":
    sys.exit(main())
