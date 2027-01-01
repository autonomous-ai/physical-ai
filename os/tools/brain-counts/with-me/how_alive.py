#!/usr/bin/env python3
"""Somebody works at the desk and says nothing. What does the lamp do of its own? With G it thinks a third as often, and each thing it does of its own comes from a thought (the PM, 8272795021 on #13392, 1 January). From the bus of some hours; no model is asked and no word is printed.

    python3 -B how_alive.py --hour "2026-12-31 17:00" "2026-12-31 18:00" BUS... [--hour ...]... [--bar 1 2] [--asked] [--but SKILL...]
    python3 -B how_alive.py --test
    BUS: bus.jsonl(.gz, .xz) or rec.jsonl, or folders with one in them. --bar 1 2: the second hour named is held against the first
    topics: act/request act/progress mind/decision voice/line thought/step world/state

**A thing of its own** is what one thought did that somebody in the room can notice, as `would_a_friend.py` has it: a move, a look, a light, an act, a skill, a remark that was heard. All of one thought is one thing. Not a feeling, a note, a look-up or work handed over;
not an act that changed nothing (`effect`), and a skill only where it was done: one that waits for room is tried again and again, 94 times at 13:30 on 31 December, and nobody saw any of it.
*Not in it, as no thought is behind it, and so the same with G and without:* its breath, how it shifts at rest, and that its head turns to a face or a voice.
**With somebody here:** by the world's `here.someone`, or a face in view. **In the quiet** of that: nobody has said a word for two minutes, and no talk with it is open.
**On end, nothing:** the longest time with somebody here between two such things. Whoever goes has seen it, and whoever comes begins anew; a hole in the record over 20 s counts for nothing. Beside it the same where an answer and an act that somebody asked for count as well.
**Something else than lately:** not just the kinds of thing it had done within ten minutes before. *Of 81 things at 13:30 on 31 December both readers found 47 needless, most of them the same once more: so fewer things may be a better lamp, and this row says whether the good ones went too.*

**The bar, the PM's (8273429060, 1 January, 11:54, before any of that day's hours):** with G "something else than lately" comes to at least three quarters as many an hour as in the hour it's held against. *The first one, of 11:12, asked for as many things of its own in all: 100 an hour, where G has 69 thoughts.*
`--asked`, for an hour in which the body is held still, as before a film: what a thought asked for counts from when it was asked, as nothing held can be done; and the moves asked for have the same bar, three quarters, from fifteen on (Builder 4, 8273598052).
`--but stuffy-air`: what this skill did and said counts in no hour, and its number stands beside. *For a fact that holds all the time while only one of two builds still knows that it has told it (Builder 4, 8273757742).*
How long the body stood still is the other bar, and `how_still.py` reads it. Things of its own, and the longest time without one, are told and have no bar.
Under ten things, or under fifteen minutes with somebody here, in either: no verdict."""
import argparse, collections, contextlib, io, json, pathlib, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "qwen")]
import what_it_sees as sees  # noqa: E402
import what_would_i_miss as miss  # noqa: E402
import would_a_friend as friend_  # noqa: E402
from with_me import MINUTE, of  # noqa: E402

TOPICS = ("act/request", "act/progress", "mind/decision", "voice/line", "thought/step", "world/state")
UNSEEN, NO_CHANGE = {"task", "remember", "web_search"}, {"already", "nothing"}
LATELY_MS, FEW, LITTLE_MIN, FEW_MOVES = 10 * MINUTE, 10, 15, 15
ASKED, MOVES = "moves a thought asked for, an hour of it, refused ones too", ("act", "body", "look")
OTHER, OF_IT = "something else than lately, an hour of it", 0.75
# A skill's run is asked for as `run`, and up to 31 December as `skill`.
RUNS = ("run", "skill")
KINDS = ("a move or a look", "a light", "a skill", "a remark", "something else")
OF = {"act": KINDS[0], "body": KINDS[0], "look": KINDS[0], "call": KINDS[1], "light": KINDS[1], "run": KINDS[2], "skill": KINDS[2], "it says": KINDS[3]}


