#!/usr/bin/env python3
"""The lamp turns to another thing: how often, for how long it had looked at the one before, and is it another one at all? From a day's record. No model is asked, nothing is written,
and no name of a thing is printed: they are compared, and counted.

    another_thing.py RECORD [--day YYYY-MM-DD] --from HH:MM --to HH:MM BUS...       RECORD: the folder with `day.*.jsonl`; BUS: with body/gaze_command, mind/state, body/joint_states, attention/focus
    another_thing.py --test

Row 3 (#13080): of 25 large moves an hour that nobody asked for, eleven were the head going after a thing. Two mends are for one thing under one name. Each new name is a new place to look
at; this says what comes of that.

- *a new name*: a thought names a thing, and the one before had another name for what it looked at (`mind/state`'s `attends`, another `step`)
- *the same thing*: found within `SAME` degrees of where the last one lay in the room, or by more than half the same words. *Back to one before*: where one of the last ten minutes lay, or by its words
- *another*: neither
- *the head turned*: the base went `TURNED` degrees and more within three seconds after it was found
- by who was there, as the thought was told (`with_me.where`): with it, in the room, nobody

What a person would do is no number we have. So the bars are the row's own, set before any run, over what happens with somebody there:
- the head turns for a new name at most 3 times an hour: that leaves the row's twelve for all the rest. Held, and nothing is built
- missed, and **more than half of those turns are for the same thing or back to one before:** then what is missing is that it knows what it looked at, in its page. Else it wanders among things it hasn't
  seen, and that is the thinking's own, to be asked about and not forbidden
Under ten turns nothing is said.
"""
import argparse, bisect, collections, datetime, pathlib, re, sys  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "with-me")]
import one_thing as ot  # noqa: E402
import with_me  # noqa: E402

LATELY = 600_000        # ms
NAMED = re.compile(r"^attending:\s*(?:a |the )?thing\s*[,:]\s*(.+)$", re.I | re.M)
SMALL = set("a an the of on in at to by with and or its their his her my your that this near beside behind under over front left right side edge".split())
WHERE = ("with me", "in the room", "nobody", "not known")


def bag(name):
    return frozenset(re.findall(r"[a-z']+", name.lower())) - SMALL


def alike(one, other):
    return bool(one and other) and len(one & other) * 2 > len(one | other)


def names(rows):
    """Of each thought that named a thing: its words, and who was there."""
    facts, kept = {}, {}
    for row in rows:
        if row.get("by") != "stream":
            continue
        if row.get("what") == "facts":
            facts[row["id"]] = with_me.of(row, "words", "world")
        elif row.get("what") == "answered":
            world = facts.pop(row.get("id"), None)
            if named := NAMED.search(with_me.of(row, "words", "text") or ""):
                kept[row["id"]] = bag(named[1]), with_me.where(world) if world else "not known"
    return kept


def turns_of(told):
    return [(at, abs(facts["to"] - facts["from"])) for at, what, facts in told if what == "turns"]


def count(told, way, known):
    """`told`: `one_thing.story`; `known`: `names`."""
    turns, seen, out = turns_of(told), collections.deque(), []
    began = [at for at, _ in turns]
    last = None                 # step, room, words, since when
    for at, what, facts in told:
        if what != "look" or facts["base then"] is None:
            continue
        room, step = facts["base then"] + way * facts["aside"] * ot.HALF, facts["of"]
        words, there = known.get(step, (frozenset(), "not known"))
        if last is None or step != last[0]:
            while seen and at - seen[0][0] > LATELY:
                seen.popleft()
            if last is not None:
                near = abs(room - last[1]) <= ot.SAME
                back = any(abs(room - other) <= ot.SAME or alike(words, had) for _, other, had in seen)
                n = bisect.bisect_left(began, at)
                turned = n < len(turns) and began[n] - at <= 3000
                kind = "the same thing" if near or alike(words, last[2]) else "back to one before" if back else "another"
                out.append({"kind": kind, "turned": turned, "there": there, "looked": (at - last[3]) / 1000, "named": bool(words)})
                seen.append((at, last[1], last[2]))
            last = step, room, words, at
        else:
            last = step, room, last[2], last[3]
    return out


