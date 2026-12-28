#!/usr/bin/env python3
"""Why the head goes to and fro while the lamp attends to one thing: the thing found somewhere else each time, or let go of and looked at anew? From the record of
some minutes. No model is asked, nothing is written, and no word of what the thing is is printed: times, degrees and reasons alone.

    python3 -B -I one_thing.py [--day YYYY-MM-DD] --from HH:MM --to HH:MM FILE...
    python3 -B -I one_thing.py --test

FILE: `bus.jsonl` or `pai-bus record`, packed or not; of it `body/gaze_command` (what `pai-attention` tells the body: a thing, and which look at it), `mind/state` (`attends`),
`body/joint_states` (the base, in degrees) and `attention/focus`. Without `body/gaze_command` the looks are taken from `mind/state`: each new picture with a place in it.

*In the room*: where the base pointed as the thing's picture was taken, and from there how far aside it was in it (the lens: 760 counts of the base for half the picture). One
thing that stands still has one direction in the room, however the head turns.

What each would ask for, written before the run:
- the direction in the room stays within 10 degrees, and the head goes to and fro between it and where it rests: it is let go of and taken up again (`pai-attention`, or who says `attends`)
- the direction itself jumps by more than 10 degrees from look to look: it is found somewhere else each time (`where.md`, `find.rs`)
- the direction stays, and the base goes elsewhere than there and home: the reckoning is wrong (`pai-body`, the acts team's)
"""
import argparse, base64, bisect, collections, datetime, gzip, json, math, re  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPIC = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"')
GAZE, MIND, JOINTS, FOCUS = "body/gaze_command", "mind/state", "body/joint_states", "attention/focus"
HALF = 760 * 360 / 4096         # degrees of the base for half the picture (`--gaze`)
TURNED, SAME = 10, 10


def messages(name):
    """(wall clock in ms, the writer's clock in ms or none, topic, body)"""
    with open(name, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(name, "rt", errors="replace") as lines:
        try:
            for text in lines:
                found = TOPIC.search(text[:600]) or TOPIC.search(text[-300:])
                if not found or found[1] not in (GAZE, MIND, JOINTS, FOCUS):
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
    out, held, look, step, why = [], False, None, None, None

    def found(at, x, age):
        was = then(at - age)
        out.append((at, "look", {"aside": x, "age": age, "base then": was, "base now": then(at)}))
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


def sign(told):
    """Which way of the picture the base turns to: the one by which the directions lie closer together."""
    spread = {}
    for way in (1, -1):
        rooms = sorted(facts["base then"] + way * facts["aside"] * HALF for _, what, facts in told if what == "look" and facts["base then"] is not None)
        spread[way] = rooms[len(rooms) * 9 // 10] - rooms[len(rooms) // 10] if rooms else 0
    return min(spread, key=spread.get)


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
    print("\ntest: green")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--test", action="store_true")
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
    told = story(rows)
    way = sign(told)
    print(f"To the right in the picture is {'more' if way > 0 else 'less'} of the base's degrees, as the directions lie closer together so.\n")
    show(told, way)


if __name__ == "__main__":
    main()
