#!/usr/bin/env python3
"""Why the head turned to somebody (`pai-attention`), from a day's record: by reason, by what the room was like, to and fro, and what would be left if it
turned to nobody but who calls, comes or is turned to it while people are busy with each other. No model is asked and nothing is written; it prints counts alone.

    python3 -B -I why_it_turned.py --from 16:00 [--to 18:17] [--day YYYY-MM-DD] FILE...
    python3 -B -I why_it_turned.py --test

FILE: `bus.jsonl` ({"t", "at", "b"} a line) or `pai-bus record` ({"header", "payload_b64"}), packed or not. Of it: `act/request`, `attention/focus`,
`call/verdict`, `world/state`.

*Busy with each other*: `world/state` says `room: busy` (three lines in a minute that weren't for the lamp; it ends by itself) and no conversation is open.
*To and fro*: the turn before went to somebody else, and the one before that to this one, both within five seconds. *Came*: `here.someone` turned true in
the three seconds before. *Turned to it*: `people[].facing` of whom it turned to. A turn's line is *for the lamp* by the last settled word on it.

First run (28 Dec, 19:14, of 16:00 to 18:17): 668 turns, 434 of them in the busy room and 209 in an open talk with it. With the first way 335 go, 6 of
them for the lamp, and 146 an hour are left: missed. Of 510 settled lines 25 were for the lamp. So the second way goes by the person and not by the room:
whoever last spoke to somebody else does so again until it is known better.

Bars, before any run:
- turns in the busy room, of those that aren't for a call or somebody who came: at least half of all, else this is not the cause
- of the turns that would go, at most 1 in 20 was for a line that was for the lamp and that nobody turned to otherwise within two seconds of its verdict
- what is left: at most 60 an hour, and at most 1 in 10 to and fro
"""
import argparse, base64, collections, datetime, gzip, json, lzma, re  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
ASK, FOCUS, VERDICT, WORLD = "act/request", "attention/focus", "call/verdict", "world/state"
TOPIC = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"')
AT = re.compile(r'"at"\s*:\s*(\d+)')
ROOM, OPEN, HERE = re.compile(r'"room"\s*:\s*"(\w+)"'), re.compile(r'"conversation_open"\s*:\s*(true|false)'), re.compile(r'"here"\s*:\s*\{[^{}]*?"someone"\s*:\s*(true|false)')


PEOPLE, DECODE = re.compile(r'"people"\s*:\s*(?=\[)'), json.JSONDecoder().raw_decode


def world(text):
    found = PEOPLE.search(text)
    people = DECODE(text, found.end())[0] if found else []
    faces = {one["track"] for one in people if isinstance(one, dict) and one.get("facing") and one.get("track")}
    room, open_, here = ROOM.search(text), OPEN.search(text), HERE.search(text)
    return {"room": room and room[1], "open": bool(open_ and open_[1] == "true"), "here": here and here[1] == "true", "facing": faces}


def messages(name):
    with open(name, "rb") as plain:
        first = plain.read(6)
    with (gzip.open if first[:2] == b"\x1f\x8b" else lzma.open if first == b"\xfd7zXZ\0" else open)(name, "rt", errors="replace") as lines:
        try:
            for text in lines:
                found = TOPIC.search(text[:600]) or TOPIC.search(text[-300:])
                if not found or found[1] not in (ASK, FOCUS, VERDICT, WORLD):
                    continue
                try:
                    at = AT.search(text[:200]) or AT.search(text[-200:])
                    if found[1] == WORLD and '"payload_b64"' not in text and at:
                        yield int(at[1]), WORLD, world(text)
                        continue
                    one = json.loads(text)
                    if "payload_b64" in one:
                        body = base64.b64decode(one["payload_b64"]).decode()
                        yield one["header"]["at_unix_ms"], found[1], world(body) if found[1] == WORLD else json.loads(body)
                    elif "b" in one:
                        yield one["at"], one["t"], one["b"]
                except (ValueError, KeyError, TypeError):
                    yield 0, None, None
        except EOFError:        # one still being written
            pass


