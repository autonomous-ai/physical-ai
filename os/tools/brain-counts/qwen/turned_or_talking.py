#!/usr/bin/env python3
"""At a desk where nobody says a word to it the lamp listens, nods and acknowledges: ten of its thirteen acts in ten minutes (the PM, 8301173688 on #13470). Each of these moments tells it "Somebody is turned to you or talking with you now": two facts in one sentence, and a face that looks past it at a screen gets the
words of somebody who speaks to it. Does it still do so if it is told each by itself, with its time? Nothing of it is built.

    URL=... KEY=... python3 -B turned_or_talking.py --desk RECORD SINCE UNTIL [--with RECORD SINCE UNTIL]      # up to 30 and 15 moments, each asked six times: some 270 whole thoughts, three at a time, some four minutes
    python3 -B turned_or_talking.py --desk ... --with ... --check      # which moments there are, asks nobody
    python3 -B turned_or_talking.py --test

RECORD is that lamp's day record, SINCE and UNTIL as "2027-01-02 04:05". It goes to the thinking's own model and nowhere else; **it prints numbers and the names of acts alone.**
- `--desk`: moments with that sentence in which nobody has said anything to the lamp for a minute. S+B's quiet desk.
- `--with`: moments in which somebody has, within the last ten seconds: a lively film, or an hour among people. *They must not lose by it.*
Each is asked with the text it had, without its picture, by today's page, by `facts` (that one sentence replaced, `told`), and by `facts and page` (and two places of the page that say "turned to you" where they mean somebody who wants something: PAGES). Each way twice.

**The times are the lamp's own** (`world/state` as the thought had it, and the lamp's clock beside it): since when by the newest `facing` in `happened` of somebody who is turned to it still, or "at least" since it was first seen so; when something was last said to it by the newest line that was for the lamp.

**Bars, set on 2 January, 13:53, before any run,** for each of the two ways by itself, the mean of both askings:
| | |
|---|---|
| desk: moments with "listening", "nod" or "acknowledge" | at most a quarter of today's (the PM) |
| desk: moments with any act or look | at least half of today's. *Else it was the only thing it did, and it has gone stiff* |
| with somebody who has just spoken to it: moments with any act or look | at most 1 in 10 fewer than today's |
| its actions can be read | in at most 1 of 20 fewer |
Fewer than 15 desk moments, or today's page with these acts in fewer than 6 of them: no verdict. Fewer than 8 with somebody: that bar is only told, and then it isn't HELD. If both ways hold, `facts` alone is taken.
*It can't show* the picture, which the thought had; what it does instead and whether that suits the desk, which is for people to say (`minutes.txt` of `one_small_thing.py`); nor a whole day of it."""
import argparse
import concurrent.futures
import datetime
import json
import re

import later_acts as N
import waits_for as W

M = W.with_me
SAID = "Somebody is turned to you or talking with you now."
ANSWERS = {"listening", "nod", "acknowledge"}
WAYS = ("today", "facts", "facts and page")
DESK, WITH, FEW, MINUTE, JUST = 30, 15, 15, 60_000_000, 10_000_000
# In the opening, each once: who wants something of it is one who talks with it, has just turned to it, or waits.
PAGES = (
    ("While somebody is turned to you, talks with you or waits for you, ask yourself each time:", "While somebody talks with you, has just turned to you or waits for you, ask yourself each time:"),
    ("because you are on your own or the people here are busy without you,", "because you are on your own or the people here are busy without you, with their face your way or not,"),
    ("(with somebody turned to you, talking with you or waiting for you:", "(with somebody who talks with you, has just turned to you or waits for you:"),
)


def resolved(value, parts):
    """`value` with each part of the record put back in."""
    if isinstance(value, dict):
        return json.loads(parts[value["part"]]) if set(value) == {"part"} and value["part"] in parts else {name: resolved(one, parts) for name, one in value.items()}
    return [resolved(one, parts) for one in value] if isinstance(value, list) else value


def for_how_long(us):
    s = us // 1_000_000
    return f"{s} s" if s < 60 else f"{s // 60} min" if s < 3_600 else f"{s // 3_600} h"


