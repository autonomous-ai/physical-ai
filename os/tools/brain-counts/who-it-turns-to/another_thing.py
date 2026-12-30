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

**Why the head turned** (added 29 Dec after the first run: 27 of 31 were for the same thing or one before). Its page does tell it already what it looked at, by its own names ("Your eyes: on ... Before that: ..."),
so that alone isn't what is missing. Each turn with somebody there is one of:
- *let go while the new name was looked for*: nothing else was attended to between, and the head was let go of before the place came. `33f208b24c` (a thing not found yet keeps the last one's look) is for these
- *let go before the new name*: the head had left the thing already as the new name came
- *something else between*: it attended to a person or to nothing, and then to the thing under a new name
- *straight there*: neither. The new name lies elsewhere, or was found elsewhere
**What took the head off the thing** (29 Dec, 11:0x; the table before this one read `attention/focus` alone, and an open talk isn't in it). By `pai-attention` (`elsewhere`, `thing`) there is nothing else that can, each read as the head was let go of:
a talk is open · the lamp speaks · somebody called, is heard or speaks (the focus) · somebody came into the focus since it was named, the same one held anew too · its place isn't known yet · the thinking names nothing, or a person · the thinking's word is missing. A "hand", an
act or the arm's rest takes the body and not the attention, and stands under *none of these* if it were so.
Beside it: whether the turn ended where the thing lies (`SAME` degrees), or was for something else; and whether the new name is, word for word, one it had used.
  **Bar: if `let go while looked for` is more than half, nothing is built for this, and the night's hour says whether it went**
"""
import argparse, bisect, collections, datetime, pathlib, re, sys  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "with-me")]
import one_thing as ot  # noqa: E402
import with_me  # noqa: E402

WORLD = "world/state"
LATELY = 600_000        # ms
NAMED = re.compile(r"^attending:\s*(?:a |the )?thing\s*[,:]\s*(.+)$", re.I | re.M)
SMALL = set("a an the of on in at to by with and or its their his her my your that this near beside behind under over front left right side edge".split())
LET_GO = {"while": "let go while the new name was looked for", "before": "let go before the new name", False: "straight there"}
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
    return [(at, facts["to"]) for at, what, facts in told if what == "turns"]


def said_next(focus, at):
    """The focus as the attention had it at `at`: in each turn of its loop it says first where the head goes and then who for, and that at most once a second. So it is the first said from then on; else the last one before."""
    n = bisect.bisect_left(focus, (at,))
    return focus[n] if n < len(focus) and focus[n][0] - at <= 1500 else focus[n - 1] if n else (at, {})


def took_away(rows):
    """Each time the head was let go of a thing: what `pai-attention` let go for, by what it had read then."""
    out, world, mind, mind_at, named_ms, held = [], {}, {}, 0, 0, False
    focus = [(at, body) for at, topic, body in rows if topic == ot.FOCUS]
    for at, topic, body in rows:
        if topic == WORLD:
            world = body
        elif topic == ot.MIND:
            mind, mind_at = body.get("attends") or {}, at
            said = mind.get("said_at_us") or mind.get("since_us") or 0
            named_ms = at - (body.get("at_us", said) - said) / 1000       # on the mind's own clock, so its age is taken and not its time
        elif topic == ot.GAZE:
            if held and not body.get("thing"):
                said_ms, who = said_next(focus, at)
                since_ms = said_ms - ((who.get("at_us") or 0) - (who.get("since_us") or 0)) / 1000
                speaks = any(act.get("who") == "voice" and act.get("what") == "speaking" for act in (world.get("self") or {}).get("doing") or [])
                out.append((at, "a talk is open" if world.get("conversation_open") else "the lamp speaks" if speaks else
                            "somebody called, is heard or speaks" if who.get("why") in ("called", "heard", "speaking") else
                            "the thinking's word is missing" if at - mind_at > 1500 else "the thinking names nothing, or a person" if mind.get("to") != "thing" else
                            "its place isn't known yet" if not mind.get("at") else "somebody else came into the focus" if who.get("why") and since_ms >= named_ms else "none of these"))
            held = bool(body.get("thing"))
    return out


def count(told, way, known, gone=()):
    """`told`: `one_thing.story`; `known`: `names`; `gone`: `took_away`."""
    turns, seen, out = turns_of(told), collections.deque(), []
    began = [at for at, _ in turns]
    last = None                 # step, room, words, since when
    let_go, between, called = False, False, None
    why_gone = dict(gone)
    for at, what, facts in told:
        if what == "let go":
            let_go, called = let_go or "while", called or why_gone.get(at, "not known")
        elif what == "attends to thing":
            let_go = "before" if let_go else False
        elif what.startswith("attends to ") and what != "attends to thing":
            between = True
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
                out.append({"kind": kind, "turned": turned, "there": there, "looked": (at - last[3]) / 1000, "named": bool(words), "called": called or "it was not let go of",
                            "why": "something else between" if between else LET_GO[let_go],
                            "there it lies": turned and abs(turns[n][1] - room) <= ot.SAME, "word for word": bool(words) and (words == last[2] or any(words == had for _, _, had in seen))})
                seen.append((at, last[1], last[2]))
            last = step, room, words, at
        else:
            last = step, room, last[2], last[3]
        let_go, between, called = False, False, None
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
    print("\n| why the head turned, with somebody there | times | it ended where the thing lies | the very same words as before | the same thing | back to one before | another |\n|---|---:|---:|---:|---:|---:|---:|")
    for why in (*LET_GO.values(), "something else between"):
        its = [one for one in among if one["why"] == why]
        of = collections.Counter(one["kind"] for one in its)
        print(f"| {why} | {len(its)} | {sum(one['there it lies'] for one in its)} | {sum(one['word for word'] for one in its)} | {of['the same thing']} | {of['back to one before']} | {of['another']} |")
    print("\n| what took the head off the thing | " + " | ".join((*LET_GO.values(), "something else between")) + " |\n|---|" + "---:|" * 4)
    for who, _ in collections.Counter(one["called"] for one in among).most_common():
        print(f"| {who} | " + " | ".join(str(sum(one["called"] == who and one["why"] == why for one in among)) for why in (*LET_GO.values(), "something else between")) + " |")
    gone = sum(one["why"] == LET_GO["while"] for one in among)
    print(f"\n- let go while looked for: {gone} of {len(among)} · more than half: " + ("too few to say" if len(among) < 10 else "yes, nothing is built" if gone * 2 > len(among) else "no"))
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
    assert [one["why"] for one in out] == ["straight there"] * 5 and [one["there it lies"] for one in out] == [False, True, True, False, False], out
    went = count([look(0, "s-1", 20), (1 * s, "attends to thing", {}), (1 * s, "let go", {}), look(3, "s-2", 21), (3 * s, "turns", {"from": 0, "to": 20}), (4 * s, "let go", {}), (4 * s, "attends to nothing", {}), (9 * s, "attends to thing", {}),
                  look(10, "s-4", 21), look(12, "s-4", 21), look(13, "s-1", 21),
                  (14 * s, "focus: called", {}), (14 * s, "let go", {}), (15 * s, "attends to thing", {}), look(16, "s-2", 21)], 1, known)
    assert [one["why"] for one in went] == ["let go while the new name was looked for", "something else between", "straight there", "let go before the new name"], went
    assert [one["called"] for one in went] == ["not known", "not known", "it was not let go of", "not known"], went

    def taken(*before):
        return took_away([(0, ot.GAZE, {"thing": {"x": 0}}), *before, (900, ot.GAZE, {"thing": None})])[0][1]

    def mind(at=0, **more):
        return at, ot.MIND, {"at_us": 7_000_000, "attends": {"to": "thing", "since_us": 7_000_000, "at": {"x": 0.5}} | more}
    assert taken((0, WORLD, {"conversation_open": True}), mind()) == "a talk is open"
    assert taken((0, WORLD, {"self": {"doing": [{"who": "voice", "what": "speaking"}]}}), mind()) == "the lamp speaks"
    def focus(at, why, held_ms):
        return at, ot.FOCUS, {"track": "a", "why": why, "at_us": 5_000_000, "since_us": 5_000_000 - held_ms * 1000}
    assert taken(mind(), focus(5, "called", 1)) == "somebody called, is heard or speaks"
    assert taken(focus(-900, "facing", 1), mind()) == "none of these"        # held before it was named
    # It says who for only after it has let go, and as the same one for the same reason, held anew.
    after = [(0, ot.GAZE, {"thing": {"x": 0}}), mind(), focus(1, "facing", 9000), (900, ot.GAZE, {"thing": None}), focus(901, "facing", 1)]
    assert took_away(after)[0][1] == "somebody else came into the focus"
    assert took_away([*after[:-1], focus(901, "facing", 9900)])[0][1] == "none of these"
    assert taken((0, ot.MIND, {"attends": {"to": "thing", "since_us": 0}})) == "its place isn't known yet" and taken(mind(to="nothing")) == "the thinking names nothing, or a person"
    assert taken(mind()) == "none of these" and taken(mind(at=-2000)) == "the thinking's word is missing"
    assert [one["word for word"] for one in went] == [False, False, True, True], went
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
    # What was named before the window tells of a thing in it, so the rows before stay.
    every = list(with_me.rows(args.record))
    ot.need_thoughts(every, *ends)
    bus = sorted((one for name in args.files for one in ot.messages(name, (WORLD,)) if ends[0] <= one[0] <= ends[1]), key=lambda one: one[0])
    ot.need(bus, ot.GAZE, ot.MIND, ot.JOINTS)
    told = ot.story(bus)
    thoughts = [row for row in every if row.get("by") == "stream" and row.get("what") in ("facts", "answered")]
    print(f"{dict(collections.Counter(topic for _, topic, _ in bus))} · {len(thoughts)} rows of the thinking\n")
    show(count(told, ot.sign(told), names(thoughts), took_away(bus)), company(thoughts, ends))


if __name__ == "__main__":
    main()
