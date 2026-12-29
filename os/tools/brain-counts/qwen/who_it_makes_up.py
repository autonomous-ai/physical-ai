#!/usr/bin/env python3
"""Asked what it wants to do, with nobody in view and nobody here, the thinking says in about 30 of 100 that somebody is there; when it only thinks, in 1 of 90 (`what_it_sees.py`, 0704-2684, 29 Dec). What goes with it?

    who_it_makes_up.py RECORD ...     # each the folder with `day.*.jsonl`, packed or plain; no model is asked
    who_it_makes_up.py --test

Of the thoughts asked while `world/state` had nobody in view and nobody here, with no line heard in them, each kind apart: asked, and only thinking. Prints numbers, the names of the world's events and of its own kinds
of act, and which word of a fixed list named somebody. Never a sentence, and nothing is written.

It isn't asked by chance: something new has come, and that may be somebody who just left. So both kinds are set beside each other in the same rows:
- how long ago a face was last in view · whether its own words of the picture before name somebody · whether a picture went with it · which events the moment tells of
- of those that name somebody: by which word, and what it then does. A talk or a turn to somebody who isn't there is what a person would notice.

**Set before the run.** Is it the question itself? Then the asked ones name somebody more often than the thinking ones *in the same row*, with a face gone for a minute or more, nobody named before and no event of a
person: more than 1 of 10 there, from 20 on, and the question is mended. Is it one row alone, somebody who has just gone or its own words before? Then that is where it is mended, and the question stays. Fewer than 20 in
that row say nothing."""
import collections
import re
import sys

import what_it_sees as sees

EVENTS = re.compile(r"^  - [^:\n]{1,24} ago: ([a-z_]+)", re.M)
# `WorldEventKind`'s own names, those that tell of somebody.
OF_A_PERSON = {"arrived", "left", "touch", "hand_on", "hand_off", "face_came", "face_gone", "known", "facing", "facing_away", "near", "moved_back", "talking", "talking_over", "conversation",
               "conversation_over", "room_busy", "laughed", "called", "faced_line", "hand_raised", "heard", "judged", "said", "sign"}
ACTS = re.compile(r"^- ([a-z_ ]{2,24})(?::|$)", re.M)


def rows_of(moment, world):
    told = re.search(r'^What you saw [^"\n]*: "([^"\n]*)"', moment, re.M)
    before = "no words of a picture before" if not told else "its words before name somebody" if sees.somebody(told[1]) else "its words before name nobody"
    section = re.search(r"^Events since the last moment:\n((?:  - .*\n?)*)", moment, re.M)
    events = sorted(set(EVENTS.findall(section[1]))) if section else []
    person = bool(OF_A_PERSON & set(events))
    face = sees.since_face(world)
    picture = "no picture" if "No picture from your camera" in moment else "a picture"
    plain = face.startswith("a minute") and before != "its words before name somebody" and not person
    return [f"a face {face}", before, picture, "an event of a person" if person else "no event of a person", *(f"event {event}" for event in events),
            "A MINUTE OR MORE, NOBODY NAMED, NO EVENT OF A PERSON" if plain else "one of these three"]


def count(found):
    of, saw, words, acts = (collections.Counter() for _ in range(4))
    for _, _, moment, _, world, text, _ in found:
        there = (world.get("people_in_view") or 0) > 0 or sees.with_me.of(world, "here", "someone") is not False
        if there or "Heard since the last moment:" in moment:
            continue
        kind = "thinks" if "You have weighed all that came" in moment else "asked"
        people = sees.field(text, "the people")
        names = sees.somebody(people)
        for row in ["all", *rows_of(moment, world)]:
            of[kind, row] += 1
            saw[kind, row] += names
        if names:
            words[kind, sees.PERSON.search(people)[0].lower()] += 1
        done = set(ACTS.findall(text.split("actions:", 1)[1])) or {"nothing"}
        for act in done:
            acts[kind, names, act] += 1
    return of, saw, words, acts


def show(of, saw, words, acts):
    cell = lambda kind, row: f"{saw[kind, row]} of {of[kind, row]}" + (f" ({100 * saw[kind, row] / of[kind, row]:.0f})" if of[kind, row] >= 10 else "")
    names = {row for _, row in of}
    print("| nobody there, nothing heard: it says somebody is | asked | only thinks |\n|---|---:|---:|")
    for row in ["all", *sorted(names - {"all"})]:
        print(f"| {row} | {cell('asked', row)} | {cell('thinks', row)} |")
    for kind in ("asked", "thinks"):
        print(f"\n{kind}, by the word: " + (" · ".join(f"{word} {n}" for (one, word), n in words.most_common() if one == kind) or "none"))
        for names in (True, False):
            print(f"{kind}, {'somebody' if names else 'nobody'} named, what it does: " + (" · ".join(f"{act} {n}" for (one, who, act), n in acts.most_common() if (one, who) == (kind, names)) or "none"))


def test():
    world = lambda ago: {"people_in_view": 0, "here": {"someone": False}, "seen": {"face_ms_ago": ago}}
    asked = 'You see no face now.\nEvents since the last moment:\n  - 2 s ago: air\nWhat you saw 9 s ago: "a desk, no one"\n'
    thinks = "You have weighed all that came, and what you chose stands\n"
    says = lambda people, act: f"the people: {people}\nthought: a\nactions:\n{act}"
    of, saw, words, acts = count([
        (0, "", asked, "", world(90_000), says("someone at the desk", "- talk: greet them"), 1),
        (0, "", asked.replace("air", "left"), "", world(4_000), says("no one", "nothing"), 1),
        (0, "", thinks, "", world(90_000), says("no one", "nothing"), 1),
        (0, "", asked + "Heard since the last moment:\n", "", world(1), says("someone", ""), 1),
        (0, "", asked, "", {"people_in_view": 1}, says("someone", ""), 1)])
    plain = "A MINUTE OR MORE, NOBODY NAMED, NO EVENT OF A PERSON"
    assert (of["asked", "all"], saw["asked", "all"], of["thinks", "all"]) == (2, 1, 1)
    assert (of["asked", plain], saw["asked", plain], of["asked", "event left"], of["thinks", plain]) == (1, 1, 1, 1)
    assert words == {("asked", "someone"): 1} and acts["asked", True, "talk"] == 1 and acts["asked", False, "nothing"] == 1
    show(of, saw, words, acts)
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        for folder in sys.argv[1:]:
            print(f"\n## record {sys.argv.index(folder)}\n")
            show(*count(sees.thoughts(folder, 0, float("inf"))))
