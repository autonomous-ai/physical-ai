#!/usr/bin/env python3
"""Why the head goes to and fro while the lamp attends to one thing: the thing found somewhere else each time, or let go of and looked at anew? From the record of
some minutes. No model is asked, nothing is written, and no word of what the thing is is printed: times, degrees and reasons alone.

    python3 -B -I one_thing.py [--day YYYY-MM-DD] --from HH:MM --to HH:MM FILE...
    python3 -B -I one_thing.py --sums [--day YYYY-MM-DD] --from HH:MM --to HH:MM FILE...      hours of it, as counts alone
    python3 -B -I one_thing.py --test

FILE: `bus.jsonl` or `pai-bus record`, packed or not; of it `body/gaze_command` (what `pai-attention` tells the body: a thing, and which look at it), `mind/state` (`attends`),
`body/joint_states` (the base, in degrees) and `attention/focus`. Without `body/gaze_command` the looks are taken from `mind/state`: each new picture with a place in it.

*In the room*: where the base pointed as the thing's picture was taken, and from there how far aside it was in it (the lens: 760 counts of the base for half the picture). One
thing that stands still has one direction in the room, however the head turns.

What each would ask for, written before the run:
- the direction in the room stays within 10 degrees, and the head goes to and fro between it and where it rests: it is let go of and taken up again (`pai-attention`, or who says `attends`)
- the direction itself jumps by more than 10 degrees from look to look: it is found somewhere else each time (`where.md`, `find.rs`)
  **Bar: of the looks more at one thing under one name, 1 in 20 at most lies elsewhere**
- the direction stays, and the base goes elsewhere than there and home: the reckoning is wrong (`pai-body`, the acts team's)
"""
import argparse, base64, bisect, collections, datetime, gzip, json, lzma, math, re, tempfile  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPIC = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"')
GAZE, MIND, JOINTS, FOCUS = "body/gaze_command", "mind/state", "body/joint_states", "attention/focus"
HALF = 760 * 360 / 4096         # degrees of the base for half the picture (`--gaze`)
TURNED, SAME = 10, 10


def messages(name, also=()):
    """(wall clock in ms, the writer's clock in ms or none, topic, body)"""
    with open(name, "rb") as plain:
        first = plain.read(6)
    with (gzip.open if first[:2] == b"\x1f\x8b" else lzma.open if first == b"\xfd7zXZ\0" else open)(name, "rt", errors="replace") as lines:
        try:
            for text in lines:
                found = TOPIC.search(text[:600]) or TOPIC.search(text[-300:])
                if not found or found[1] not in (GAZE, MIND, JOINTS, FOCUS, *also):
                    continue
                try:
                    one = json.loads(text)
                    if "payload_b64" in one:
                        yield one["header"]["at_unix_ms"], found[1], json.loads(base64.b64decode(one["payload_b64"]))
                    elif "b" in one:
                        yield one["at"], one["t"], one["b"]
                except (ValueError, KeyError):
                    continue
        except EOFError:        # one still being written
            pass


def need(rows, *topics):
    """`rows`, or the end of it where a topic isn't in the record at all: a count over nothing had said "held" (the hour alone, 30 Dec, print 3494)."""
    rows = list(rows)
    lacks = [topic for topic in topics if not any(one[1] == topic for one in rows)]
    if lacks:
        print(f"**This record has no {', no '.join(lacks)}: nothing can be said by this count, neither held nor missed.**")
        raise SystemExit(1)
    return rows


def need_thoughts(rows, since, until):
    """Those of the thinking's own record within the window, or the end of it where there are none: that record goes with the memory, and over the people's there was none since the test memory lay in (30 Dec, Quiet 2 on #13196)."""
    every = [row for row in rows if row.get("by") == "stream" and isinstance(row.get("at_ms"), (int, float))]
    rows = [row for row in every if since <= row["at_ms"] <= until]
    clock = lambda ms: datetime.datetime.fromtimestamp(ms / 1000, ZONE).strftime("%d %b %H:%M:%S")  # noqa: E731
    if not rows:
        ends = f"it goes from {clock(min(row['at_ms'] for row in every))} to {clock(max(row['at_ms'] for row in every))}" if every else "it's empty"
        print(f"**The thinking's record has nothing in this window, {ends}: is it that of the memory that lay in then? Nothing can be said by this count.**")
        raise SystemExit(1)
    print(f"the thinking's record: {len(rows)} rows in the window, {clock(min(row['at_ms'] for row in rows))} to {clock(max(row['at_ms'] for row in rows))}\n")
    return rows


def base_of(body):
    where = dict(zip(body.get("name") or [], body.get("position") or []))
    name = next((name for name in where if "base" in name or name == "yaw"), None)
    return None if name is None or not isinstance(where[name], (int, float)) else math.degrees(where[name])


