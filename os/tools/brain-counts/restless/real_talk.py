#!/usr/bin/env python3
"""With somebody near, 109 of the thinking's 146 moves fell into a talk that was open (29 Dec, 10:44 to 12:12). How many of those talks had somebody really opened, and what went on in them as it moved?

    python3 -B real_talk.py [--from HH:MM] [--to HH:MM] BUS...        BUS: bus.jsonl(.gz) or rec.jsonl, or folders with one in them
    python3 -B real_talk.py --test

Topics: call/verdict, world/state, act/request, act/progress. No model, no word, nothing written; counts and minutes alone.
- **A talk** is a stretch of `conversation_open` in `world/state`. By the calls of it so far (`call/verdict`, from three seconds before it opened), at the moment of the move:
  *somebody's*: a line of it was settled as for the lamp and not taken back · *nobody's*: a call opened it and every one was taken back · *not settled yet*, and what it turned out to be · *no call seen*. The minutes are told the same way
- **A move** is an act of the body the thinking asked for that began.
- **What went on:** somebody spoke · the lamp spoke · neither, by how long the last line settled for the lamp was ago.

**Set before the run.** Half or more of the moves in nobody's talks, or not settled: the row hangs on the calls (Builder 4, Welcome, Stage), and nothing is built for real talks. Half or more in somebody's: then it is a
question of its own how much it should move with somebody who talks with it. Of those, a third or more while neither spoke and over 10 s after their last line: there it is asked at each thought though nobody waits for it, and
that is looked at first. Fewer than 40 moves in a talk: too few."""
import argparse
import base64
import bisect
import collections
import datetime
import gzip
import json
import lzma
import os
import tempfile
import zlib

ZONE = datetime.timezone(datetime.timedelta(hours=7))
WANTED = ("call/verdict", "world/state", "act/request", "act/progress")
BODY, BEFORE_MS, STALE_MS = {"act", "body", "look"}, 3_000, 5_000


def lines(name):
    """The lines of a file, plain, gzip or xz, by its first bytes and never by its name: the lamp's day is packed though it's called `.jsonl` (Pipeline, 8227429040 on #13270). By the name it was read as a day in which nothing happened.
    One that is packed in a way this doesn't know ends the count: passed over, "nothing there" reads like "held" (Light, 8238534308; dev.sh, 8238818756)."""
    with open(name, "rb") as plain:
        begins = plain.read(6)
    unpack = gzip.open if begins[:2] == b"\x1f\x8b" else lzma.open if begins == b"\xfd7zXZ\0" else open
    try:
        with unpack(name, "rb") as file:
            some = file.read(4_096)
            try:
                some.decode()
            except UnicodeDecodeError as error:
                if error.start < len(some) - 3:     # Else a letter cut in two by the reading.
                    raise SystemExit(f"{os.path.basename(name)}: no text in it, or packed in a way this doesn't know. NOT COUNTED") from None
        with unpack(name, "rt", errors="replace") as file:
            yield from file
    except EOFError:        # one still being written
        return
    except (lzma.LZMAError, gzip.BadGzipFile, zlib.error) as error:
        raise SystemExit(f"{os.path.basename(name)}: broken: {error}. NOT COUNTED") from None