def seen(told, asked=False):
    """The record without what nobody could notice. `asked`: an act stands for done from when it was asked for, whatever the body said to it."""
    unseen, runs = set(), set()
    for _, topic, body in told:
        if topic == "act/request" and body.get("from") == "thought":
            kind = (body.get("action") or {}).get("kind")
            (unseen if kind in UNSEEN else runs if kind in RUNS else set()).add(body.get("id"))
        elif topic == "act/progress" and body.get("effect") in NO_CHANGE:
            unseen.add(body.get("id"))
    left = [(at, topic, body) for at, topic, body in told if not (topic == "act/progress" and (body.get("id") in unseen or body.get("id") in runs and body.get("status") != "done"))]
    if asked:
        left += [(at, "act/progress", {"id": body.get("id"), "status": "started"}) for at, topic, body in told if topic == "act/request" and body.get("from") == "thought" and body.get("id") not in unseen | runs]
        left.sort(key=lambda row: row[0])
    return left



def without(told, skills):
    """The record without these skills' runs, what each said with it, and {skill: how often it ran to its end or said something}."""
    ran = {body.get("id"): (body.get("action") or {}).get("what") for _, topic, body in told if topic == "act/request" and body.get("from") == "thought" and (body.get("action") or {}).get("kind") in RUNS and (body.get("action") or {}).get("what") in skills}
    did = {body.get("id") for _, topic, body in told if topic == "act/progress" and body.get("status") == "done"} | {body.get("cause_id") for _, topic, body in told if topic == "mind/decision" and body.get("said") is True}
    its = {"act/request": "id", "act/progress": "id", "mind/decision": "cause_id"}
    return [(at, topic, body) for at, topic, body in told if topic not in its or body.get(its[topic]) not in ran], collections.Counter(ran[name] for name in ran if name in did)


def kind_of(what):
    """A setting it turns by itself is a light only where it is one."""
    begins, _, rest = what.partition(": ")
    return KINDS[4] if begins == "call" and not rest.startswith("light") else OF.get(begins, KINDS[4])


def sort(whats):
    """What it was, by name alone: no number of a light's and no word of a remark's."""
    return frozenset(what.split(" {")[0] if kind_of(what) != KINDS[3] else "a remark" for what in whats)


def there(world):
    return (world.get("people_in_view") or 0) > 0 or of(world, "here", "someone") is True


def quiet(world):
    spoke = of(world, "heard", "spoke_ms_ago")
    return there(world) and not world.get("conversation_open") and not (isinstance(spoke, (int, float)) and spoke < 2 * MINUTE)


