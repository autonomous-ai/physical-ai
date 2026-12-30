#!/usr/bin/env python3
"""How steady what the eyes say of a near face is, and how often the lamp's attention jumps for one look (`pai-attention`). For `tests/kinds.rs`, which
plays with eyes that are said to be so poor: the figures there were guesses.

    python3 -B -I how_steady.py [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] FILE...
    python3 -B -I how_steady.py --test

FILE: `bus.jsonl` ({"t", "at", "b"} a line) or `pai-bus record` ({"header", "payload_b64"}), packed or not; of it `humans/faces/tracked` and `attention/focus`. Of each three looks in a row (at most `NEXT` apart) at one near face: whether
the one in the middle says otherwise than both beside it, that it is turned to the lamp, or not; and whether it misses the face. Of the focus: that it
goes to somebody else, or to nobody, and is back within `BACK`. Counts alone, no id.
"""
import argparse, base64, collections, datetime, gzip, json, re  # noqa: E401

TOPIC = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"')
FACES, FOCUS = "humans/faces/tracked", "attention/focus"
NEXT, BACK, NEAR = 600, 1500, 0.10
ZONE = datetime.timezone(datetime.timedelta(hours=7))


def messages(name):
    with open(name, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(name, "rt", errors="replace") as lines:
        try:
            for text in lines:
                found = TOPIC.search(text[:600]) or TOPIC.search(text[-300:])
                if not found or found[1] not in (FACES, FOCUS):
                    continue
                try:
                    one = json.loads(text)
                except ValueError:
                    continue
                if "payload_b64" in one:
                    yield one["header"]["at_unix_ms"], found[1], json.loads(base64.b64decode(one["payload_b64"]))
                elif "b" in one:
                    yield one["at"], one["t"], one["b"]
        except EOFError:        # one still being written
            pass


def turned(face):
    return face.get("looking") if face.get("looking") is not None else face.get("facing")


def steady(looks):
    """`looks`: (ms, {id: turned to it, or None}) of the near faces."""
    did = collections.Counter()
    for (a_at, a), (b_at, b), (c_at, c) in zip(looks, looks[1:], looks[2:]):
        if b_at - a_at > NEXT or c_at - b_at > NEXT:
            continue
        for name in a.keys() & c.keys():
            if name not in b:
                did["missed in one look"] += 1
                did["looks"] += 1
                continue
            did["looks"] += 1
            if a[name] is not c[name] or a[name] is None:
                continue
            side = "turned to it" if a[name] else "turned away"
            did[side] += 1
            if b[name] is None:
                did[f"{side}: can't tell for one look"] += 1
            elif b[name] is not a[name]:
                did[f"{side}: the other way for one look"] += 1
    return did


def jumps(focus):
    """`focus`: (ms, track or None), as it is said."""
    changes, did = [], collections.Counter()
    for at, track in focus:
        if not changes or changes[-1][1] != track:
            changes.append((at, track))
    for (_, a), (b_at, b), (c_at, c) in zip(changes, changes[1:], changes[2:]):
        if a is not None and a == c and c_at - b_at <= BACK:
            did["to nobody and back" if b is None else "to somebody else and back"] += 1
    did["changes"] = max(len(changes) - 1, 0)
    return did


def show(did, went):
    share = lambda part, whole: f"{part} of {whole} · {100 * part / whole:.1f} in 100" if whole else "none"  # noqa: E731
    print("| a near face, look by look | |\n|---|---:|")
    print(f"| missed in one look, there in both beside it | {share(did['missed in one look'], did['looks'])} |")
    for side in ("turned to it", "turned away"):
        for what in ("the other way for one look", "can't tell for one look"):
            print(f"| {side}: {what} | {share(did[f'{side}: {what}'], did[side])} |")
    print("\n| the focus | |\n|---|---:|")
    for what in ("to nobody and back", "to somebody else and back"):
        print(f"| {what} within {BACK / 1000} s | {share(went[what], went['changes'])} changes |")


def test():
    a, b = {"f1": True}, {"f1": False}
    looks = [(n * 250, one) for n, one in enumerate([a, a, b, a, {}, a, a, {"f1": None}, a, b, b])]
    did = steady(looks)
    assert did["missed in one look"] == 1 and did["turned to it: the other way for one look"] == 1 and did["turned to it: can't tell for one look"] == 1, did
    assert steady([(0, a), (900, b), (1000, a)])["looks"] == 0, "not one behind the other"
    went = jumps([(0, "a"), (900, "a"), (1000, None), (1300, "a"), (3000, "b"), (3400, "a"), (6000, "b"), (9000, "a")])
    assert went == {"to nobody and back": 1, "to somebody else and back": 1, "changes": 6}, went
    show(did, went)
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
    ends = [datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ZONE).timestamp() * 1000 if at else None for at in (args.since, args.to)]
    looks, focus = [], []
    for name in args.files:
        for at, topic, body in messages(name):
            if ends[0] is not None and at < ends[0] or ends[1] is not None and at > ends[1]:
                continue
            if topic == FACES:
                looks.append((at, {face["id"]: turned(face) for face in body.get("faces") or [] if face["ymax"] - face["ymin"] >= NEAR}))
            elif topic == FOCUS:
                focus.append((at, body.get("track")))
    looks.sort(key=lambda one: one[0])
    focus.sort(key=lambda one: one[0])
    print(f"{len(looks)} looks, {len(focus)} words of the focus\n")
    show(steady(looks), jumps(focus))


if __name__ == "__main__":
    main()
