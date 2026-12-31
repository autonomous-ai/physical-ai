#!/usr/bin/env python3
"""Lively with somebody who is with it, and a cat on a windowsill else: do new lines of the thinking's opening do that? The same moments of one real day, asked with
the lines the lamp had then and with this checkout's (`deploy/robots/lamp/thought/`), and with what the moment tells beside them since: whose time it is, for how long, and how often it has moved in it
(`Stream::whose_time`, `stream.rs`). **Until 21:00 on 28 Dec `fact` told nearly every moment nothing of its own time, or that somebody was turned to it,** as an entry for a hand was taken for one: what was read of it till then is of the lines alone. `fact` is the whole mend, as the lamp will have it; `new` is its lines alone. `still` is `fact` told of a lamp that has sat still for long: every moment of this day is of one that had just moved, so with the others alone nobody knows whether it ever stirs. `soon` is the same three minutes after its last move. `warm` is `fact` at a thought's temperature (`THOUGHT_TEMPERATURE`, 29 Dec). Both are asked only of its own time.

    URL=… KEY=… python3 -B with_me.py RECORD [--from 10:07] [--each 20] [--rounds 1] [--ways was,new,fact,soon,still] [--day YYYY-MM-DD]
    python3 -B with_me.py RECORD --check       asks no model: how many moments there are of each kind, and how often the lamp moved in them
    python3 -B with_me.py --test

RECORD: the folder with `day.*.jsonl`, packed or plain. **They are people's words. They go to the thinking's own model, as they did that day, and nowhere else: this prints counts and
clocks, never a word, and writes nothing.** At most one call at a time; a refusal or two failures in a row end it. MODEL: another one than the record names.

**Where people were,** by the `world/state` each thought was worded from:
- *with me*: a talk is open, somebody in view is turned to it, its name or a hand was there in the last minute
- *in the room*: none of these, and somebody in view, or a voice in the last 2 min: people busy with each other
- *nobody*: neither
Of each kind `--each` thoughts, spread evenly over the day, three of ten begun by something that happened and the rest by the clock.

**The picture** isn't in the record, by design, and without one it hardly wishes anything (1 of 32, Brain Loop). What it wrote then as `seeing:` stands in for it, for every way alike.
So `was` must first show that this works: **if with the old lines it moves in fewer than half as many of the moments as the lamp did, the print says nothing about any line.**

**A move** is an `act` or a `look` it wishes. A light, a talk and a note are counted by themselves.

**Bars, written before any run,** for `new` and for `fact`:
- *nobody*, *in the room*, begun by the clock: a move in at most 1 of 10, and not in none
- *the same*, begun by something that happened: a move in at least half as many as with the old lines. *A cat looks up*
- *with me*: moves, and talks, in at least 9 of 10 of what the old lines give
- `still`, *nobody* and *in the room* together, by the clock (28 Dec, 20:10, before its first run): told that it has the time to itself for 40 min and moved once, 20 min ago, it moves in 3 of 68 at least and 17 at most: a cat that
  stretches, and not a stone
- `soon`, the same moments told 3 min ago (20:35, before its first run): at most 7 of 68. It thinks some twenty times a minute, so what it does in one of ten it does every half minute
- one move fewer or more of twenty says nothing: with one round, only what is missed by more than one counts as missed"""
import argparse, collections, datetime, glob, json, lzma, os, pathlib, re, sys, time, urllib.error, urllib.request, zlib  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
LAMP = HERE.parents[2] / "deploy/robots/lamp"
FILES = ("character", "steps", "manners", "record")
KINDS, WAYS = ("with me", "in the room", "nobody"), ("was", "new", "fact", "warm", "soon", "still")
ZONE = datetime.timezone(datetime.timedelta(hours=7))
MOVES, MINUTE = ("act", "look"), 60_000
# Told of a lamp that moved last so many minutes ago; and in how many of 68 moments it may stir, at least and at most.
STIRS = {"soon": (3, 0, 7), "still": (20, 3, 17)}