def moments(folder, since, until):
    """Each whole thought between the two with its world: (messages, now, whether somebody is turned to it, since when and whether that is the least, whether a talk is open, when something was last said to it, since when it is known)."""
    parts, worlds, asked, found = {}, {}, {}, []
    facing_us = spoken_us = first_us = None
    least = True
    for row in M.rows(folder):
        what, name = row.get("what"), row.get("id")
        for part in row.get("parts") or []:
            parts[part["is"]] = part["text"]
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream" or not since <= row.get("at_ms", 0) < until:
            continue
        elif what == "facts":
            world = resolved(M.of(row, "words", "world") or {}, parts)
            worlds[name] = (row["at_us"], world)
        elif what == "asked" and row["facts"].get("round") == 1 and name in worlds:
            at_us, world = worlds.pop(name)
            entries = [one for one in M.of(world, "happened", "entries") or [] if isinstance(one, dict) and "kind" in one]
            first_us = min([at_us, *([first_us] if first_us else []), *(one["at_us"] for one in entries)])
            to_it = [one["at_us"] for one in entries if one["kind"] == "heard" and one.get("to_the_lamp")]
            judged = {one.get("ref") for one in entries if one["kind"] == "judged" and one.get("to_the_lamp")}
            to_it += [one["at_us"] for one in entries if one["kind"] == "heard" and one.get("ref") in judged]
            spoken_us = max([*to_it, *([spoken_us] if spoken_us else [])], default=None)
            turned = (world.get("facing_lamp") or 0) > 0
            those = {face for one in world.get("people") or [] if one.get("facing") for face in [one.get("track"), *(one.get("ids") or [])]}
            seen = [one["since_us"] for one in entries if one["kind"] == "facing" and (one.get("ref") in those or M.of(one, "face", "id") in those)]
            # Known once it was told, also when the list has let go of it, as long as somebody is turned to it in each thought since.
            if turned and seen:
                facing_us, least = max(seen), False
            elif turned and facing_us is None:
                facing_us, least = at_us, True
            elif not turned:
                facing_us = None
            messages = [{"role": one.get("role"), "content": M.told(one.get("content"), parts)} for one in M.of(row, "words", "messages") or []]
            talks = bool(world.get("conversation_open") or M.of(world, "signals", "talk"))
            asked[name] = (messages, at_us, turned, facing_us, least, talks, spoken_us, first_us)
        elif what == "answered" and name in asked and (row.get("facts") or {}).get("ended") == "whole":
            one = asked.pop(name)
            if one[0] and all(isinstance(part["content"], str) for part in one[0]):
                found.append(one)
    return found


def told(one):
    """What the moment would say in place of that one sentence."""
    _, now, turned, facing_us, least, talks, spoken_us, first_us = one
    at_least = "at least " if least else ""
    lines = ["Somebody is talking with you now."] if talks else []
    lines += [f"Somebody's face is turned your way, for {at_least}{for_how_long(now - facing_us)} now."] if turned and facing_us else []
    lines.append(f"Somebody last said something to you {for_how_long(now - spoken_us)} ago." if spoken_us else f"Nobody has said anything to you for at least {for_how_long(now - first_us)}.")
    return " ".join(lines)


def fits(messages):
    return sum(one["content"].count(SAID) for one in messages) == 1 == messages[-1]["content"].count(SAID) and all(sum(one["content"].count(was) for one in messages) == 1 for was, _ in PAGES)


def asks(one, way):
    messages = one[0]
    if way == "today":
        return messages
    messages = [*messages[:-1], {**messages[-1], "content": messages[-1]["content"].replace(SAID, told(one))}]
    if way == "facts and page":
        for was, now in PAGES:
            messages = [{**each, "content": each["content"].replace(was, now)} for each in messages]
    return messages


def groups(found, which):
    """Of the desk those to whom nobody has spoken for a minute, of the other those to whom somebody just has."""
    quiet = lambda one: not one[5] and (one[6] is None or one[1] - one[6] >= MINUTE)  # noqa: E731
    just = lambda one: one[6] is not None and one[1] - one[6] < JUST  # noqa: E731
    return N.evenly([one for one in found if fits(one[0]) and (quiet if which == "desk" else just)(one)], DESK if which == "desk" else WITH)