def story(rows):
    """What happened, in order: (ms, what, facts)."""
    base = [(at, turn) for at, topic, body in rows if topic == JOINTS and (turn := base_of(body)) is not None]
    times = [at for at, _ in base]
    then = lambda at: base[max(bisect.bisect_right(times, at) - 1, 0)][1] if base else None  # noqa: E731
    commands = any(topic == GAZE for _, topic, _ in rows)
    out, held, look, step, why, named = [], False, None, None, None, None

    def found(at, x, age):
        was = then(at - age)
        out.append((at, "look", {"aside": x, "age": age, "base then": was, "base now": then(at), "of": named}))
    for at, topic, body in rows:
        if topic == GAZE:
            thing = body.get("thing")
            if thing and (not held or thing["look"] != look):
                found(at, thing["x"], thing["age_ms"])
                look = thing["look"]
            elif held and not thing:
                out.append((at, "let go", {"face": bool(body.get("face"))}))
            held = bool(thing)
        elif topic == MIND:
            said = body.get("attends") or {}
            named = said.get("step") if said.get("to") == "thing" else named
            now = (said.get("to"), said.get("step"))
            if now != step:
                out.append((at, f"attends to {said.get('to') or 'nothing named'}", {"a new step": True}))
                step = now
            if not commands and said.get("at") and said.get("seen_at_us") != look:
                look = said.get("seen_at_us")
                found(at, said["at"]["x"] * 2 - 1, (body["at_us"] - look) / 1000)
        elif topic == FOCUS and body.get("why") != why:
            why = body.get("why")
            out.append((at, f"focus: {why or 'nobody'}", {}))
    # The base's own turns: where it stood, and where it came to rest.
    start = None
    for (a_at, a), (b_at, b) in zip(base, base[1:]):
        moving = abs(b - a) > 0.25
        if moving and start is None:
            start = a_at, a
        elif not moving and start is not None:
            if abs(a - start[1]) >= TURNED:
                out.append((start[0], "turns", {"from": start[1], "to": a}))
            start = None
    return sorted(out, key=lambda one: one[0])


def sign(told):  # noqa: ARG001
    """Which way of the picture the base turns to: right is more of its degrees, as the body has it (`lease.rs`, and `picture_moved` in `head_settle.rs`). It was guessed here by which way the directions lie closer together, until on
    29 Dec one part of a day said more and the whole of it less, as the lamp had been carried to another desk between: every direction was then reckoned the wrong way."""
    return 1


def sums(told, way):
    """Of the looks at a thing: how often it lies elsewhere in the room than at the look before, under the same name and under a new one; and how often it's let go of
    and looked at again within three seconds."""
    did, last, gone = collections.Counter(), None, None
    for at, what, facts in told:
        if what == "look" and facts["base then"] is not None:
            room = facts["base then"] + way * facts["aside"] * HALF
            did["looks"] += 1
            did["let go of, and a look again within 3 s"] += gone is not None and at - gone <= 3000
            if last and at - last[2] <= 30_000:
                name = "under the same name" if last[1] == facts["of"] else "under a new name"
                did[f"a look more {name}"] += 1
                did[f"elsewhere in the room, {name}"] += abs(room - last[0]) > SAME
            last, gone = (room, facts["of"], at), None
        elif what == "let go":
            gone = at
            did["let go"] += 1
        elif what == "turns":
            did["turns of the base"] += 1
    hours = max((told[-1][0] - told[0][0]) / 3.6e6, 1e-9) if told else 1
    print(f"| in {hours:.1f} hours | times | an hour |\n|---|---:|---:|")
    for what in ("looks", "let go", "let go of, and a look again within 3 s", "a look more under the same name", "elsewhere in the room, under the same name", "a look more under a new name",
                 "elsewhere in the room, under a new name", "turns of the base"):
        print(f"| {what} | {did[what]} | {did[what] / hours:.0f} |")
    same, jumped = did["a look more under the same name"], did["elsewhere in the room, under the same name"]
    print(f"\n- one thing under one name lies in another direction of the room at {jumped} of {same} looks more · bar 1 in 20: {'nothing to say' if same < 20 else 'held' if jumped * 20 <= same else '**missed**'}")
    return did


def show(told, way):
    print("| time | | in the picture | its age | the base then · now | **in the room** |\n|---|---|---:|---:|---:|---:|")
    did, last = collections.Counter(), None
    for at, what, facts in told:
        time = datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M:%S.%f")[:-5]
        if what == "look" and facts["base then"] is not None:
            room = facts["base then"] + way * facts["aside"] * HALF
            did["looks"] += 1
            did["elsewhere than before"] += last is not None and abs(room - last) > SAME
            last = room
            print(f"| {time} | look | {facts['aside']:+.2f} | {facts['age'] / 1000:.1f} s | {facts['base then']:.0f} · {facts['base now']:.0f} | **{room:.0f}** |")
        elif what == "turns":
            did["turns"] += 1
            print(f"| {time} | **turns** {facts['from']:.0f} → {facts['to']:.0f} | | | | |")
        else:
            did[what] += 1
            print(f"| {time} | {what}{' (a face is there)' if facts.get('face') else ''} | | | | |")
    print("\n" + " · ".join(f"{what} {n}" for what, n in did.most_common()))
    return did


