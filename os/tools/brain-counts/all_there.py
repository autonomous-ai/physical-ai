#!/usr/bin/env python3
"""Does this record have every topic that the counts ask for? To be run in the first minutes of a recording, and not once it's over: the hour alone of 30 Dec had no `mind/state`, `body/gaze_command` and `body/now` in it, and four counts printed noughts over nothing (Light on #13165).
No model, no payload is read: topics and times alone.

    all_there.py [--want TOPIC,TOPIC,...] FILE...
    all_there.py --list         all of them in one line, for the recorder
    all_there.py --test

*Steady*: said again and again as long as its program runs, by its own declaration (`every` in `pai-msgs`) or with each look or thought; missing or long silent, that's a hole in the record or a program that's down, and needs somebody now.
*Only as something happens*: a line, a touch, a forget. None yet says nothing; whether the recorder listens for it only its own list says.
"""
import collections, datetime, gzip, re, sys  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
STEADY = "act/now air/state attention/focus body/gaze_command body/joint_states body/now body/posture controls/touch_state ears/classes gate/hold gate/senses humans/faces/tracked mind/state schedule/due talk/state thought/step voice/state world/doing world/state".split()
EVENTS = "act/progress act/request act/turns body/hand call/pause call/verdict controls/pet controls/touch hearing/line hearing/turn light/show gate/mute/done hearing/word memory/forgot memory/forgot_one mind/decision name/heard speaker/played stop/heard stop/settled tasks/progress voice/line voice/saying world/events".split()
# What can't be missing once the other is there: the morning copy of 30 Dec had 820 `voice/saying` and no `voice/line` (core-loop-m2).
WITH = {"voice/line": "voice/saying", "speaker/played": "voice/saying", "call/verdict": "hearing/line", "act/progress": "act/request", "act/turns": "act/request", "controls/touch": "controls/pet", "mind/decision": "voice/saying"}
TOPIC = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"')
AT = re.compile(r'"(?:at|at_unix_ms)"\s*:\s*(\d{13})')
SILENT_S = 60


def read(name):
    """(topic, ms) of each message; packed or not, also one that's still being written."""
    with open(name, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(name, "rt", errors="replace") as lines:
        try:
            for text in lines:
                topic = TOPIC.search(text[:600]) or TOPIC.search(text[-300:])
                at = AT.search(text[:600]) or AT.search(text[-300:])
                if topic and at:
                    yield topic[1], int(at[1])
        except EOFError:
            pass


def show(rows, want):
    count, last, gap, first, end = collections.Counter(), {}, collections.Counter(), None, None
    for topic, at in rows:
        first, end = min(first or at, at), max(end or at, at)
        gap[topic] = max(gap[topic], at - last.get(topic, at))
        count[topic], last[topic] = count[topic] + 1, max(at, last.get(topic, at))
    if first is None:
        print("**nothing in it at all**")
        return ["all"]
    clock = lambda ms: f"{datetime.datetime.fromtimestamp(ms / 1000, ZONE):%H:%M:%S}"  # noqa: E731
    minutes = (end - first) / 60_000
    print(f"{clock(first)} to {clock(end)}, {minutes:.1f} min, {len(count)} topics\n")
    missing = [topic for topic in STEADY if topic in want and not count[topic]]
    silent = [topic for topic in STEADY if topic in want and count[topic] and max(gap[topic], end - last[topic]) > SILENT_S * 1000]
    odd = [topic for topic, other in WITH.items() if topic in want and not count[topic] and count[other] >= 5]
    print("- **missing, though what goes with it is there: " + (", ".join(f"{topic} ({WITH[topic]} {count[WITH[topic]]} times)" for topic in odd) + ". Somebody now, please**" if odd else "none**"))
    print("- **missing, and it's said steadily: " + (", ".join(missing) + ". Somebody now, please**" if missing else "none**"))
    print("- silent for over a minute at some time: " + (", ".join(f"{topic} {max(gap[topic], end - last[topic]) / 1000:.0f} s" for topic in silent) or "none"))
    print("- only as something happens, and none so far: " + (", ".join(topic for topic in sorted(want) if topic not in STEADY and topic not in odd and not count[topic]) or "none"))
    print("\n| there | a minute |\n|---|---:|")
    for topic in sorted(want):
        if count[topic]:
            print(f"| {topic} | {count[topic] / max(minutes, 0.1):.1f} |")
    return missing + odd


def test():
    import tempfile, os, json  # noqa: E401
    zero = 1_798_000_000_000
    rows = [(topic, zero + s * 1000) for s in range(300) for topic in STEADY]
    assert show(rows, {*STEADY, *EVENTS}) == []
    assert show([row for row in rows if row[0] not in ("mind/state", "body/now")], {*STEADY, *EVENTS}) == ["body/now", "mind/state"]
    assert show([row for row in rows if row[0] != "mind/state"], {"world/state", "hearing/line"}) == [], "only what is asked for"
    assert show([*rows, *(("voice/saying", zero + s * 1000) for s in range(9)), ("speaker/played", zero), ("mind/decision", zero)], {*STEADY, *EVENTS}) == ["voice/line"]
    assert show([], set(STEADY)) == ["all"]
    with tempfile.TemporaryDirectory() as folder:
        plain, packed = os.path.join(folder, "a"), os.path.join(folder, "b")
        lines = [json.dumps({"at": zero, "t": "world/state", "b": {"topic": "no/topic"}}), json.dumps({"header": {"topic": "hearing/line", "at_unix_ms": zero + 5}, "payload_b64": "x" * 900})]
        open(plain, "w").write("\n".join(lines))
        with gzip.open(packed, "wt") as out:
            out.write("\n".join(lines))
        cut = open(packed, "rb").read()[:-9]
        assert list(read(plain)) == list(read(packed)) == [("world/state", zero), ("hearing/line", zero + 5)]
        open(packed, "wb").write(cut)
        list(read(packed))       # one still being written
    print("\ntest: green")


def main():
    args = sys.argv[1:]
    if "--test" in args:
        return test()
    if "--list" in args:
        return print(" ".join(sorted({*STEADY, *EVENTS})))
    want = {*STEADY, *EVENTS}
    if args and args[0] == "--want":
        want, args = set(args[1].split(",")), args[2:]
    if not args:
        raise SystemExit(__doc__)
    raise SystemExit(1 if show((row for name in args for row in read(name)), want) else 0)


if __name__ == "__main__":
    main()
