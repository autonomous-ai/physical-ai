#!/usr/bin/env python3
"""A face gets a new number, and the head goes out to it and back to the thing: how often on the lamp? From a day's record. No model, no name, no word.

    new_number.py [--day YYYY-MM-DD] --from HH:MM --to HH:MM FILE...      with body/gaze_command, body/joint_states, attention/focus, mind/state, world/state
    new_number.py --test

In the play (#13122, 8174666606) somebody who sits there and gets a new number every 20 s took the head off a mug and back 12 times in two minutes, and no glance of theirs did. Here each time the attention
lets go of a thing, by what it let go for (`another_thing.took_away`), and of those for somebody who came into the focus: was it *somebody more*, or as many people as `BEFORE` earlier and only the number new?
*The head turned*: the base went 10 degrees and more within three seconds.

Bar, set before the run, over ten turns or more: a new number alone is behind **half** of the head's turns away from a thing. Held: a steady number mends row 3 as well as row 4. Missed: it is what the table shows as the largest.
"""
import argparse, bisect, collections, datetime, pathlib, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import another_thing as an  # noqa: E402
import one_thing as ot  # noqa: E402

BEFORE = 2_000      # ms
FOCUS, NUMBER, MORE = "somebody else came into the focus", "a new number, as many people as before", "somebody more came into the focus"


def count(rows):
    turns = [at for at, what, _ in ot.story(rows) if what == "turns"]
    worlds = [(at, [one.get("track") for one in body.get("people") or []]) for at, topic, body in rows if topic == an.WORLD]
    times = [at for at, _ in worlds]
    focus = [(at, body.get("track")) for at, topic, body in rows if topic == ot.FOCUS]
    said = [at for at, _ in focus]

    def people(at):
        n = bisect.bisect_right(times, at) - 1
        return worlds[n][1] if n >= 0 else []
    out = collections.Counter()
    for at, why in an.took_away(rows):
        if why == FOCUS:
            n = bisect.bisect_right(said, at) - 1
            before, now, who = people(at - BEFORE), people(at), focus[n][1] if n >= 0 else None
            if who not in before:
                why = MORE if len(now) > len(before) else NUMBER
            else:
                why = "somebody it had there already came into the focus"
        n = bisect.bisect_left(turns, at)
        out[why, n < len(turns) and turns[n] - at <= 3_000] += 1
    return out


def show(out, hours):
    print("| what took the head off the thing | times | an hour | the head turned |\n|---|---:|---:|---:|")
    for why, times in collections.Counter({why: sum(n for (one, _), n in out.items() if one == why) for why in {why for why, _ in out}}).most_common():
        print(f"| {why} | {times} | {times / hours:.0f} | {out[why, True]} |")
    turned = sum(n for (_, did), n in out.items() if did)
    print(f"\n- in {hours:.2f} h {turned} turns away from a thing, {out[NUMBER, True]} by a new number alone · bar half: {'too few to say' if turned < 10 else 'held' if out[NUMBER, True] * 2 >= turned else 'missed'}")


def test():
    s, base = 1000, lambda at, to: (at, ot.JOINTS, {"name": ["base_yaw"], "position": [to]})  # noqa: E731

    def world(at, *tracks):
        return at, an.WORLD, {"people": [{"track": track} for track in tracks]}

    def looks(at, on):
        return at, ot.GAZE, {"thing": {"x": 0.5, "look": at, "age_ms": 0} if on else None}
    mind = lambda at: (at, ot.MIND, {"at_us": 1, "attends": {"to": "thing", "step": "s", "since_us": 1, "at": {"x": 0.5, "y": 0.5}}})  # noqa: E731
    rows = [world(0, "a"), mind(0), looks(100, True), (3 * s, ot.FOCUS, {"track": "b", "why": "facing"}), world(3 * s, "b"), mind(3 * s - 1), looks(3 * s + 10, False), base(3 * s + 100, 0.0), base(3 * s + 200, 0.3), base(3 * s + 300, 0.3),
            looks(5 * s, True), mind(8 * s - 1), world(8 * s, "b", "c"), (8 * s, ot.FOCUS, {"track": "c", "why": "facing"}), looks(8 * s + 10, False), looks(10 * s, True),
            mind(12 * s - 1), (12 * s, ot.FOCUS, {"track": "b", "why": "facing"}), looks(12 * s + 10, False), looks(13 * s, True), mind(14 * s), world(14 * s, "b") , (14 * s, an.WORLD, {"conversation_open": True}), looks(14 * s + 10, False)]
    out = count(rows)
    assert out == {(NUMBER, True): 1, (MORE, False): 1, ("somebody it had there already came into the focus", False): 1, ("a talk is open", False): 1}, out
    show(out, 0.1)
    print("test: green")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser()
    ask.add_argument("--day")
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", required=True)
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    day = args.day or datetime.datetime.now(ot.ZONE).date().isoformat()
    ends = [datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ot.ZONE).timestamp() * 1000 for at in (args.since, args.to)]
    rows = sorted((one for name in args.files for one in ot.messages(name, (an.WORLD,)) if ends[0] <= one[0] <= ends[1]), key=lambda one: one[0])
    show(count(rows), max(rows[-1][0] - rows[0][0], 1) / 3.6e6 if rows else 1)


if __name__ == "__main__":
    main()