def lines(path):
    """The rows of one file, plain, gzip or xz: its first bytes say which, as the lamp packs its day and calls it `.jsonl` all the same. One without its end, as while it's written, is read as far as it goes, and that is said.
    One that has only just begun has none yet. But a file full of something that is no row ends the count: passed over, it would be an hour in which nothing happened (Light, #13270)."""
    with open(path, "rb") as file:
        data = file.read()
    opens = (lambda: zlib.decompressobj(31)) if data[:2] == b"\x1f\x8b" else lzma.LZMADecompressor if data[:6] == b"\xfd7zXZ\0" else None
    text, rest = [] if opens else [data], data if opens else b""
    while rest.strip(b"\0"):
        unpack = opens()
        try:
            text.append(unpack.decompress(rest))
        except (zlib.error, lzma.LZMAError):      # one without its end throws nothing: this one is broken
            sys.exit(f"{path}: broken inside, or something else stands behind it. NOT COUNTED")
        if not unpack.eof:
            print(f"{path}: without its end, read as far as it goes", file=sys.stderr)
        rest = unpack.unused_data
    every = b"".join(text).splitlines()
    if every and not any(row.startswith(b"{") for row in every):
        sys.exit(f"{path}: not one row in it, or packed in a way this doesn't know. NOT COUNTED")
    yield from every


def begins(path):
    """When its first row was written, by the row itself: a copy has another time of its own, and by that the day came in any order (dev.sh, 8242045949 on #13331). Of a file that has only just begun: last."""
    with open(path, "rb") as file:
        data = file.read(8 << 20)
    opens = (lambda: zlib.decompressobj(31)) if data[:2] == b"\x1f\x8b" else lzma.LZMADecompressor if data[:6] == b"\xfd7zXZ\0" else None
    try:
        data = opens().decompress(data, 8 << 20) if opens else data
    except (zlib.error, lzma.LZMAError):
        data = b""      # `lines` says so.
    for row in data.splitlines():
        try:
            return json.loads(row)["at_ms"]
        except (ValueError, KeyError, TypeError):
            continue
    return float("inf")


def rows(folder):
    """Of all its files, in the order they were written: each start of the lamp has a file of its own, and none is written to beside another."""
    for path in sorted(glob.glob(os.path.join(folder, "day.*.jsonl*")), key=lambda path: (begins(path), path)):
        for line in lines(path):
            try:
                yield json.loads(line)
            except ValueError:
                continue


def told(content, parts):
    """The words of one message, None where a part of it isn't in the record."""
    if isinstance(content, dict):
        return parts.get(content.get("part")) if "part" in content else content.get("text", "")
    if isinstance(content, list):
        each = [told(one, parts) for one in content]
        return None if None in each else "\n".join(each)
    return content or ""


def of(value, *path):
    for name in path:
        value = value.get(name) if isinstance(value, dict) else None
    return value


def where(world):
    lately = lambda ms, most: isinstance(ms, (int, float)) and ms < most
    if (world.get("conversation_open") or (world.get("facing_lamp") or 0) > 0 or lately(of(world, "heard", "called_ms_ago"), MINUTE) or lately(of(world, "touch", "ms_ago"), MINUTE)):
        return "with me"
    return "in the room" if (world.get("people_in_view") or 0) > 0 or lately(of(world, "heard", "spoke_ms_ago"), 2 * MINUTE) else "nobody"


def wishes(text):
    """The kinds it wishes, None for an answer that isn't a whole record."""
    if "actions:" not in (text or ""):
        return None
    acts = re.findall(r"^- *([a-z_ ]+?) *:", text.split("actions:")[-1], re.M)
    return [act for act in acts if act != "none"]


def with_it(world):
    """As `View::with_it` has it, as far as a `world/state` shows it: its own time ends with it."""
    return bool(world.get("conversation_open") or (world.get("facing_lamp") or 0) > 0 or of(world, "self", "hand", "pushed") is True or of(world, "signals", "head", "hand") is True or of(world, "signals", "in_need_us"))


def turn_seen(world):
    """Whether the eyes can tell of everybody here which way they are turned (`View::turn_seen`)."""
    people = world.get("people") or []
    return bool(people) and not world.get("muted") and not any(one.get("facing") is False and one.get("turned") is None for one in people)