def test():
    # The lamp's files come plain, gzip or, since 31 December, xz, all under the same name; also one still being written.
    with tempfile.TemporaryDirectory() as folder:
        name, row = f"{folder}/bus.jsonl", json.dumps({"t": FOCUS, "at": 7, "b": {"kind": "person"}}).encode() + b"\n"
        for pack in (bytes, gzip.compress, lzma.compress):
            with open(name, "wb") as file:
                file.write(pack(row * 3))
            assert list(messages(name)) == [(7, FOCUS, {"kind": "person"})] * 3, pack
        many = b"".join(b'{"t": "%s", "at": %d, "b": {}}\n' % (FOCUS.encode(), n * n * 7919) for n in range(5000))
        for pack in (gzip.compress, lzma.compress):
            with open(name, "wb") as file:
                file.write(pack(many)[:-40])
            list(messages(name))
    names = ["base_yaw", "elbow"]

    def play(looks, letting_go=False):
        """A thing at 20 degrees, the head at rest at 0; it goes there after each look."""
        rows, base, at = [], 0.0, 1_000_000
        for n, room in enumerate(looks):
            for tick in range(20):
                rows.append((at + tick * 50, JOINTS, {"name": names, "position": [math.radians(base), 0.1]}))
            rows.append((at + 900, GAZE, {"face": None, "thing": {"x": (room - base) / HALF, "y": 0.0, "age_ms": 400, "look": n}}))
            to = room
            for tick in range(20):
                rows.append((at + 1000 + tick * 50, JOINTS, {"name": names, "position": [math.radians(base + (to - base) * min(tick / 10, 1)), 0.1]}))
            base, at = to, at + 2000
            if letting_go:
                rows.append((at - 50, GAZE, {"face": None}))
                for tick in range(20):
                    rows.append((at + tick * 50, JOINTS, {"name": names, "position": [math.radians(base * max(1 - tick / 10, 0)), 0.1]}))
                base, at = 0.0, at + 1000
        return sorted(rows, key=lambda one: one[0])
    told = story(play([20, 20, 20], letting_go=True))
    did = show(told, sign(told))
    assert (did["looks"], did["elsewhere than before"], did["let go"]) == (3, 0, 3) and did["turns"] >= 5, did
    told = story(play([20, -20, 20]))
    did = show(told, 1)
    assert (did["looks"], did["elsewhere than before"], did["let go"], did["turns"]) == (3, 2, 0, 3), did
    # The same, and the sums: said by one step the thing lies elsewhere; by another it was named anew.
    for steps, wants in ((("s-1", "s-1", "s-1"), (2, 0)), (("s-1", "s-2", "s-3"), (0, 2))):
        rows = play([20, -20, 20])
        rows += [(1_000_000 + n * 2000 + 850, MIND, {"at_us": 1, "attends": {"to": "thing", "step": step}}) for n, step in enumerate(steps)]
        did = sums(story(sorted(rows, key=lambda one: one[0])), 1)
        assert (did["elsewhere in the room, under the same name"], did["elsewhere in the room, under a new name"]) == wants, did
    did = sums(story(play([20, 20, 20], letting_go=True)), 1)
    assert (did["let go"], did["let go of, and a look again within 3 s"], did["elsewhere in the room, under the same name"]) == (3, 2, 0), did
    assert need([(1, MIND, {})], MIND) == [(1, MIND, {})]
    try:
        need([(1, MIND, {})], MIND, GAZE)
    except SystemExit:
        pass
    else:
        raise AssertionError("it went on without a topic it needs")
    kept = [{"by": "stream", "at_ms": at} for at in (1_000, 2_000, 9_000)] + [{"what": "part"}, {"by": "memory", "at_ms": 5_000}]
    assert [row["at_ms"] for row in need_thoughts(kept, 1_500, 10_000)] == [2_000, 9_000]
    for rows in (kept, []):
        try:
            need_thoughts(rows, 4_000, 8_000)
        except SystemExit:
            continue
        raise AssertionError("it went on without one thought in the window")
    print("\ntest: green")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--sums", action="store_true")
    ask.add_argument("--day")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to")
    ask.add_argument("files", nargs="*")
    args = ask.parse_args()
    if args.test:
        return test()
    day = args.day or datetime.datetime.now(ZONE).date().isoformat()
    ends = [datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ZONE).timestamp() * 1000 for at in (args.since, args.to)]
    rows = sorted((one for name in args.files for one in messages(name) if ends[0] <= one[0] <= ends[1]), key=lambda one: one[0])
    print(f"{dict(collections.Counter(topic for _, topic, _ in rows))}\n")
    need(rows, MIND, JOINTS)      # without `body/gaze_command` it goes by `mind/state`
    told = story(rows)
    way = sign(told)
    print("To the right in the picture is more of the base's degrees, as the body has it.\n")
    (sums if args.sums else show)(told, way)


if __name__ == "__main__":
    main()