def rows(name):
    if os.path.isdir(name):
        name = next(path for path in (os.path.join(name, one) for one in ("bus.jsonl", "bus.jsonl.gz", "bus.jsonl.xz", "rec.jsonl")) if os.path.exists(path))
    for text in lines(name):
        if not any(topic in text[:700] for topic in WANTED):
            continue
        try:
            one = json.loads(text)
            topic, at, body = (one["header"]["topic"], one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"]))) if "header" in one else (one["t"], one["at"], one["b"])
        except (ValueError, KeyError, TypeError):
            continue
        if topic in WANTED and isinstance(body, dict):
            yield at, topic, body


def count(told):
    sums, during, long, _ = laid_out(told)
    return sums, during, long


def laid_out(told):
    """The three tables, and `what(at)`: whose talk was open then and what went on in it, (None, None) in no talk."""
    told = sorted(told, key=lambda one: one[0])
    world, talks, calls, asked, moves, seen = [], [], [], set(), [], set()
    for at, topic, body in told:
        if topic == "world/state":
            is_open = body.get("conversation_open") is True
            if is_open and talks and talks[-1][1] is None and at - world[-1][0] > STALE_MS:
                talks[-1][1] = world[-1][0]
            if is_open and (not talks or talks[-1][1] is not None):
                talks.append([at, None])
            elif not is_open and talks and talks[-1][1] is None:
                talks[-1][1] = at
            world.append((at, body.get("someone_talking") is True, body.get("lamp_last_spoke_ms_ago") == 0))
        elif topic == "call/verdict":
            settled, is_open = body.get("settled") is True, (body.get("called") or {}).get("open") is True
            if body.get("line") and (is_open or settled):
                calls.append((at, body["line"], is_open, settled))
        elif topic == "act/request":
            if body.get("from") == "thought" and (body.get("action") or {}).get("kind") in BODY:
                asked.add(body.get("id"))
        elif body.get("id") in asked and body.get("id") not in seen and body.get("status") in ("started", "done"):
            seen.add(body["id"])
            moves.append(at)
    if world and talks and talks[-1][1] is None:
        talks[-1][1] = world[-1][0]
    clocks, sums, during, long = [one[0] for one in world], collections.Counter(), collections.Counter(), collections.Counter()

    def whose(start, until):
        state, last = {}, None
        for at, line, is_open, settled in calls:
            if start - BEFORE_MS <= at <= until and (is_open or line in state):
                state[line] = "somebody's" if is_open and settled else "nobody's" if settled else "not settled yet"
                last = at if state[line] == "somebody's" else last
        kinds = set(state.values())
        return next((kind for kind in ("somebody's", "not settled yet", "nobody's") if kind in kinds), "no call seen"), last
    def stood(talk, at):
        """Whose it was at that moment; before its line was settled, beside it whose it turned out to be."""
        kind, last = whose(talk[0], at)
        return LATER.get(whose(*talk)[0], kind) if kind == "not settled yet" else kind, last
    for talk in talks:
        start, end = talk
        long["talks " + whose(start, end)[0]] += 1
        # The minutes as the moves are: by how it stood just then, not by how it ended.
        edges = [start, *sorted({at for at, *_ in calls if start < at < end}), end]
        for a, b in zip(edges, edges[1:]):
            long[stood(talk, a)[0]] += b - a

    def what(at):
        talk = next((talk for talk in talks if talk[0] <= at <= talk[1]), None)
        if talk is None:
            return None, None
        kind, last = stood(talk, at)
        n = bisect.bisect_right(clocks, at) - 1
        speaks, lamp = (world[n][1], world[n][2]) if n >= 0 else (False, False)
        return kind, "the lamp spoke" if lamp else "somebody spoke" if speaks else "neither, 10 s or less after their last line" if last and at - last <= 10_000 else "neither, and longer"
    for at in moves:
        kind, went = what(at)
        sums[kind or "in no talk"] += 1
        if kind:
            during[kind, went] += 1
    return sums, during, long, what


def talks_with_it(kind, went):
    """Whether somebody really talks with it just then, by the PM's ruling (29 Dec, 12:42): in a talk somebody opened, and no more than 10 s after their last line where neither speaks."""
    return kind == "somebody's" and went != WENT[3]


LATER = {"somebody's": "not settled yet, later somebody's", "nobody's": "not settled yet, later nobody's"}
WHOSE = ("somebody's", "nobody's", *LATER.values(), "not settled yet", "no call seen")
WENT = ("somebody spoke", "the lamp spoke", "neither, 10 s or less after their last line", "neither, and longer")


def tell(sums, during, long):
    print("| the talk was, as it moved | ended so | minutes | its moves | a minute | " + " | ".join(WENT) + " |\n|---|---:|---:|---:|---:|" + "---:|" * len(WENT))
    for kind in WHOSE:
        minutes = long[kind] / 60_000
        print(f"| {kind} | {long['talks ' + kind]} | {minutes:.1f} | {sums[kind]} | {sums[kind] / minutes if minutes else 0:.1f} | " + " | ".join(str(during[kind, what]) for what in WENT) + " |")
    inside = sum(sums[kind] for kind in WHOSE)
    print(f"in no talk: {sums['in no talk']} moves")
    if inside < 40:
        print("fewer than 40 moves in a talk: too few")
    elif sums["somebody's"] * 2 < inside:
        print("the row hangs on the calls: nothing is built for real talks")
    else:
        idle = during["somebody's", WENT[3]]
        print("in real talks" + (", and first where nobody has spoken for a while" if idle * 3 >= sums["somebody's"] else ", while they talk with it: how much it should move there is a question of its own"))


def test():
    import bz2
    state = lambda at, is_open, talking=False, lamp=5_000: (at, "world/state", {"conversation_open": is_open, "someone_talking": talking, "lamp_last_spoke_ms_ago": lamp})
    call = lambda at, line, is_open, settled: (at, "call/verdict", {"line": line, "called": {"open": is_open}, "settled": settled})
    move = lambda at, name: [(at - 10, "act/request", {"id": name, "from": "thought", "action": {"kind": "act", "what": "nod"}}), (at, "act/progress", {"id": name, "status": "started"})]
    told = [state(1_000 * n, 10 <= n < 40 or 60 <= n < 80, talking=n == 12, lamp=0 if n == 15 else 5_000) for n in range(100)]
    told += [call(9_000, "l-1", True, False), call(11_000, "l-1", True, True), call(59_500, "l-2", True, False), call(65_000, "l-2", False, True)]
    for n, at in enumerate((10_500, 12_100, 15_100, 18_100, 35_100, 62_100, 70_100, 90_100)):
        told += move(at, f"s-{n}")
    sums, during, long = count(told)
    assert sums == {"somebody's": 4, "not settled yet, later somebody's": 1, "not settled yet, later nobody's": 1, "nobody's": 1, "in no talk": 1}, sums
    assert [during["somebody's", what] for what in WENT] == [1, 1, 1, 1] and long["talks somebody's"] == 1 and (long["nobody's"], long["not settled yet, later nobody's"], long["not settled yet, later somebody's"], long["somebody's"]) == (15_000, 5_000, 1_000, 29_000), (during, long)
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as file:
            file.write("\n".join(json.dumps({"t": topic, "at": at, "b": body}) for at, topic, body in told))
        assert count(list(rows(folder))) == (sums, during, long)
        # Packed though it's called `.jsonl`, plain though it's called `.gz`, and packed and still being written: what's there is read.
        with open(os.path.join(folder, "bus.jsonl"), "rb") as file:
            plain = file.read()
        packed, tight, name = gzip.compress(plain), lzma.compress(plain), os.path.join(folder, "day.1.jsonl")
        for data, called in ((packed, name), (packed, name + ".gz"), (plain, name + ".gz"), (tight, name), (tight, name + ".xz"), (gzip.compress(plain + b"\n") * 2, name + ".two")):
            with open(called, "wb") as file:
                file.write(data)
            assert called.endswith(".two") or count(list(rows(called))) == (sums, during, long), called
        assert len(list(rows(name + ".two"))) == 2 * len(told)
        with open(name + ".long", "wb") as file:    # A letter of two bytes just where the first piece ends.
            file.write(b" " * 4_095 + "é\n".encode() + plain)
        assert count(list(rows(name + ".long"))) == (sums, during, long)
        with open(name, "wb") as file:
            file.write(packed[:-9])
        assert list(rows(name))
        long_one = lzma.compress(plain * 200)
        with open(name, "wb") as file:
            file.write(long_one[:-40])
        list(rows(name))
        middle = len(long_one) // 2
        for unknown in (bz2.compress(plain * 50), gzip.compress(lzma.compress(plain * 50)), long_one[:middle] + bytes(40) + long_one[middle + 40:]):
            with open(name, "wb") as file:
                file.write(unknown)
            try:
                list(rows(name))
            except SystemExit as said:
                assert "NOT COUNTED" in str(said)
                continue
            raise AssertionError("a file it can't read passed for an empty one")
    tell(sums, during, long)
    print("ok")


if __name__ == "__main__":
    given = argparse.ArgumentParser()
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--test", action="store_true")
    given.add_argument("bus", nargs="*")
    given = given.parse_args()
    if given.test:
        test()
    else:
        within = lambda at: given.begin <= datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M") <= given.to
        tell(*count([row for name in given.bus for row in rows(name) if within(row[0])]))