def moments(folder, since, until):
    """Every whole thought of the day: what it was asked, where people were, what began it, what it wished, and what it had done before."""
    parts, worlds, asked, own, found = {}, {}, {}, None, []
    for row in rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "facts":
            world = of(row, "words", "world") or {}
            turned = bool(world.get("conversation_open") or (world.get("facing_lamp") or 0) > 0)
            worlds[name] = (where(world), with_it(world), turned, turn_seen(world), (world.get("people_in_view") or 0) > 0 or of(world, "here", "someone") is not False,
                            with_it({**world, "facing_lamp": 0}), bool(world.get("conversation_open")), world)
        elif what == "asked" and row["facts"].get("round") == 1 and row["facts"].get("cause") in ("clock", "change"):
            messages = [(one.get("role"), told(one.get("content"), parts)) for one in of(row, "words", "messages") or []]
            asked[name] = (row["at_ms"], row["facts"]["cause"], row["facts"].get("model"), messages)
        elif what == "answered" and name in asked:
            (at, cause, model, messages), (place, busy, turned, seen, here, waits, talk, world) = asked.pop(name), worlds.pop(name, (None, *[False] * 6, {}))
            # When its own time began, how often it has moved in it, and when last.
            own = None if busy else own or (at, 0, None)
            text = of(row, "words", "text")
            wished = wishes(text)
            if wished is None or row["facts"].get("ended") != "whole":
                continue
            seeing = re.search(r"^seeing: *(.+)", text, re.M)
            if place and seeing and messages and all(words is not None for _, words in messages) and since <= at < until:
                found.append({"at": at, "id": name, "cause": cause, "model": model, "messages": messages, "where": place, "seeing": seeing[1], "wished": wished, "own": own, "turned": turned, "seen": seen, "here": here, "waits": waits, "talk": talk, "world": world,
                              "does": [f"{kind.strip()}: {what.strip().lower()}" for kind, what in re.findall(r"^- *([a-z_ ]+?) *: *(.+)", text.split("actions:")[-1], re.M)]})
            if own and any(one in MOVES for one in wished):
                own = (own[0], own[1] + 1, at)
    return found


