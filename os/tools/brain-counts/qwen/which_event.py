#!/usr/bin/env python3
"""Ten of the 89 thoughts of 31 December, 9:45 to 10:45, were begun by an "event" (`what_began.py`). Which was it, and had the lamp caused it itself, as with the places its own head had turned to? (Quiet 2 on #13331, 8246663292.)
From the lamp's own record; no model is asked, and no word of anybody's is printed, only our own names.

    which_event.py RECORD --from "2026-12-31 09:45" --to "2026-12-31 10:45" --bus FILE...      world/events act/progress voice/state
    which_event.py --test

Which it was the program says itself, beside the thought (`events`). When it began to be so stands on `world/events`, up to 30 s before the thought. **The lamp's own doing,** by what it did just then:
- a bang or a laugh (`sudden_sound`, `laughed`): its voice sounded, or it moved, then or up to a second before;
- somebody who came, went or was known (`arrived`, `left`, `known`): its head was turning, then or up to three seconds before. *It may be chance; a person does come while it moves. So it's the most there can be, and no proof;*
- work that ended (`task_ended`): always its own work, so it has a row of its own and isn't counted: somebody waits for it as often as not.
A thought with several events counts as the lamp's own only if all of them are, as each begins one by itself. `joined`, `another` and what was lost aren't on `world/events`: not known.

**Bar, set before any run (Reviewer 5, 31 December, 13:42):** five an hour and more that are all the lamp's own are worth a look at that event; fewer, and it's left alone. Could those not known bring it to five: no verdict."""
import collections, json, pathlib, sys, tempfile  # noqa: E401

import what_it_sees as sees
from what_it_sees import with_me

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "restless"))
import real_talk  # noqa: E402

SOUNDS, PEOPLE, WORK = {"sudden_sound", "laughed"}, {"arrived", "left", "known"}, {"task_ended"}
NOT_THERE = {"joined", "another", "one was lost", "the world began anew"}
OWN, NOT, UNKNOWN, ITS_WORK = "the lamp's own", "not its own", "not known", "its work had ended"
BEFORE_MS, SOUND_MS, HEAD_MS, WORTH, HOUR_MS = 30_000, 1_000, 3_000, 5, 3_600_000


def read(files):
    """([when told, kind, when it began], [[from, to] of each move], [[from, to] of each time the voice sounded]), all in ms."""
    real_talk.WANTED = ("world/events", "act/progress", "voice/state")
    events, moves, voice, open_, since, topics = [], [], [], {}, None, set()
    for at, topic, body in sorted((row for name in files for row in real_talk.rows(name)), key=lambda row: row[0]):
        topics.add(topic)
        if topic == "world/events":
            events.append((at, body.get("kind"), at - max(0, body["at_us"] - body["since_us"]) / 1_000 if body.get("since_us") and body.get("at_us") else at))
        elif topic == "voice/state":
            sounds = body.get("state") == "speaking"
            if sounds and since is None:
                since = at
            elif not sounds and since is not None:
                voice.append([since, at])
                since = None
        elif str(body.get("what", "")).startswith(("move.", "look.")):
            if body.get("status") == "started":
                open_[body.get("id")] = move = [at, at + 20_000]     # The longest look takes nine seconds; an end that was lost holds nothing for good.
                moves.append(move)
            elif body.get("status") in ("done", "stopped", "failed") and body.get("id") in open_:
                open_.pop(body["id"])[1] = at
    if since is not None:
        voice.append([since, since + 20_000])
    if lacking := {"world/events", "act/progress", "voice/state"} - topics:
        raise SystemExit("NO RESULT: not in this recording: " + ", ".join(sorted(lacking)))
    return events, moves, voice