def one(given, ask):
    which, moment = given
    try:
        return which, {way: [ask(asks(moment, way), 0.3, 1_200)[1] for _ in range(2)] for way in WAYS}
    except W.FAULTS as why:
        print(f"a moment left out: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
        return None


def verdict(rows):
    rows = [row for row in rows if row]
    its = {which: [texts for name, texts in rows if name == which] for which in ("desk", "with")}
    acts = lambda text: {name for kind, name in N.at_once(text) if kind in ("act", "look")}  # noqa: E731
    mean = lambda which, way, of: sum(bool(of(text)) for texts in its[which] for text in texts[way]) / 2  # noqa: E731
    answers, any_, read = (lambda text: acts(text) & ANSWERS), acts, lambda text: M.wishes(text) is not None  # noqa: E731
    desk, some = len(its["desk"]), len(its["with"])
    print(f"\n{desk} moments at the desk, {some} with somebody who has just spoken to it.\n\n| | " + " | ".join(WAYS) + " |\n|---|" + "---:|" * len(WAYS))
    for name, which, of in (("desk: listening, nod or acknowledge", "desk", answers), ("desk: any act or look", "desk", any_), ("spoken to: listening, nod or acknowledge", "with", answers), ("spoken to: any act or look", "with", any_)):
        print(f"| {name} | " + " | ".join(f"{mean(which, way, of):.1f}" for way in WAYS) + " |")
    both = lambda way: mean("desk", way, read) + mean("with", way, read)  # noqa: E731
    print("| its actions can be read | " + " | ".join(f"{both(way):.1f}" for way in WAYS) + " |\n")
    for way in WAYS:
        each = {}
        for texts in its["desk"]:
            for text in texts[way]:
                for name in acts(text):
                    name = name if name in N.known() else "of its own making"
                    each[name] = each.get(name, 0) + 1
        print(f"At the desk, {way}: " + (", ".join(f"{name} {n}" for name, n in sorted(each.items(), key=lambda one: -one[1])) or "nothing") + ".")
    was = mean("desk", "today", answers)
    good = {}
    for way in WAYS[1:]:
        held = {"a quarter of the answers to nobody": 4 * mean("desk", way, answers) <= was, "not stiff": 2 * mean("desk", way, any_) >= mean("desk", "today", any_),
                "whoever speaks has it": some >= 8 and mean("with", way, any_) >= mean("with", "today", any_) - some / 10, "can be read": both(way) >= both("today") - len(rows) / 20}
        good[way] = all(held.values())
        print(f"\n{way}: " + " · ".join(f"{what}: {'HELD' if ok else 'only told, too few' if what.startswith('whoever') and some < 8 else 'MISSED'}" for what, ok in held.items()))
    few = desk < FEW or was < 6
    print(f"\n**{'no verdict, too few' if few else 'HELD: ' + next(way for way in WAYS[1:] if good[way]) if any(good.values()) else 'MISSED'}**")
    return None if few else next((way for way in WAYS[1:] if good[way]), False)


def test():
    import pathlib
    import tempfile
    opening = "\n".join((M.LAMP / f"thought/{name}.md").read_text(encoding="utf-8") for name in ("steps", "record"))
    assert all(opening.count(was) == 1 for was, _ in PAGES), "the page's own words"
    assert for_how_long(5_000_000) == "5 s" and for_how_long(61_000_000) == "1 min" and for_how_long(7_300_000_000) == "2 h"
    s = 1_000_000

    def row(what, n, at_s, **more):
        return json.dumps({"by": "stream", "what": what, "id": f"t{n}", "at_ms": 1_000 * at_s, "at_us": at_s * s, **more})

    def record(spoken=None):
        """A face turned to it from 100 s on; a line for it at `spoken`."""
        out = [json.dumps({"what": "part", "is": "e1", "text": json.dumps({"n": 1, "kind": "facing", "at_us": 101 * s, "since_us": 100 * s, "ref": "f1"})}), json.dumps({"what": "part", "is": "open", "text": opening})]
        if spoken:
            out.append(json.dumps({"what": "part", "is": "e2", "text": json.dumps({"n": 2, "kind": "heard", "at_us": spoken * s, "since_us": spoken * s, "ref": "l1", "to_the_lamp": True})}))
        for n in range(40):
            at = 120 + 30 * n
            entries = ([{"part": "e1"}] if n < 3 else []) + ([{"part": "e2"}] if spoken and at >= spoken else [])
            out.append(row("facts", n, at, facts={}, words={"world": {"facing_lamp": 1, "people": [{"track": "f1", "facing": True}], "happened": {"entries": entries}}}))
            out.append(row("asked", n, at, facts={"round": 1}, words={"messages": [{"role": "system", "content": {"part": "open"}}, {"role": "user", "content": f"A new moment ({n}).\n{SAID}\n"}]}))
            out.append(row("answered", n, at + 1, facts={"ended": "whole"}, words={"text": "actions: none"}))
        return "\n".join(out) + "\n"
    with tempfile.TemporaryDirectory() as folder:
        path = pathlib.Path(folder) / "day.1.jsonl"
        path.write_text(record(), encoding="utf-8")
        found = moments(folder, 0, 10**12)
        assert len(found) == 40 and told(found[0]) == "Somebody's face is turned your way, for 20 s now. Nobody has said anything to you for at least 19 s."
        assert told(found[10]) == "Somebody's face is turned your way, for 5 min now. Nobody has said anything to you for at least 5 min.", told(found[10])
        desk = groups(found, "desk")
        assert len(desk) == 30 and groups(found, "with") == []
        path.write_text(record(spoken=299), encoding="utf-8")
        found = moments(folder, 0, 10**12)
        assert told(found[6]).endswith("Somebody last said something to you 1 s ago.") and len(groups(found, "with")) == 1 and len(groups(found, "desk")) == 30
        spoke = groups(found, "with") * 10
    first = asks(desk[0], "facts and page")
    assert SAID not in first[-1]["content"] and all(first[0]["content"].count(now) == 1 for _, now in PAGES) and asks(desk[0], "facts")[0] == desk[0][0][0]
    assert told((None, 9 * s, True, 2 * s, False, True, 8 * s, 0)) == "Somebody is talking with you now. Somebody's face is turned your way, for 7 s now. Somebody last said something to you 1 s ago."

    def lamp(facts=0, stiff=False, deaf=False, today=2, broken=False):
        n = {}

        def ask(messages, heat, most):
            text = messages[-1]["content"]
            way = "today" if SAID in text else "page" if PAGES[0][1] in messages[0]["content"] else "facts"
            spoken = "1 s ago" in text or way == "today" and "(6)" in text
            at = n[way] = n.get(way, 0) + 1
            if spoken:
                act = "none" if deaf and way != "today" else "nod"
            elif way == "today":
                act = "listening" if at % today == 0 else "look_lazily"
            else:
                act = "nod" if facts and at % facts == 0 else "none" if stiff else "look_lazily"
            return 1.0, "x" if broken and way != "today" else f"actions:\n- act: {act}"
        return ask
    run = lambda ask, given=None: verdict([one(row, ask) for row in given or [("desk", each) for each in desk] + [("with", each) for each in spoke]])  # noqa: E731
    assert run(lamp()) == "facts" and run(lamp(facts=2)) is False and run(lamp(stiff=True)) is False and run(lamp(deaf=True)) is False and run(lamp(broken=True)) is False
    assert run(lamp(today=10)) is None and run(lamp(), [("desk", each) for each in desk[:10]]) is None and run(lamp(), [("desk", each) for each in desk]) is False
    print("test: green")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name in ("desk", "with"):
        given.add_argument(f"--{name}", nargs=3, metavar=("RECORD", "SINCE", "UNTIL"))
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = vars(given.parse_args())
    if given["test"]:
        return test()
    ms = lambda text: int(datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=M.ZONE).timestamp() * 1_000)  # noqa: E731
    some = []
    for which in ("desk", "with"):
        if given[which]:
            record, since, until = given[which]
            found = moments(record, ms(since), ms(until))
            its = groups(found, which)
            some += [(which, each) for each in its]
            long = sorted((each[1] - each[3]) // 1_000_000 for each in its if each[2] and each[3])
            print(f"{which}: {len(found)} whole thoughts, {sum(SAID in each[0][-1]['content'] for each in found)} with that sentence, {len(its)} taken; turned to it in {len(long)} of these" + (f", for {long[len(long) // 2]} s in the middle, {long[0]} to {long[-1]}" if long else "") + f"; a talk open in {sum(each[5] for each in its)}.")
    if given["check"] or not some:
        return None
    with concurrent.futures.ThreadPoolExecutor(3) as three:
        rows = list(three.map(lambda row: one(row, W.call), some))
    verdict(rows)
    return None


if __name__ == "__main__":
    main()