def read(rows):
    """Every turn it asked for, with how things were then; and what became of the lines."""
    turns, to_it, bad = [], {}, 0
    now, track, came_at = {"room": None, "open": False, "here": None, "facing": set()}, None, None
    for at, topic, body in rows:
        if topic is None:
            bad += 1
        elif topic == WORLD:
            if body["here"] and now["here"] is False:
                came_at = at
            now = body
        elif topic == FOCUS:
            track = body.get("track")
            # The focus is told in the same step as its turn, before or behind it.
            if turns and turns[-1]["to"] is None and at - turns[-1]["at"] < 300:
                turns[-1]["to"] = track
                turns[-1]["facing"] = track in now["facing"]
        elif topic == VERDICT:
            if body.get("settled"):
                halts = body.get("kind") in ("stop", "pause")
                to_it[body.get("line")] = (bool((body.get("called") or {}).get("open")) or halts, at)
        elif body.get("from") == "attention" and (body.get("action") or {}).get("what") == "look":
            args = body["action"].get("args") or {}
            turns.append({"at": at, "why": args.get("why"), "line": args.get("line"), "to": track, "busy": now["room"] == "busy" and not now["open"],
                          "open": now["open"], "facing": track in now["facing"], "came": came_at is not None and at - came_at <= 3000})
            came_at = None      # turned to once for having come
    return turns, to_it, bad


def to_and_fro(turns):
    found = 0
    for a, b, c in zip(turns, turns[1:], turns[2:]):
        found += a["to"] is not None and a["to"] == c["to"] != b["to"] and c["at"] - a["at"] <= 5000
    return found


def stays(turn):
    """Whether it would still turn: to who calls, came or is turned to it, and to anybody outside a busy room (`Attention::reason`)."""
    return not turn["busy"] or turn["why"] == "called" or turn["came"] or turn["facing"]


def others_talk(turns, to_it):
    """Of each turn, whether the last line of theirs that was settled by then was for somebody else, by the lines it had turned to them for."""
    lines, found = collections.defaultdict(list), []
    for one in turns:
        known = [(at, was) for was, at in (to_it[line] for line in lines[one["to"]] if line in to_it) if at < one["at"]]
        found.append(bool(known) and not max(known)[1])
        if one["line"]:
            lines[one["to"]].append(one["line"])
    return found


def show(turns, to_it, bad, hours):
    print(f"{len(turns)} turns in {hours:.1f} h, {len(turns) / hours:.0f} an hour; {bad} messages not read\n")
    how = lambda one: "a talk with it is open" if one["open"] else "busy with each other" if one["busy"] else "neither"  # noqa: E731
    table = collections.Counter((one["why"], how(one)) for one in turns)
    rooms = ("a talk with it is open", "busy with each other", "neither")
    print("| why | " + " | ".join(rooms) + " |\n|---|" + "---:|" * 3)
    for why in ("called", "heard", "speaking", "facing", "arrived", None):
        if any(table[why, room] for room in rooms):
            print(f"| {why} | " + " | ".join(str(table[why, room]) for room in rooms) + " |")
    fro = to_and_fro(turns)
    print(f"\n- to and fro within five seconds: {fro} of {len(turns)}")
    lines = [to_it[one["line"]][0] for one in turns if one["line"] in to_it]
    print(f"- turns with a line that was settled: {len(lines)}, for the lamp {sum(lines)}")
    bar = lambda ok: "held" if ok else "**missed**"  # noqa: E731
    talks = others_talk(turns, to_it)
    sound = [one["why"] in ("heard", "speaking") for one in turns]
    ways = {
        "in a busy room only who calls, comes or is turned to it": [stays(one) for one in turns],
        "and nobody for a line, in any room, whose last one was for somebody else, unless turned to it": [
            stays(one) and not (one_sound and talk and not one["facing"]) for one, one_sound, talk in zip(turns, sound, talks)],
        "the same, turned to it or not": [stays(one) and not (one_sound and talk) for one, one_sound, talk in zip(turns, sound, talks)],
    }
    for way, keep in ways.items():
        goes = [one for one, kept in zip(turns, keep) if not kept]
        left = [one for one, kept in zip(turns, keep) if kept]
        lost = 0
        for one in goes:
            was_for_it, at = to_it.get(one["line"], (False, 0))
            lost += was_for_it and not any(at - 1000 <= other["at"] <= at + 2000 for other in left)
        print(f"\n**{way}**\n- goes: {len(goes)} of {len(turns)} · bar at least half: {bar(len(goes) * 2 >= len(turns))}")
        print(f"- of these for a line to the lamp, with no other turn near its verdict: {lost} · bar at most 1 in 20: {bar(lost * 20 <= len(goes))}")
        print(f"- left: {len(left)}, {len(left) / hours:.0f} an hour · bar at most 60: {bar(len(left) <= 60 * hours)}")
        print(f"- of these to and fro: {to_and_fro(left)} · bar at most 1 in 10: {bar(to_and_fro(left) * 10 <= len(left))}")
        print("- left by reason: " + ", ".join(f"{why} {n}" for why, n in collections.Counter(one["why"] for one in left).most_common()))