def count(told, since, until, asked=False):
    """{name: number} of an hour, and {kind: how many of its things had it}"""
    # A thought of just before the hour may do something in it.
    told = seen(told, asked)
    did = [one for one in friend_.doings(told) if since <= one[0] < until]
    own = {name for _, name, _ in did}
    worlds = [(at, body) for at, topic, body in told if topic == "world/state" and since <= at < until]
    here, still_here = ([(at, which(body)) for at, body in worlds] for which in (there, quiet))

    def minutes(states):
        return sum(after - at for (at, is_so), (after, _) in zip(states, states[1:]) if is_so and after - at < miss.GAP_MS) / MINUTE

    def within(states, at):
        before = [is_so for when, is_so in states if when <= at]
        return bool(before and before[-1])

    shown = sorted({at for at, topic, body in told if since <= at < until and (topic == "voice/line" and body.get("ask") or topic == "act/progress" and body.get("status") in ("started", "done") and body.get("kind") in ("speech", "move", "light"))})
    things = [(at, whats) for at, _, whats in did if within(here, at)]
    lately, other = collections.deque(), 0
    for at, _, whats in did:
        while lately and at - lately[0][0] > LATELY_MS:
            lately.popleft()
        other += within(here, at) and sort(whats) not in {what for _, what in lately}
        lately.append((at, sort(whats)))
    long = lambda states, deeds: max(miss.still(states, deeds), default=0) / 60  # noqa: E731
    times = [at for at, *_ in did]
    here_min, quiet_min = minutes(here), minutes(still_here)
    each = lambda n, much: 60 * n / much if much else 0  # noqa: E731
    moves = [at for at, topic, body in told if since <= at < until and topic == "act/request" and body.get("from") == "thought" and (body.get("action") or {}).get("kind") in MOVES and within(here, at)]
    found = {"minutes with somebody here": here_min, ASKED: each(len(moves), here_min), "moves asked for, in all": len(moves), "things of its own there": len(things), "an hour of it": each(len(things), here_min), "something else than lately, an hour of it": each(other, here_min),
             "on end, nothing of its own, min": long(here, times), "on end, nothing at all, no answer either, min": long(here, sorted([*times, *shown])),
             "minutes of it in the quiet": quiet_min, "things of its own in the quiet, an hour of it": each(sum(within(still_here, at) for at in times), quiet_min), "on end in the quiet, nothing of its own, min": long(still_here, times)}
    kinds = collections.Counter(kind for _, whats in things for kind in {kind_of(what) for what in whats})
    return found, kinds, len(own)


def tell(hours, bar=None, asked=False):
    print("| | " + " | ".join(name for name, *_ in hours) + " |\n|---|" + "---:|" * len(hours))
    for row in hours[0][1]:
        print(f"| {row} | " + " | ".join(f"{found[row]:.0f}" if row.startswith(("minutes", "things of its own there", "moves asked for")) else f"{found[row]:.1f}" for _, found, *_ in hours) + " |")
    for kind in KINDS:
        print(f"| … with {kind} in it | " + " | ".join(str(kinds[kind]) for _, _, kinds, _ in hours) + " |")
    if not bar:
        return None
    (was_name, was, *_), (is_name, now, *_) = (hours[n - 1] for n in bar)
    if min(one["things of its own there"] for one in (was, now)) < FEW or min(one["minutes with somebody here"] for one in (was, now)) < LITTLE_MIN:
        held = None
    else:
        held = now[OTHER] >= OF_IT * was[OTHER]
    said = {None: "NO VERDICT, too little of it", True: "HELD", False: "MISSED"}
    print(f"\n{is_name} held against {was_name}: something else than lately, {now[OTHER]:.1f} an hour for {was[OTHER]:.1f}, at least {OF_IT * was[OTHER]:.1f}: **{said[held]}**"
          f"\n*no bar: things of its own, {now['an hour of it']:.1f} an hour for {was['an hour of it']:.1f} · on end without, {now['on end, nothing of its own, min']:.1f} min for {was['on end, nothing of its own, min']:.1f}*")
    if not asked:
        return held
    moved = None if was["moves asked for, in all"] < FEW_MOVES else now[ASKED] >= OF_IT * was[ASKED]
    print(f"moves a thought asked for, {now[ASKED]:.1f} an hour for {was[ASKED]:.1f}, at least {OF_IT * was[ASKED]:.1f}: **{said[moved]}**")
    return held, moved


def read(files, since, until):
    real_talk = friend_.lost_remarks.real_talk
    real_talk.WANTED = TOPICS
    return sorted((row for file in files for row in real_talk.rows(file) if since - 2 * MINUTE <= row[0] < until), key=lambda row: row[0])