def show(out, hours):
    """`hours`: how long each kind of company lasted, for the numbers an hour."""
    print("| a new name, by who was there | times | the head turned | the same thing | back to one before | another | looked at the one before, in the middle |\n|---|---:|---:|---:|---:|---:|---:|")
    for there in WHERE:
        its = [one for one in out if one["there"] == there]
        if its:
            of = collections.Counter(one["kind"] for one in its)
            print(f"| {there}, {hours.get(there, 0):.1f} h | {len(its)} | {sum(one['turned'] for one in its)} | {of['the same thing']} | {of['back to one before']} | {of['another']} | "
                  f"{sorted(one['looked'] for one in its)[len(its) // 2]:.0f} s |")
    among = [one for one in out if one["turned"] and one["there"] in WHERE[:2]]
    long, known = sum(hours.get(there, 0) for there in WHERE[:2]), sum(one["kind"] != "another" for one in among)
    print(f"\n- {sum(not one['named'] for one in out)} of {len(out)} had no name in the record, and go by the place alone")
    if long:
        print(f"- the head turned for a new name with somebody there {len(among)} times in {long:.1f} h, {len(among) / long:.1f} an hour · bar 3: " + ("too few to say" if len(among) < 10 and len(among) > 3 * long else "held" if len(among) <= 3 * long else "**missed**"))
    print(f"- of these for the same thing, or back to one before: {known} of {len(among)} · more than half: " + ("too few to say" if len(among) < 10 else "yes" if known * 2 > len(among) else "no"))


def company(rows, ends):
    """How long who was there, by the thoughts: from each to the next, a minute at most."""
    long, last = collections.Counter(), None
    for row in rows:
        if row.get("by") == "stream" and row.get("what") == "facts" and (world := with_me.of(row, "words", "world")) and ends[0] <= row["at_ms"] <= ends[1]:
            if last is not None:
                long[last[1]] += min(max(row["at_ms"] - last[0], 0), 60_000) / 3.6e6
            last = row["at_ms"], with_me.where(world)
    return long


def test():
    s = 1000
    known = {"s-1": (bag("the small white box"), "in the room"), "s-2": (bag("a white box"), "in the room"), "s-3": (bag("the green plant by the window"), "in the room"), "s-4": (bag("the small white box again"), "in the room"),
             "s-5": (bag("a red chair"), "nobody")}

    def look(at, step, room, base=0.0):
        return at * s, "look", {"aside": (room - base) / ot.HALF, "age": 100, "base then": base, "base now": base, "of": step}
    told = [look(0, "s-1", 20), look(2, "s-1", 21), look(60, "s-2", 40), look(90, "s-3", -30), (91 * s, "turns", {"from": 20, "to": -30}), look(150, "s-4", 22), (151 * s, "turns", {"from": -30, "to": 20}),
            look(200, "s-5", -60), look(900, "s-6", 21)]
    out = count(told, 1, known)
    assert [one["kind"] for one in out] == ["the same thing", "another", "back to one before", "another", "another"], out
    assert [one["turned"] for one in out] == [False, True, True, False, False] and out[0]["looked"] == 60 and out[-1]["there"] == "not known" and not out[-1]["named"], out
    rows = [{"by": "stream", "what": "facts", "id": "s-1", "at_ms": 0, "words": {"world": {"people_in_view": 1}}}, {"by": "stream", "what": "answered", "id": "s-1", "at_ms": 5, "words": {"text": "seeing: a desk\nattending: thing, the small white box\nactions:"}},
            {"by": "stream", "what": "facts", "id": "s-2", "at_ms": 30_000, "words": {"world": {"people_in_view": 0}}}, {"by": "stream", "what": "answered", "id": "s-2", "at_ms": 5, "words": {"text": "attending: a person\nactions:"}}]
    assert names(rows) == {"s-1": (bag("small white box"), "in the room")} and round(company(rows, (0, 1e9))["in the room"] * 3600) == 30
    show(out, {"in the room": 0.1, "nobody": 0.1})
    print("\ntest: green")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser()
    ask.add_argument("--day")
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", required=True)
    ask.add_argument("record")
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    day = args.day or datetime.datetime.now(ot.ZONE).date().isoformat()
    ends = [datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ot.ZONE).timestamp() * 1000 for at in (args.since, args.to)]
    bus = sorted((one for name in args.files for one in ot.messages(name) if ends[0] <= one[0] <= ends[1]), key=lambda one: one[0])
    told = ot.story(bus)
    thoughts = [row for row in with_me.rows(args.record) if row.get("by") == "stream" and row.get("what") in ("facts", "answered")]
    print(f"{dict(collections.Counter(topic for _, topic, _ in bus))} · {len(thoughts)} rows of the thinking\n")
    show(count(told, ot.sign(told), names(thoughts)), company(thoughts, ends))


if __name__ == "__main__":
    main()
