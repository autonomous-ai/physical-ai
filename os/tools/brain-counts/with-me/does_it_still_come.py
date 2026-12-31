#!/usr/bin/env python3
"""A skill asked about with the next thought, and no more at each rest in others' talk: on 30 December 28 of 34 new skills would have waited for a later question, and that one, as it was answered then, named the same skill 0 times of 28 (`a_skill_with_the_thought.py`, print 1527-t-30dec-withthought, #13331). "0 lost" says only that a question comes. Would it still name the skill?

    KEY=… python3 -B does_it_still_come.py RECORD --day 2026-12-30 --from 08:00 --to 20:00        our Qwen, one call at a time, 8 for each such skill at most; URL and MODEL as with `with_me.py`
    python3 -B does_it_still_come.py RECORD … --check                                             no model: how many there are, and how much later
    python3 -B does_it_still_come.py --test

RECORD: the folder with `day.*.jsonl`. **They are people's words. They go to the thinking's own model, as they did that day, and nowhere else: this prints numbers and the names of skills.**

**How:** each new skill that way (`--way`, by default the fourth: not at a rest, whoever is here) wouldn't ask about at its moment is asked for again, word for word as then, four times. Named in 3 of 4, it was that skill's own moment and no throw of the dice (Quiet's yardstick). Only then is the later question asked four times, word for word as well.
**Bar, before any run: 0 lost,** and lost is a skill's own moment whose later question names it in fewer than 2 of 4. With none of its own among them there's nothing that could be lost, and it says so.
**What it can't say:** the later question tells of what was picked meanwhile, as the lamp did pick it that day. By this way it wouldn't have been, so the lamp would name it rather oftener than here."""
import argparse, collections, datetime, json, pathlib, sys, tempfile  # noqa: E401

import a_shorter_skill_question as shorter
import a_skill_is_asked_once as once
import a_skill_with_the_thought as way_of
import no_skill_is_lost as lost
import what_never_changes_first as order
from a_skill_by_its_own import asked
from with_me import ZONE, of, rows, told

TIMES, OWN, STILL = 4, 3, 2


def later_ones(found, by, way, alone, selves):
    """[(the skill, when it was picked, when the later question goes out or None)]"""
    out = []
    for at in sorted(lost.new_ones(found)):
        for skill, ms, _ in way_of.play(found, by, way, alone, selves, {at})[1]:
            if ms != 0:
                out.append((skill, at, None if ms is None else at + ms))
    return out


def texts(folder, wanted):
    """{when a question on skills was asked: its messages, word for word}"""
    parts, out = {}, {}
    for row in rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("what") == "asked" and row["at_ms"] in wanted and of(row, "facts", "cause") == "skills" and of(row, "facts", "round") in (None, 1):
            messages = [{"role": one.get("role"), "content": told(one.get("content"), parts)} for one in of(row, "words", "messages") or []]
            if None not in [one["content"] for one in messages]:
                out[row["at_ms"]] = messages
    return out


def count(each, said, call=None):
    call, late, of_ = call or (lambda messages: shorter.call(messages)[0]), 0, []
    for skill, at, then in each:
        named = {}
        for when in (at, then):
            if when == then and (named[at][0] < OWN or then is None):
                break
            hits = done = 0
            for _ in range(TIMES):
                try:
                    hits, done, late = hits + (shorter.named(call(said[when]), {skill}) == skill), done + 1, 0
                except order.FAILS as why:
                    late += 1
                    if order.refused(why, late):
                        sys.exit("NO VERDICT: it was refused, or two failed in a row")
            named[when] = hits, done
        of_.append((skill, named[at], named.get(then), then and then - at))
        print(f"{len(of_)} of {len(each)}", flush=True)
    own = [one for one in of_ if one[1][0] >= OWN]
    gone = [one for one in own if one[2] is None or one[2][0] < STILL]
    print("\n| the skill | named again at its moment | named by the later question | later by |\n|---|---:|---:|---:|")
    for skill, then, after, ms in of_:
        print(f"| {skill} | {then[0]} of {then[1]} | {f'{after[0]} of {after[1]}' if after else 'not asked' if then[0] < OWN else 'no such question'} | {'–' if ms is None else f'{ms / 1000:.0f} s'} |")
    print(f"\n{len(of_)} new skills would wait. Their own moment, by {OWN} of {TIMES}: {len(own)}. **Of these lost: {len(gone)}**" + (": " + " · ".join(f"{name} {n}" for name, n in collections.Counter(one[0] for one in gone).most_common()) if gone else ""))
    print("\n" + ("MISSED" if gone else "HELD" if own else "HELD, and by this: none of them was a skill's own moment, all were thrown by the dice"))
    return not gone


def test():
    each = [("sip", 1, 5), ("sip", 2, 6), ("air", 3, None)]
    said = {at: [{"content": str(at)}] for at in (1, 2, 5, 6, 3)}
    answers = lambda words: lambda messages: words[messages[0]["content"]]
    assert count(each[:2], said, answers({"1": "sip: x", "5": "**sip**", "2": "none", "6": "none"})) is True
    assert count(each[:2], said, answers({"1": "sip", "5": "none", "2": "none", "6": "none"})) is False
    # None of its own: nothing to lose. One with no later question at all is lost where it was its own.
    assert count(each, said, answers({"1": "none", "2": "none", "3": "none"})) is True and count(each[2:], said, answers({"3": "air"})) is False
    both = (frozenset({"sip", "air"}), frozenset(), None)
    from why_a_skill_again import NONE, PICK
    found = [(1_000, both, NONE, None), (20_000, both, PICK, "air"), (50_000, both, NONE, None), (60_000, both, PICK, "sip")]
    by = way_of.begun(found, [(900, "event"), (49_900, "event")], [])
    assert later_ones(found, by, 4, {}, frozenset()) == [("air", 20_000, 50_000), ("sip", 60_000, None)], later_ones(found, by, 4, {}, frozenset())
    day = [{"what": "part", "is": "p", "text": "all"}, {"what": "asked", "id": "1", "at_ms": 20_000, "facts": {"cause": "skills", "round": 1}, "words": {"messages": [{"role": "system", "content": {"part": "p"}}]}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        assert texts(folder, {20_000, 50_000}) == {20_000: [{"role": "system", "content": "all"}]}
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="08:00")
    given.add_argument("--to", default="20:00")
    given.add_argument("--day", default="2026-12-30")
    given.add_argument("--way", type=int, default=4)
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    since, until = ms(given.begin), ms(given.to)
    found = asked(given.record, since, until)
    if not found:
        sys.exit("NOTHING READ: no question on skills in that time")
    _, gone, alone = once.beside(given.record, since, until)
    each = later_ones(found, way_of.begun(found, way_of.came_of(given.record, since), gone), given.way, alone, way_of.to_themselves(found))
    said = texts(given.record, {at for one in each for at in one[1:] if at})
    whole = [one for one in each if all(at in said for at in one[1:] if at)]
    print(f"\"{way_of.WAYS[given.way]}\": {len(each)} new skills wait, {len(whole)} with their texts. " + " · ".join(f"{name} {n}" for name, n in collections.Counter(one[0] for one in whole).most_common()))
    print(f"{2 * TIMES * len(whole)} calls at most", flush=True)
    if not given.check and whole:
        count(whole, said)


if __name__ == "__main__":
    main()