def begun_by_events(folder):
    """[(when asked, its events)] of each whole thought that an event began."""
    asked, out = {}, []
    for row in with_me.rows(folder):
        facts = row.get("facts") or {}
        if row.get("by") != "stream":
            continue
        if row.get("what") == "asked" and facts.get("round") == 1 and facts.get("cause") in ("clock", "change") and facts.get("new") == "event":
            asked[row.get("id")] = (row["at_ms"], tuple(facts.get("events") or ()))
        elif row.get("what") == "answered" and row.get("id") in asked:
            one = asked.pop(row["id"])
            if facts.get("ended") == "whole":
                out.append(one)
    return sorted(out)


def whose(kind, at, events, moves, voice):
    if kind in WORK:
        return ITS_WORK
    if kind not in SOUNDS | PEOPLE:
        return UNKNOWN if kind in NOT_THERE else NOT
    began = next((began for told, name, began in reversed(events) if name == kind and at - BEFORE_MS <= told <= at + 200), None)
    if began is None:
        return UNKNOWN
    near = lambda spans, most: any(since <= began <= until + most for since, until in spans)  # noqa: E731
    own = near(voice, SOUND_MS) or near(moves, SOUND_MS) if kind in SOUNDS else near(moves, HEAD_MS)
    return OWN if own else NOT


def count(thoughts, events, moves, voice):
    """[(the events, whose each was, whose the thought is)]"""
    out = []
    for at, kinds in thoughts:
        each = tuple(whose(kind, at, events, moves, voice) for kind in kinds) or (UNKNOWN,)
        # One that isn't its own begins the thought without the others.
        out.append((kinds or ("no name beside it",), each, next(one for one in (NOT, ITS_WORK, UNKNOWN, OWN) if one in each)))
    return out


def tell(found, hours):
    print(f"{len(found)} whole thoughts begun by an event\n\n| the event | {OWN} | {NOT} | {ITS_WORK} | {UNKNOWN} |\n|---|---:|---:|---:|---:|")
    by = collections.Counter((kind, one) for kinds, each, _ in found for kind, one in zip(kinds, each))
    for kind in sorted({kind for kind, _ in by}, key=lambda kind: -sum(n for (name, _), n in by.items() if name == kind)):
        print(f"| {kind} | " + " | ".join(str(by[kind, one]) for one in (OWN, NOT, ITS_WORK, UNKNOWN)) + " |")
    whole = collections.Counter(one for *_, one in found)
    print("\nBy thoughts: " + " · ".join(f"{one} {whole[one]}" for one in (OWN, NOT, ITS_WORK, UNKNOWN)))
    said = "WORTH A LOOK" if whole[OWN] >= WORTH * hours else "no verdict" if whole[OWN] + whole[UNKNOWN] >= WORTH * hours else "leave it"
    print(f"\n**{whole[OWN]} in {hours:g} h by nothing but the lamp's own doing; {WORTH} an hour are worth a look: {said}**")
    return said