def test():
    world_of = lambda room, open_, here, *facing: {"room": room, "open": open_, "here": here, "facing": set(facing)}  # noqa: E731
    ask = lambda why, line=None: {"from": "attention", "action": {"what": "look", "args": {"why": why, "line": line}}}  # noqa: E731
    say = lambda line, open_, kind=None: {"line": line, "settled": True, "called": {"open": open_}, "kind": kind}  # noqa: E731
    rows = [(0, WORLD, world_of("quiet", False, False)), (100, FOCUS, {"track": "a"}), (101, ASK, ask("arrived")), (5000, WORLD, world_of("busy", False, True)),
            (6000, FOCUS, {"track": "a"}), (6001, ASK, ask("arrived")), (7000, FOCUS, {"track": "b"}), (7001, ASK, ask("heard", "l-1")), (9000, FOCUS, {"track": "a"}),
            (9001, ASK, ask("speaking")), (9500, VERDICT, say("l-1", False)), (20000, ASK, ask("heard", "l-2")), (21000, VERDICT, say("l-2", True)),
            (40000, ASK, ask("heard", "l-3")), (41000, VERDICT, say("l-3", True)), (41100, ASK, ask("called", "l-3")), (0, None, None)]
    turns, to_it, bad = read(rows)
    assert bad == 1 and [stays(one) for one in turns] == [True, True, False, False, False, False, True], [stays(one) for one in turns]
    assert to_and_fro(turns) == 1 and to_it["l-1"][0] is False
    text = json.dumps({"at": 5, "t": WORLD, "b": {"room": "busy", "conversation_open": True, "here": {"since_us": 1, "someone": True},
                                                        "people": [{"track": "a", "facing": True}, {"track": "b", "facing": False}]}})
    assert world(text) == world_of("busy", True, True, "a")
    busy = [(0, WORLD, world_of("busy", False, True, "b")), (9000, FOCUS, {"track": "a"}), (9001, ASK, ask("heard")), (9900, FOCUS, {"track": "b"}), (9901, ASK, ask("heard"))]
    assert [stays(one) for one in read(busy)[0]] == [False, True]
    talk = [(0, WORLD, world_of("quiet", True, True))]
    for n in range(4):
        talk += [(n * 5000 + 1, FOCUS, {"track": "a"}), (n * 5000 + 2, ASK, ask("heard", f"t-{n}")), (n * 5000 + 3000, VERDICT, say(f"t-{n}", n == 2))]
    turns_of, words, _ = read(talk)
    assert others_talk(turns_of, words) == [False, True, True, False]
    show(turns, to_it, bad, 1.0)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--from", dest="since")
    parser.add_argument("--to", default="23:59")
    parser.add_argument("--day", default=None)
    parser.add_argument("--test", action="store_true")
    parser.add_argument("files", nargs="*")
    args = parser.parse_args()
    if args.test:
        return test()
    day = datetime.date.fromisoformat(args.day) if args.day else datetime.datetime.now(ZONE).date()
    at = lambda clock: datetime.datetime.combine(day, datetime.time.fromisoformat(clock), ZONE).timestamp() * 1000  # noqa: E731
    since, until = at(args.since), at(args.to)
    rows = [row for name in args.files for row in messages(name) if row[1] is None or since <= row[0] <= until]
    rows.sort(key=lambda row: row[0])
    turns, to_it, bad = read(rows)
    seen = [row[0] for row in rows if row[1] == FOCUS]
    show(turns, to_it, bad, max((seen[-1] - seen[0]) / 3_600_000, 0.01) if seen else 0.01)


if __name__ == "__main__":
    main()