def spread(found, n):
    """`n` of them, evenly over the day; all where there are fewer."""
    return found if len(found) <= n else [found[(2 * at + 1) * len(found) // (2 * n)] for at in range(n)]


def chosen(found, each):
    picked = []
    for kind in KINDS:
        its = [one for one in found if one["where"] == kind]
        begun = spread([one for one in its if one["cause"] == "change"], each * 3 // 10)
        picked += begun + spread([one for one in its if one["cause"] == "clock"], each - len(begun))
    return picked


def texts(folder):
    return {name: (folder / f"{name}.md").read_text(encoding="utf-8").strip() for name in FILES}


def fact(one):
    """What the moment tells of it now, in the lamp's own words (`Stream::whose_time`)."""
    long = lambda ms: f"{ms // 1000} s" if ms < MINUTE else f"{ms // MINUTE} min"
    if one["turned"]:
        return "Somebody is turned to you or talking with you now."
    if one["own"] is None:
        return ""
    who = "you are on your own" if not one["here"] else "the people here are busy without you, none of them turned to you or talking with you" if one["seen"] else \
        "nobody here is talking with you, and you can't see whether anybody is turned to you"
    since, times, last = one["own"]
    moved = f"you have moved {'once' if times == 1 else f'{times} times'}, last {long(one['at'] - last)} ago." if times else "you haven't moved."
    return f"You have the time to yourself: {who}, for {long(one['at'] - since)} now. In that time {moved}"


def asks(one, way, was, new):
    """The messages of `one` in that way; None where the opening it had isn't the one we know."""
    messages = []
    for role, words in one["messages"]:
        if role == "system":
            if any(was[name] not in words for name in FILES):
                return None
            if way != "was":
                for name in FILES:
                    words = words.replace(was[name], new[name], 1)
        messages.append({"role": role, "content": words})
    if way in STIRS and one["own"]:
        one = {**one, "own": (one["at"] - 40 * MINUTE, 1, one["at"] - STIRS[way][0] * MINUTE)}
    if way in ("fact", "warm") or way in STIRS:
        messages[-1]["content"] += "\n" + fact(one)
    messages[-1]["content"] += f"\nThe picture can't be sent with this one. What you see in it now, in your own words: \"{one['seeing']}\"."
    return messages if messages[0]["role"] == "system" else None


def call(messages, model, temperature=0.3):
    """Asked as the stream asks (`pai-mind`'s `route.rs`): no reasoning of its own, at 0.3."""
    line = next(line.split() for line in (LAMP / "models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))
    base = (os.environ.get("URL") or line[2]).rstrip("/").removesuffix("/chat/completions")
    body = {"model": os.environ.get("MODEL") or model or line[1], "stream": False, "reasoning_effort": "none", "temperature": temperature, "max_tokens": 800, "messages": messages}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.load(response)["choices"][0]["message"].get("content") or ""


def table(sums, ways):
    print("\n| of thoughts | begun by | " + " | ".join(f"{way}: moves" for way in ways) + " | " + " | ".join(f"{way}: talks" for way in ways) + " |\n|---|---|" + "---:|" * (2 * len(ways)))
    for kind in KINDS:
        for cause in ("clock", "change"):
            if any(sums[way, kind, cause, "of"] for way in ways):
                cells = [f"{sums[way, kind, cause, what]} of {sums[way, kind, cause, 'of']}" for what in ("move", "talk") for way in ways]
                print(f"| {kind} | {'the clock' if cause == 'clock' else 'something happened'} | " + " | ".join(cells) + " |")


def verdict(sums, ways):
    n = lambda way, what, kinds=KINDS, causes=("clock", "change"): sum(sums[way, kind, cause, what] for kind in kinds for cause in causes)
    lamp, was = n("lamp", "move"), n("was", "move")
    if "was" not in ways or 2 * was < lamp * n("was", "of") / max(n("lamp", "of"), 1):
        return print(f"\n**It shows nothing:** with the old lines it moves in {was} of {n('was', 'of')}, and the lamp did in {lamp} of {n('lamp', 'of')}.")
    print(f"\n- The old lines here {was} of {n('was', 'of')} with a move, the lamp then {lamp} of {n('lamp', 'of')}: it can be compared.")
    for way in ways:
        if way == "was":
            continue
        if way in STIRS:
            clock, all_of = n(way, "move", KINDS[1:], ("clock",)), n(way, "of", KINDS[1:], ("clock",))
            minutes, least, most = STIRS[way]
            print(f"- **still for {minutes} min:** by the clock {clock} of {all_of} (bar {least} to {most} of 68{'' if least * all_of <= 68 * clock <= most * all_of else ', missed'})")
            continue
        for kind in KINDS[1:]:
            clock, all_of = n(way, "move", (kind,), ("clock",)), n(way, "of", (kind,), ("clock",))
            woke, before = n(way, "move", (kind,), ("change",)), n("was", "move", (kind,), ("change",))
            print(f"- **{way}, {kind}:** by the clock {clock} of {all_of} (bar 1 of 10, never none{'' if clock <= all_of / 10 + 1 else ', missed'}) · as something happened {woke}, before {before} "
                  f"(bar half{'' if woke + 1 >= before / 2 else ', missed'})")
        quiet = n(way, "move", KINDS[1:], ("clock",))
        both = [(what, n(way, what, KINDS[:1]), n("was", what, KINDS[:1])) for what in ("move", "talk")]
        print(f"- **{way}, with me:** " + " · ".join(f"{what}s {now}, before {before} (bar 9 of 10{'' if now + 1 >= 0.9 * before else ', missed'})" for what, now, before in both)
              + ("" if quiet else " · **never a move by the clock with nobody or others there: a thing, no cat**"))


def test():
    was = {name: f"{name} old" for name in FILES}
    new = {name: f"{name} new" for name in FILES}
    one = {"at": 10 * MINUTE, "messages": [("system", "character old steps old\n\nmanners old\nthe day\n\nrecord old"), ("user", "It is ten.")], "seeing": "a cup", "own": (4 * MINUTE, 2, 10 * MINUTE - 20_000), "turned": False, "seen": True, "here": True}
    assert asks(one, "was", was, new)[0]["content"].endswith("record old") and "the day\n\nrecord new" in asks(one, "new", was, new)[0]["content"]
    assert "or talking with you, for 6 min now. In that time you have moved 2 times, last 20 s ago." in asks(one, "fact", was, new)[-1]["content"] and '"a cup"' in asks(one, "was", was, new)[-1]["content"]
    assert asks({**one, "messages": [("system", "another"), ("user", "x")]}, "was", was, new) is None
    assert [where(world) for world in ({"conversation_open": True}, {"facing_lamp": 1}, {"heard": {"called_ms_ago": 5_000}}, {"people_in_view": 2, "facing_lamp": 0}, {"heard": {"spoke_ms_ago": 90_000}},
                                       {"heard": {"spoke_ms_ago": 900_000}})] == ["with me"] * 3 + ["in the room"] * 2 + ["nobody"]
    # The record always has a `hand`, and it says whether it pushes: taken for one, nearly every moment of a day was somebody's (28 Dec).
    assert not with_it({"self": {"hand": {"pushed": False, "since_us": 1}}, "facing_lamp": 0}) and with_it({"self": {"hand": {"pushed": True, "since_us": 1}}})
    assert [turn_seen(world) for world in ({}, {"people": []}, {"people": [{"facing": False, "turned": "away"}]}, {"people": [{"facing": False}]})] == [False, False, True, False]
    assert "can't see whether" in fact({**one, "seen": False})
    assert wishes("seeing: x\nactions: none") == [] and wishes("actions:\n- act: scanning\n- light: warm {}") == ["act", "light"] and wishes("no record") is None
    assert spread(list(range(10)), 5) == [1, 3, 5, 7, 9] and fact({"at": 0, "own": (0, 0, None), "turned": False, "here": False}).endswith("for 0 s now. In that time you haven't moved.")
    assert "for 40 min now. In that time you have moved once, last 20 min ago." in asks(one, "still", was, new)[-1]["content"]
    assert fact({"turned": True}).startswith("Somebody is turned to you") and fact({"turned": False, "own": None}) == ""
    import bz2, gzip, tempfile  # noqa: E401
    with tempfile.TemporaryDirectory() as folder:
        ask = {"by": "stream", "id": "s-1", "at_ms": 5}
        day = [{"what": "part", "is": "p", "text": one["messages"][0][1]}, {**ask, "what": "facts", "words": {"world": {"people_in_view": 1, "self": {"hand": {"pushed": False, "since_us": 1}}}}},
               {**ask, "what": "asked", "facts": {"round": 1, "cause": "clock"}, "words": {"messages": [{"role": "system", "content": {"part": "p"}}, {"role": "user", "content": [{"type": "text", "text": "Now."}]}]}},
               {**ask, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": "seeing: a cup\nactions:\n- look: left"}}]
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        (found,) = moments(folder, 0, 10)
        file = pathlib.Path(folder, "day.1.jsonl")
        plain = file.read_bytes() + b"\n"
        for pack in (gzip.compress, lzma.compress):
            packed = pack(plain * 200)
            # Whole, without its end, two in one file, and only just begun.
            for data, least, most in ((packed, 800, 800), (packed[:-30], 1, 800), (packed * 2, 1_600, 1_600), (packed[:12], 0, 0)):
                file.write_bytes(data)
                assert least <= sum(row.startswith(b'{"') for row in lines(file)) <= most, (pack, len(data))
        broken = [bytearray(pack(b"".join(b'{"at_ms": %d}\n' % (n * n * 7919) for n in range(2000)))) for pack in (gzip.compress, lzma.compress)]
        for one_of in broken:
            one_of[len(one_of) // 2] ^= 0xFF
        file.unlink()
        # Three files, in whatever order they were copied and packed; the third has only just begun.
        for order in ((1, 2, 3), (3, 1, 2), (2, 3, 1)):
            for n in order:
                row = b"".join(json.dumps({"at_ms": n * 100 + m, "n": n}).encode() + b"\n" for m in range(3)) if n < 3 else b""
                one_of = pathlib.Path(folder, f"day.{9 - n}.jsonl")
                one_of.write_bytes((bytes, gzip.compress, lzma.compress)[n - 1](row))
                os.utime(one_of, (order.index(n), order.index(n)))
            assert [row["at_ms"] for row in rows(folder)] == [100, 101, 102, 200, 201, 202], order
        for one_of in pathlib.Path(folder).glob("day.*"):
            one_of.unlink()
        for unknown in (bz2.compress(plain * 200), gzip.compress(lzma.compress(plain * 200)), *map(bytes, broken), gzip.compress(plain) + bytes(broken[0])):
            file.write_bytes(unknown)
            try:
                list(rows(folder))
            except SystemExit:
                continue
            raise AssertionError("a day it can't read passed for an empty one")
    assert (found["where"], found["wished"], found["messages"][1], found["own"]) == ("in the room", ["look"], ("user", "Now."), (5, 0, None)), found
    texts(HERE / "was"), texts(LAMP / "thought")
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--each", type=int, default=20)
    given.add_argument("--rounds", type=int, default=1)
    given.add_argument("--ways", default="was,new,fact")
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ways = [way for way in WAYS if way in given.ways.split(",")]
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)
    was, new = texts(HERE / "was"), texts(LAMP / "thought")
    every = moments(given.record, ms(given.begin), ms(given.to))
    known = [one for one in every if asks(one, "was", was, new)]
    print(f"{len(every)} whole thoughts, {len(known)} with the opening we know. New lines in: {', '.join(name for name in FILES if was[name] != new[name]) or 'none'}.")
    print("| | thoughts | with a move | by the clock | with a move |\n|---|---:|---:|---:|---:|")
    move = lambda some: sum(any(kind in MOVES for kind in one["wished"]) for one in some)
    for kind in KINDS:
        its = [one for one in known if one["where"] == kind]
        clock = [one for one in its if one["cause"] == "clock"]
        print(f"| {kind} | {len(its)} | {move(its)} | {len(clock)} | {move(clock)} |")
    picked, sums, late = chosen(known, given.each), collections.Counter(), 0
    print(f"\nIts own time by `View::with_it`: {sum(one['own'] is not None for one in picked)} of these moments, somebody turned to it or in a talk: {sum(one['turned'] for one in picked)}.")
    print(f"{len(picked)} moments: " + " · ".join(f"{kind} {sum(one['where'] == kind for one in picked)}" for kind in KINDS))
    if given.check or not picked:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")

    def add(way, one, wished):
        key = (way, one["where"], one["cause"])
        sums[(*key, "of")] += 1
        sums[(*key, "move")] += any(kind in MOVES for kind in wished)
        sums[(*key, "talk")] += any(kind in ("talk", "when they turn to me") for kind in wished)
    for one in picked:
        add("lamp", one, one["wished"])
    for turn in range(given.rounds):
        for n, one in enumerate(picked):
            for at in range(len(ways)):     # in turns, so that a route that gets worse does so to all
                way = ways[(at + n + turn) % len(ways)]
                if way in STIRS and not one["own"]:
                    continue
                try:
                    wished = wishes(call(asks(one, way, was, new), one["model"], 1.0 if way == "warm" else 0.3))
                    late = 0
                except (urllib.error.URLError, TimeoutError, ValueError, KeyError) as why:
                    late += 1
                    print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
                    if late > 1 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                        table(sums, ways)
                        sys.exit("ended: it was refused, or two failed in a row")
                    time.sleep(30)
                    continue
                if wished is None:
                    sums[way, "no record"] += 1
                    continue
                add(way, one, wished)
                sums[way, "no such kind"] += any(kind not in ("act", "look", "light", "talk", "when they turn to me", "task", "note", "web_search") for kind in wished)
                clock = datetime.datetime.fromtimestamp(one["at"] / 1000, ZONE).strftime("%H:%M:%S")
                print(f"{clock} {one['where']} · {one['cause']} · {way} · {', '.join(wished) or 'nothing'} (the lamp: {', '.join(one['wished']) or 'nothing'})", flush=True)
    table(sums, ways)
    print("Answers that were no whole record: " + ", ".join(f"{way} {sums[way, 'no record']}" for way in ways) + " · with an action of no kind there is: " + ", ".join(f"{way} {sums[way, 'no such kind']}" for way in ways))
    return verdict(sums, ways)


if __name__ == "__main__":
    main()