def test():
    def play(steps, events=(), acts=(), voice=()):
        rows, bus = [], [(0, "world/events", {"kind": "facing", "at_us": 1}), (0, "act/progress", {"what": "say"}), (0, "voice/state", {"state": "resting"})]
        for n, (at, kinds, *ended) in enumerate(steps):
            rows += [{"by": "stream", "id": f"s-{n}", "what": "asked", "at_ms": at * 1_000, "facts": {"round": 1, "cause": "change", "new": "event", "events": kinds}},
                     {"by": "stream", "id": f"s-{n}", "what": "answered", "at_ms": at * 1_000 + 900, "facts": {"ended": ended[0] if ended else "whole"}}]
        rows.append({"by": "stream", "id": "other", "what": "asked", "at_ms": 5, "facts": {"round": 1, "cause": "clock", "new": "a place", "events": []}})
        rows.append({"by": "stream", "id": "other", "what": "answered", "at_ms": 6, "facts": {"ended": "whole"}})
        bus += [(told, "world/events", {"kind": kind, "at_us": int(told * 1e6) + 9, "since_us": int(began * 1e6) + 9}) for told, kind, began in events]
        for n, (what, since, until) in enumerate(acts):
            bus += [(since, "act/progress", {"id": n, "what": what, "status": "started"})] + ([(until, "act/progress", {"id": n, "what": what, "status": "done"})] if until else [])
        for since, until in voice:
            bus += [(since, "voice/state", {"state": "speaking"}), (until, "voice/state", {"state": "resting"})]
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
            file = pathlib.Path(folder, "bus.jsonl")
            file.write_text("\n".join(json.dumps({"t": topic, "at": int(at * 1_000), "b": body}) for at, topic, body in bus))
            return count(begun_by_events(folder), *read([str(file)]))

    one = lambda *given, **more: [of for *_, of in play(*given, **more)]  # noqa: E731
    bang = [(100, ["sudden_sound"])]
    assert one(bang, [(99, "sudden_sound", 98)], voice=[(90, 97.5)]) == [OWN] and one(bang, [(99, "sudden_sound", 98)], voice=[(90, 96)]) == [NOT]
    assert one(bang, [(99, "sudden_sound", 98)], [("move.nod", 97, 99)]) == [OWN] and one(bang, [(99, "sudden_sound", 98)], [("move.nod", 98.5, 99)]) == [NOT], "what begins behind it is no cause"
    assert one(bang, [(60, "sudden_sound", 60)]) == [UNKNOWN] == one(bang), "an older one isn't it"
    # It is told a minute after the last sign, and it's that sign that counts.
    left = [(200, ["left"])]
    assert one(left, [(199, "left", 120)], [("move.fold", 116, 118)]) == [OWN] and one(left, [(199, "left", 120)], [("move.fold", 197, 199)]) == [NOT]
    assert one(left, [(199, "left", 120)], voice=[(110, 125)]) == [NOT], "its voice sends nobody away"
    assert one([(100, ["task_ended"]), (150, ["unmuted"]), (200, ["joined"]), (250, [])]) == [ITS_WORK, NOT, UNKNOWN, UNKNOWN]
    assert one([(100, ["sudden_sound", "arrived"])], [(99, "sudden_sound", 98), (99, "arrived", 90)], [("move.nod", 97, 99)]) == [NOT], "it would have begun by the other"
    assert one([(100, ["sudden_sound"], "cut")], [(99, "sudden_sound", 98)]) == []
    assert one(bang, [(99, "sudden_sound", 98)], [("move.nod", 70, None)]) == [NOT], "an end that was lost holds nothing for good"
    own, not_, lost = (("sudden_sound",), (OWN,), OWN), (("sudden_sound",), (NOT,), NOT), (("joined",), (UNKNOWN,), UNKNOWN)
    assert [tell(found, 1) for found in ([own] * 5, [own] * 4 + [not_] * 9, [own] * 4 + [lost])] == ["WORTH A LOOK", "leave it", "no verdict"] and tell([own] * 5, 2) == "leave it"
    with tempfile.TemporaryDirectory() as folder:
        file = pathlib.Path(folder, "bus.jsonl")
        file.write_text(json.dumps({"t": "act/progress", "at": 1, "b": {"what": "say"}}))
        try:
            read([str(file)])
        except SystemExit as why:
            assert "voice/state, world/events" in str(why)
        else:
            raise AssertionError("a recording without the events counts as none")
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if len(sys.argv) < 8 or sys.argv[1].startswith("-") or "--bus" not in sys.argv:
        raise SystemExit(__doc__)
    since, until = sees.clock("--from", None), sees.clock("--to", None)
    found = [one for one in begun_by_events(sys.argv[1]) if since <= one[0] < until]
    if not found:
        raise SystemExit("NO RESULT: not one thought begun by an event in that time")
    tell(count(found, *read(sys.argv[sys.argv.index("--bus") + 1:])), (until - since) / HOUR_MS)


if __name__ == "__main__":
    main()