def test():
    second = 1_000
    world = lambda at, here=True, **more: (at * second, "world/state", {"people_in_view": 0, "here": {"someone": here}, "heard": {}, **more})  # noqa: E731
    def act(n, at, kind, what, status="started", **more):
        name = f"r-{n}-0"
        return [(at * second, "act/request", {"id": name, "from": "thought", "cause": f"r-{n}", "action": {"kind": kind, "what": what}}), (at * second + 1, "act/progress", {"id": name, "status": status, "kind": "move", **more})]

    # They are here from 0 to 2,400 s, talk to somebody until 600 s, go, and are back at 3,000 s.
    worlds = [world(at, here=not 2_400 <= at < 3_000, **({"heard": {"spoke_ms_ago": 5_000}} if at < 600 else {})) for at in range(0, 3_600, 5)]
    told = [*worlds, *act(1, 300, "act", "curious"), *act(2, 700, "act", "curious"), *act(3, 1_500, "call", "light", "done", effect="changed"), *act(4, 1_600, "call", "light", "done", effect="already"), *act(5, 1_700, "run", "stuffy-air"),
            *act(6, 1_800, "task", "x"), *act(7, 2_500, "look", "left"), *act(8, 3_100, "run", "posture", "done"),
            (2_000 * second, "voice/line", {"ask": "l-1", "answers": "q", "text": "SECRET"}), (3_200 * second, "voice/line", {"ask": "a-9", "text": "SECRET"}), (3_199 * second, "thought/step", {"id": "r-9"}),
            (3_201 * second, "mind/decision", {"cause": "moment", "said": True, "says": ["a-9"], "cause_id": "r-9-0"})]
    told.sort(key=lambda row: row[0])
    found, kinds, _ = count(told, 0, 3_600 * second)
    # Of its own with somebody here: curious twice, a light, a skill that was done, a remark. Not the light that was so already, the skill that only waited, the work, nor the look at the empty room.
    assert found["things of its own there"] == 5 and dict(kinds) == {KINDS[0]: 2, KINDS[1]: 1, KINDS[2]: 1, KINDS[3]: 1}, (found, kinds)
    # The second "curious", 400 s behind the first, is the same again.
    assert round(found["minutes with somebody here"]) == 50 and abs(found["something else than lately, an hour of it"] - 4 * 60 / found["minutes with somebody here"]) < 1e-6, found
    # From the light at 1,500 s until they go at 2,400 s; with the answer at 2,000 s from the curious at 700 s to the light.
    assert abs(found["on end, nothing of its own, min"] - 15) < 0.2 and abs(found["on end, nothing at all, no answer either, min"] - 800 / 60) < 0.2, found
    assert round(found["minutes of it in the quiet"]) == 40 and abs(found["things of its own in the quiet, an hour of it"] - 4 * 60 / found["minutes of it in the quiet"]) < 1e-6, found
    # Nothing was written for ten minutes: nobody knows what it did then.
    gap = [row for row in told if not 1_505 * second < row[0] < 2_105 * second]
    assert abs(count(gap, 0, 3_600 * second)[0]["on end, nothing of its own, min"] - 800 / 60) < 0.2
    busy = sorted([*worlds, *(row for n in range(20) for row in act(20 + n, 100 * n, "act", f"a-{n}"))], key=lambda row: row[0])
    many, few = (("many", *count(busy, 0, 3_600 * second)), ("few", *count(busy[:0] + [row for row in busy if row[1] == "world/state" or row[0] < 1_200 * second], 0, 3_600 * second)))
    with contextlib.redirect_stdout(io.StringIO()) as shown:
        assert tell([many, few], (1, 2)) is False and tell([few, many], (1, 2)) is True and tell([many, ("one", found, kinds, 0)], (1, 2)) is None
        # Three quarters holds, and a little less doesn't.
        as_many = lambda share: ("g", {**many[1], OTHER: share * many[1][OTHER]}, many[2], 0)  # noqa: E731
        assert tell([many, as_many(0.75)], (1, 2)) is True and tell([many, as_many(0.74)], (1, 2)) is False
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "bus.jsonl").write_text("\n".join(json.dumps({"t": topic, "at": at, "b": body}) for at, topic, body in told))
            assert count(read([folder], 0, 3_600 * second), 0, 3_600 * second)[0] == found
    # The body is held: it refuses each move, and nothing of them was done. What was asked for tells the two hours apart all the same.
    held = [(at, topic, {**body, "status": "stopped"} if topic == "act/progress" else body) for at, topic, body in busy]
    assert count(held, 0, 3_600 * second)[0]["things of its own there"] == 0 and count(held, 0, 3_600 * second, True)[0]["things of its own there"] == 20
    # With `--asked` a light that was so already and a skill that only waited are still nothing.
    assert count(told, 0, 3_600 * second, True)[0]["things of its own there"] == 5
    # A skill that is left out goes with what it said, and the thought's own remark beside it stays.
    said = [(3_150 * second, "voice/line", {"ask": "a-8", "text": "SECRET"}), (3_151 * second, "mind/decision", {"cause": "moment", "said": True, "says": ["a-8"], "cause_id": "r-8-0"}), (3_099 * second, "thought/step", {"id": "r-8"})]
    spoke = sorted([*told, *said], key=lambda row: row[0])
    assert count(spoke, 0, 3_600 * second)[1][KINDS[3]] == 2
    rest, left = without(spoke, {"posture", "stuffy-air"})
    kept, kinds_left, _ = count(rest, 0, 3_600 * second)
    assert left == {"posture": 1} and kept["things of its own there"] == 4 and kinds_left[KINDS[3]] == 1 and not kinds_left[KINDS[2]], (left, kept)
    # The same told by a build that asks for a skill as `skill`.
    older = [(at, topic, {**body, "action": {**body["action"], "kind": "skill"}} if topic == "act/request" and body["action"]["kind"] == "run" else body) for at, topic, body in spoke]
    assert count(older, 0, 3_600 * second)[:2] == count(spoke, 0, 3_600 * second)[:2] and without(older, {"posture"})[1] == {"posture": 1}
    less = [row for row in held if row[1] == "world/state" or row[0] < 1_400 * second]
    with contextlib.redirect_stdout(io.StringIO()):
        for rows, is_held in ((held, (True, True)), (less, (False, False)), ([row for row in less if row[1] == "world/state" or row[0] < 1_300 * second], (False, False))):
            assert tell([("was", *count(held, 0, 3_600 * second, True)), ("is", *count(rows, 0, 3_600 * second, True))], (1, 2), True) == is_held
        few_asked = [row for row in held if row[1] == "world/state" or row[0] < 1_200 * second]
        assert tell([("was", *count(few_asked, 0, 3_600 * second, True)), ("is", *count(held, 0, 3_600 * second, True))], (1, 2), True) == (True, None)
    assert "SECRET" not in shown.getvalue()
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--hour", nargs="+", action="append", metavar="FROM TO BUS")
    given.add_argument("--bar", nargs=2, type=int)
    given.add_argument("--asked", action="store_true")
    given.add_argument("--but", nargs="+", default=[], metavar="SKILL")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.hour or any(len(hour) < 3 for hour in given.hour):
        sys.exit(__doc__)
    hours = []
    for begin, end, *files in given.hour:
        since, until = (int(sees.moment_of(text)) for text in (begin, end))
        told = read(files, since, until)
        missing = [topic for topic in TOPICS if not any(one == topic for _, one, _ in told)]
        # An hour in which it said nothing has no line; without the others it isn't known what it did.
        if set(missing) - {"voice/line", "mind/decision"}:
            sys.exit(f"NO COUNT: {begin} has no {', '.join(missing)}")
        if missing:
            print(f"{begin}: no {', '.join(missing)} in it: it said nothing, or that wasn't recorded\n")
        told, left = without(told, set(given.but))
        if given.but:
            print(f"{begin}, left out: " + ", ".join(f"{skill} {left[skill]}" for skill in given.but))
        hours.append((f"{begin[5:]}–{end[11:]}", *count(told, since, until, given.asked)))
    tell(hours, given.bar, given.asked)


if __name__ == "__main__":
    main()
