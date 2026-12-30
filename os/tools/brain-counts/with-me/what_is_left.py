#!/usr/bin/env python3
"""Row 3, while no talk is open: which of the thinking's moves does "what stays is no news" (`af2bbd47a6`, laid on the evening of 29 Dec) take away, and what is left to look at after it?

    python3 -B what_is_left.py RECORD [--day YYYY-MM-DD] [--from 10:44] [--to 12:00]        RECORD: the folder with `day.*.jsonl`, of a build before it
    python3 -B what_is_left.py --test
    … --lines        for the Mac it runs on alone, never for a print: what the look had said on those pages of the sixth table that were asked, "somebody only sits otherwise" or "passes, the room busy", for somebody to read. The table goes by
                     the words, the program by the look's own yes or no whether a *thing* is different: "they hold a cup now" is a thing to the one and somebody to the other

No model is asked, no word is printed, nothing is written. Each thought that was asked what it wants to do while no talk was open, by whether it would be asked with that build (`Stream::is_asked`, `View::waits_for_it`, `weigh::is_new`):
- *still asked, somebody waits*: a hand on it, or somebody in need · *still asked, something new*: an event that is news there (all but facing, facing_away, near, moved_back), or a line for the lamp
- *not by the record*: nothing of that, and a face turned to it or one of those four alone had it asked. These go; at most so many, as a find of its own or an act that went wrong asks as well and isn't told apart here
- *can't tell*: none of all that. Its voice may have owed an answer, or something it looked up had come: the record's world doesn't say
A move is a wish for one (`with_me.MOVES`), not a move that began: the shares count, not the sums. **It says too much is gone where a wish that isn't asked for now comes with the next question.**

**The second table, 29 Dec, 16:00:** of those that can't be told, 18 of 72, what its own page says had come. *Set before its run:* the one with half of their moves or more, from ten moves on, is looked at first; none: left alone.
**The third, 16:30:** others talk, 40 of those 68 over the day. *Set before its run:* two thirds of their moves with nobody here, and half of them within two minutes of the voice before: then a voice where nobody is is news as it begins and not at each line.
**The fourth, 16:45** *(the third said: another door)*: its page says by itself why it is asked. *Set before its run:* the door with half of the moves or more, from ten on, is looked at; none: left alone.
**The fifth, 17:00** *(the fourth said: all 68 by "something is new")*: in that day's build whatever its second look found was new, how somebody sits too. *Set before its run:* half of the moves or more by what the evening's build no
longer takes for new: nothing to build. Fewer: left alone, as no cause is left that I could name.

**The sixth, 30 Dec, 3:06, for a build that has `802b8fa091`:** did a look that isn't news there have it asked? The fifth can't say: what the look found stands on the page, news or not. So all pages outside a talk without another reason that can be told, asked or not: where "somebody only sits otherwise" or "somebody passes, the room busy" is newly told it may not be asked more often than where its look found nothing.
What goes beyond that is laid to the piece, and its share of the moves there. *The PM's bar, set at 2:49 before the day:* at most 1 in 20 of all moves outside a talk; more, and the piece comes out. Fewer than 30 such pages or 30 moves: too few to say.
*Reviewer 5's row, 3:17 (8198593274):* a find comes where people are, and there it's asked more often for other reasons too. So once more against the pages with somebody there alone. Missed by all pages and not by those: the room did it, and not the piece. Without a miss nobody needs it.

**Set before the run.** Of the moves: half or more go: the build is worth what was said of it, and the evening shows it. Under a third: said so at once, as then the row needs another mend for tomorrow night. Of those still asked by
something new, the one event with the most moves, if it has a third of them and at least five, is looked at first. Fewer than 30 moves in all: too few."""
import argparse
import bisect
import collections
import datetime
import json
import os
import re
import sys
import tempfile

import why_it_moved as why
from with_me import MOVES, ZONE, moments, of, rows

STAYS = {"facing", "facing_away", "near", "moved_back"}
WAITS, NEWS, GOES, UNKNOWN = "still asked, somebody waits", "still asked, something new", "not by the record: they go", "can't tell"


def row(one):
    moment = one["messages"][-1][1]
    events = set(why.EVENTS.findall(why.section(moment, "Events since the last moment")))
    news = events & (why.NEW - STAYS)
    if "What has happened since" in moment and "they said to you" in moment.split("What has happened since", 1)[-1] or '"open":true' in why.section(moment, "Heard since the last moment"):
        news = news | {"a line for the lamp"}
    if one["waits"]:
        return WAITS, news
    if news:
        return NEWS, news
    return (GOES if events & STAYS or one["turned"] else UNKNOWN), news


WAITING = ("a hand pushes its body", "a hand on its head", "somebody in need")


def waiting(found):
    """{(who is said to wait, whether a face is in view): [asked, moved]} of those asked as somebody waits, with no talk open. A head that sticks was told as a hand all morning, in an empty room (the PM, 8207029585 on #13196, 30 Dec)."""
    out = collections.defaultdict(lambda: [0, 0])
    for one in found:
        if one["talk"] or why.ONLY_THINKS in one["messages"][-1][1] or not one["waits"]:
            continue
        world = one.get("world") or {}
        who = [name for name, holds in zip(WAITING, (of(world, "self", "hand", "pushed") is True, of(world, "signals", "head", "hand") is True, bool(of(world, "signals", "in_need_us")))) if holds]
        its = out[" and ".join(who) or "not known", "a face in view" if (world.get("people_in_view") or 0) > 0 else "nobody in view"]
        its[0], its[1] = its[0] + 1, its[1] + any(kind in MOVES for kind in one["wished"])
    return out


def tell_waiting(out):
    print("\n| asked as somebody waits: who | in its picture | asked | moves |\n|---|---|---:|---:|")
    for (who, seen), (asked, moved) in sorted(out.items(), key=lambda one: (-one[1][1], one[0])):
        print(f"| {who} | {seen} | {asked} | {moved} |")


def untold(found):
    """{what the page itself says had come: [asked, moved]} of those that can't be told by the events (`why_it_moved.why`): what its second look found, a line heard, its own act or word that ended."""
    out, late = collections.defaultdict(lambda: [0, 0]), []
    for one in found:
        moment = one["messages"][-1][1]
        if one["talk"] or why.ONLY_THINKS in moment:
            continue
        # Each in its turn, so that what was told before is known as told.
        name = why.why(moment, one["at"], late)
        if row(one)[0] == UNKNOWN:
            out[name][0] += 1
            out[name][1] += any(kind in MOVES for kind in one["wished"])
    return out


SAYS = (("its voice is answering somebody", "They are talking with you, and your voice is answering them"), ("somebody is turned to it or talks with it", "Somebody is turned to you or talking with you now."),
        ("something is new", "Something is new since you last chose what to do."))


def by_its_page(found):
    """{(what its page says, whether a thought just before was let go or failed): [asked, moved]} of those that can't be told by the events. `gone`: ms of each ask that brought no whole answer."""
    out = collections.defaultdict(lambda: [0, 0])
    for one in found:
        moment = one["messages"][-1][1]
        if one["talk"] or why.ONLY_THINKS in moment or row(one)[0] != UNKNOWN:
            continue
        says = next((name for name, words in SAYS if words in moment), "none of these")
        its = out[says, "after one that brought nothing" if one.get("again") else "after a whole one"]
        its[0], its[1] = its[0] + 1, its[1] + any(kind in MOVES for kind in one["wished"])
    return out


def mark(found, asks):
    """Each thought knows whether the ask before it brought no whole answer: what was new then stays new, and its event stood on that page. `asks`: the ms of every first ask of a thought."""
    whole, asks = {one["at"] for one in found}, sorted(asks)
    for one in found:
        n = bisect.bisect_left(asks, one["at"]) - 1
        one["again"] = n >= 0 and asks[n] not in whole and one["at"] - asks[n] < 60_000
    return found


def asks_of(folder):
    return [line["at_ms"] for line in rows(folder) if line.get("by") == "stream" and line.get("what") == "asked" and (line.get("facts") or {}).get("round") == 1
            and line["facts"].get("cause") in ("clock", "change")]      # and no question beside the steps, `skills` or `once`: none of those ends as a whole thought


THING, PASSED, PASSED_BUSY, SITS, NOTHING = LOOKS = ("a thing or the light", "somebody came or went, the room not busy", "somebody came or went, the room busy", "somebody only sits otherwise", "its look had found nothing")
THERE = "… of those with somebody there"


def by_its_look(found, pages=False, lines=None):
    """{what its second look had told as different: [asked, moved]} of those that can't be told by the events, whatever else the page says. In the build of 29 Dec's day each of them was new; from its evening on only the first two are (`Fresh::saw`). `pages`: [all such pages, asked or not, asked, moved]."""
    out, before = {name: [0, 0, 0] for name in (*LOOKS, THERE)}, set()
    for one in sorted(found, key=lambda one: one["at"]):
        moment = one["messages"][-1][1]
        lines_ = why.DIFFERENT.findall(moment)
        # What was found is told for as long as there is room. New is what the page before hadn't, unless that one brought nothing.
        fresh = [line for line in lines_ if line not in before]
        before = set(lines_)
        if one["talk"] or row(one)[0] != UNKNOWN:
            continue
        kinds = set()
        for line in lines_ if one.get("again") else fresh:
            somebody = set(re.findall(r"[a-z]+", line.lower())) & why.differs.SOMEBODY
            kinds.add(THING if not somebody else SITS if not why.differs.CAME.search(line) else PASSED_BUSY if (one.get("world") or {}).get("room") == "busy" else PASSED)
        if lines is not None and why.ONLY_THINKS not in moment and not kinds & {THING, PASSED} and kinds:
            lines.append((one["at"], [line for line in (lines_ if one.get("again") else fresh)]))
        name, asked, world = next((name for name in LOOKS if name in kinds), NOTHING), why.ONLY_THINKS not in moment, one.get("world") or {}
        there = (world.get("people_in_view") or 0) > 0 or (world.get("here") or {}).get("someone") is not False
        for its in [out[name]] + [out[THERE]] * (name == NOTHING and there):
            its[0], its[1], its[2] = its[0] + 1, its[1] + asked, its[2] + (asked and any(kind in MOVES for kind in one["wished"]))
    return out if pages else {name: out[name][1:] for name in LOOKS}


def laid_to_it(out, against=NOTHING):
    """The moves that go with being asked more often where the look told what isn't news than where it found nothing."""
    every, asked, _ = out[against]
    base, laid = asked / every if every else 0, 0
    for name in (PASSED_BUSY, SITS):
        pages, asked, moved = out[name]
        laid += moved * max(0, asked - base * pages) / asked if asked else 0
    return laid


def tell_laid(out, moves):
    print("\n| no other reason told; its second look had newly told | pages | asked | of 100 pages | moves |\n|---|---:|---:|---:|---:|")
    for name, (pages, asked, moved) in out.items():
        print(f"| {'no such find, or no look' if name == NOTHING else name} | {pages} | {asked} | {100 * asked / max(pages, 1):.0f} | {moved} |")
    laid = laid_to_it(out)
    few = moves < 30 or out[PASSED_BUSY][0] + out[SITS][0] < 30 or out[NOTHING][0] < 30
    there = laid_to_it(out, THERE)
    said = "too few to say" if few else "held: 1 in 20 at most" if laid * 20 <= moves else "missed, and too few pages with somebody there to say whose it is" if out[THERE][0] < 30 else "missed by the room and not by the piece" if there * 20 <= moves else "missed: it comes out"
    print(f"\nlaid to a look that is no news: {laid:.1f} of {moves} moves outside a talk, {there:.1f} against pages with somebody there alone · {said}")
    return said


def tell_look(out):
    print("\n| can't tell by the events; its second look had told | asked | moves |\n|---|---:|---:|")
    for name, (asked, moved) in out.items():
        print(f"| {name} | {asked} | {moved} |")
    total, gone = sum(moved for _, moved in out.values()), out[PASSED_BUSY][1] + out[SITS][1]
    print("\n" + ("fewer than 10 moves: too few" if total < 10 else "the evening's build has it: nothing to build" if gone * 2 >= total else "left alone: what's left has no cause of its own that I can name"))


def tell_page(out):
    print("\n| can't tell by the events; asked, as its page says, as | and the ask before it | asked | moves |\n|---|---|---:|---:|")
    for (says, before), (asked, moved) in sorted(out.items(), key=lambda one: (-one[1][1], -one[1][0], one[0])):
        print(f"| {says} | {before} | {asked} | {moved} |")
    total = sum(moved for _, moved in out.values())
    top = max(out.items(), key=lambda one: one[1][1], default=None)
    print("\n" + ("fewer than 10 moves: too few" if total < 10 else f"the door: {top[0][0]}, {top[0][1]}" if top[1][1] * 2 >= total else "no one door has half: left alone"))


def voices(found):
    """{(who is there, the room): [asked, moved, asked by a voice within two minutes before too]} of those where others talk and no event tells it: the lamp is asked by a voice where nobody is at it (`stream.rs`, `spoke && nobody`)."""
    out, late, last = collections.defaultdict(lambda: [0, 0, 0, 0]), [], None
    for one in sorted(found, key=lambda one: one["at"]):
        moment = one["messages"][-1][1]
        if one["talk"] or why.ONLY_THINKS in moment:
            continue
        name = why.why(moment, one["at"], late)
        if row(one)[0] != UNKNOWN or name != "others talk":
            continue
        world = one.get("world") or {}
        there = "nobody here" if of(world, "here", "someone") is False else "somebody here" if of(world, "here", "someone") is True else "not known who is here"
        its, does, again = out[there, str(world.get("room") or "not said")], any(kind in MOVES for kind in one["wished"]), last is not None and one["at"] - last < 120_000
        its[0], its[1], its[2], its[3] = its[0] + 1, its[1] + does, its[2] + again, its[3] + (does and again)
        last = one["at"]
    return out


def tell_voices(out):
    print("\n| others talk, no event | the room | asked | moves | asked by a voice in the two minutes before | moves of those |\n|---|---|---:|---:|---:|---:|")
    for (there, room), its in sorted(out.items(), key=lambda one: (-one[1][1], -one[1][0], one[0])):
        print(f"| {there} | {room} | " + " | ".join(map(str, its)) + " |")
    moved, alone, again = sum(its[1] for its in out.values()), sum(its[1] for (there, _), its in out.items() if there == "nobody here"), sum(its[3] for its in out.values())
    print("\n" + ("fewer than 10 moves: too few" if moved < 10 else "a voice is news once, and not at each of its lines: worth a mend" if alone * 3 >= moved * 2 and again * 2 >= moved else
                  "it is another door than the voice with nobody here" if alone * 3 < moved * 2 else "each time a new voice: it stays"))


def tell_untold(out):
    print("\n| can't tell by the events; its page says | asked | moves |\n|---|---:|---:|")
    for name, (asked, moved) in sorted(out.items(), key=lambda one: (-one[1][1], -one[1][0], one[0])):
        print(f"| {name} | {asked} | {moved} |")
    total = sum(moved for _, moved in out.values())
    top = max(out.items(), key=lambda one: one[1][1], default=None)
    print("\n" + ("fewer than 10 moves: too few" if total < 10 else f"looked at first: {top[0]}" if top[1][1] * 2 >= total else "no one of them has half: left alone"))


def count(found):
    asked, moved, by = collections.Counter(), collections.Counter(), collections.defaultdict(lambda: [0, 0])
    for one in found:
        if one["talk"] or why.ONLY_THINKS in one["messages"][-1][1]:
            continue
        name, news = row(one)
        does = any(kind in MOVES for kind in one["wished"])
        asked[name] += 1
        moved[name] += does
        for event in news if name == NEWS else ():
            by[event][0] += 1
            by[event][1] += does
    return asked, moved, by


def tell(asked, moved, by):
    total, left = sum(moved.values()), moved[NEWS]
    print("no talk open\n\n| with the evening's build | asked | it then wished to move | of 100 moves |\n|---|---:|---:|---:|")
    for name in (GOES, NEWS, WAITS, UNKNOWN):
        print(f"| {name} | {asked[name]} | {moved[name]} | {100 * moved[name] / total if total else 0:.0f} |")
    print("\n| still asked by | asked | moves |\n|---|---:|---:|")
    order = sorted(by.items(), key=lambda one: (-one[1][1], -one[1][0], one[0]))
    for event, (n, moves) in order:
        print(f"| {event} | {n} | {moves} |")
    if total < 30:
        return print("\nfewer than 30 moves: too few")
    share = moved[GOES] / total
    print("\n" + ("half or more go" if share >= 0.5 else "under a third go: another mend is needed" if share < 1 / 3 else "between a third and a half go"))
    if order and order[0][1][1] >= 5 and order[0][1][1] * 3 >= left:
        print(f"looked at first: {order[0][0]}")


def test():
    event = lambda *names: "Events since the last moment:\n" + "".join(f"  - 0 s ago: {name}\n" for name in names)
    page = lambda text, wished=(), **more: {"messages": [("user", text)], "wished": list(wished), "waits": False, "talk": False, "turned": False, **more}
    look = [next(iter(MOVES))]
    found = [page(event("facing (f1)"), look), page(event("near (f1)", "arrived (f1)"), look), page("", look, turned=True), page("", look), page(event("facing"), look, waits=True), page(event("called"), look, talk=True),
             page(why.ONLY_THINKS + event("arrived"), look), page('Heard since the last moment:\n  - {"open":true}\n'), page(event("face_came"))]
    asked, moved, by = count(found)
    assert asked == {GOES: 2, NEWS: 2, UNKNOWN: 2, WAITS: 1} and moved == {GOES: 2, NEWS: 1, UNKNOWN: 1, WAITS: 1}, (asked, moved)
    assert dict(by) == {"arrived": [1, 1], "a line for the lamp": [1, 0]}, dict(by)
    tell(asked, moved, by)
    tell(*count(found[:1] * 20 + [page(event("arrived"), look)] * 12))
    told = 'What has happened since, oldest first:\n  - 3 s ago, you looked where you had looked 2 min before, and this is different there now: "a red box"\n'
    seen = untold([page(told, look, at=0), page(told, look, at=1_000, turned=True), page("What has happened since, oldest first:\n  - 1 s ago, your act: nod (did)\n", at=2_000), page(event("talking (h-1)"), look, at=3_000), page(event("arrived"), look, at=4_000)])
    assert dict(seen) == {"different there: a thing, new": [1, 1], "itself": [1, 0], "others talk": [1, 1]}, dict(seen)
    tell_untold(seen)
    tell_untold({"itself": [20, 8], "others talk": [9, 4]})
    empty = {"here": {"someone": False}, "room": "quiet"}
    talks = voices([page(event("talking (h-1)"), look, at=at, world=empty) for at in (0, 60_000, 300_000)] + [page(event("talking (h-1)"), at=310_000, world={"here": {"someone": True}, "room": "busy"})])
    assert dict(talks) == {("nobody here", "quiet"): [3, 3, 1, 1], ("somebody here", "busy"): [1, 0, 1, 0]}, dict(talks)
    tell_voices(talks)
    tell_voices({("nobody here", "quiet"): [90, 12, 70, 9], ("somebody here", "busy"): [9, 2, 0, 0]})
    new, turned = SAYS[2][1], SAYS[1][1]
    pages = mark([page(new, look, at=1_000), page(new, look, at=3_000), page(turned, at=4_000), page(event("arrived") + new, look, at=5_000)], [1_000, 2_000, 3_000, 4_000, 5_000])
    assert dict(by_its_page(pages)) == {("something is new", "after a whole one"): [1, 1], ("something is new", "after one that brought nothing"): [1, 1], (SAYS[1][0], "after a whole one"): [1, 0]}, dict(by_its_page(pages))
    tell_page(by_its_page(pages))
    differs = lambda words: f'this is different there now: "{words}"\n'
    busy, sits = {"world": {"room": "busy"}}, differs("the man leans forward")
    looks = [page(sits, look, at=1_000), page(sits, look, at=2_000), page(sits + differs("another person has appeared"), look, at=3_000, **busy), page(differs("another person has left"), look, at=4_000), page(differs("a red box") + differs("the man leans back"), look, at=5_000),
             page(differs("a red box"), at=6_000, again=True), page(event("arrived") + differs("a cup"), look, at=7_000)]
    assert by_its_look(looks) == {THING: [2, 1], PASSED: [1, 1], PASSED_BUSY: [1, 1], SITS: [1, 1], NOTHING: [1, 1]}, by_its_look(looks)
    tell_look(by_its_look(looks))
    tell_look({**{name: [0, 0] for name in LOOKS}, SITS: [30, 9], THING: [9, 3]})
    pushed, need = {"self": {"hand": {"pushed": True}}}, {"signals": {"in_need_us": 5}, "people_in_view": 1}
    waited = waiting([page("", look, waits=True, world=pushed), page("", waits=True, world=pushed), page("", look, waits=True, world=need), page("", look, waits=True, talk=True, world=pushed), page(why.ONLY_THINKS, look, waits=True, world=pushed), page("", look, world=pushed)])
    assert dict(waited) == {(WAITING[0], "nobody in view"): [2, 1], (WAITING[2], "a face in view"): [1, 1]}, dict(waited)
    tell_waiting(waited)
    by_its_look(looks, lines=(read := []))
    assert [at for at, _ in read] == [1_000, 3_000] and read[0][1] == ["the man leans forward"], read
    # Told on a page that isn't asked: a page, and no ask. Asked as seldom as where nothing was found: not the piece's, whatever moves came. Asked each time: its moves are.
    idle = page(why.ONLY_THINKS + sits, at=1_000)
    assert by_its_look([idle], pages=True)[SITS] == [1, 0, 0] and by_its_look([idle])[SITS] == [0, 0]
    works = {**{name: [0, 0, 0] for name in LOOKS}, NOTHING: [1_000, 60, 9], THERE: [300, 30, 6], SITS: [200, 12, 6], PASSED_BUSY: [100, 6, 3]}
    assert laid_to_it(works) == 0 and tell_laid(works, 60) == "held: 1 in 20 at most"
    fails = {**works, SITS: [200, 200, 30]}
    crowd = {**works, NOTHING: [4_000, 40, 9], THERE: [300, 60, 6], SITS: [200, 40, 12]}
    assert tell_laid(crowd, 60) == "missed by the room and not by the piece" and "whose it is" in tell_laid({**crowd, THERE: [29, 6, 1]}, 60)
    room = by_its_look([page("", at=1_000, world={"here": {"someone": False}}), page("", at=2_000, world={"people_in_view": 1, "here": {"someone": False}}), page(why.ONLY_THINKS, at=3_000, world={"here": {"someone": True}})], pages=True)
    assert room[NOTHING] == [3, 2, 0] and room[THERE] == [2, 1, 0], room
    assert 28 < laid_to_it(fails) < 28.4 and tell_laid(fails, 90) == "missed: it comes out" and tell_laid(works, 29) == tell_laid({**works, SITS: [9, 9, 9], PASSED_BUSY: [0, 0, 0]}, 60) == "too few to say"
    # A day as the lamp writes it, through the same reader: a face alone, a talk, a hand on it, and an answer that broke off.
    worlds = ({"facing_lamp": 1}, {"facing_lamp": 1, "conversation_open": True}, {"signals": {"head": {"hand": True}}}, {"facing_lamp": 1})
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "day.1.jsonl"), "w") as file:
            for n, world in enumerate(worlds):
                about = {"by": "stream", "id": f"s-{n}", "at_ms": 1_000 * n}
                for more in ({"what": "facts", "facts": {}, "words": {"world": world}}, {"what": "asked", "facts": {"round": 1, "cause": "clock"}, "words": {"messages": [{"role": "user", "content": event("facing")}]}},
                             {"what": "answered", "facts": {"ended": "whole" if n < 3 else "cut"}, "words": {"text": f"seeing: a desk\nactions:\n- {look[0]}: x\n"}}):
                    file.write(json.dumps({**about, **more}) + "\n")
        asked, moved, _ = count(moments(folder, 0, 10_000))
        assert asks_of(folder) == [0, 1_000, 2_000, 3_000]
        with open(os.path.join(folder, "day.2.jsonl"), "w") as file:
            file.write(json.dumps({"by": "stream", "id": "s-0-fits", "at_ms": 500, "what": "asked", "facts": {"round": 1, "cause": "skills"}, "words": {}}) + "\n")
        assert asks_of(folder) == [0, 1_000, 2_000, 3_000]
    assert asked == moved == {GOES: 1, WAITS: 1}, (asked, moved)
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--from", dest="begin", default="10:44")
    given.add_argument("--to", default="12:00")
    given.add_argument("--test", action="store_true")
    given.add_argument("--lines", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)
    asks = asks_of(given.record)
    found = mark(moments(given.record, ms(given.begin), ms(given.to)), asks)
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%d %b, %H:%M:%S")  # noqa: E731
    span = f"the record's thoughts lie between {clock(min(asks))} and {clock(max(asks))}" if asks else "the record has no thought at all"
    # Tables of noughts read like a calm hour (print 4041, 30 Dec: the test memory writes its record elsewhere).
    if not found:
        sys.exit(f"NOTHING READ from {given.begin} to {given.to}: {span}")
    print(f"{len(found)} whole thoughts, {clock(min(one['at'] for one in found))} to {clock(max(one['at'] for one in found))}; {span}\n")
    if given.lines:
        by_its_look(found, lines=(read := []))
        for at, said in read:
            print(clock(at), "·", " / ".join(said))
        return print(f"\n{len(read)} pages. Each: is a thing different in it, or only somebody?")
    counted = count(found)
    tell(*counted)
    tell_untold(untold(found))
    tell_voices(voices(found))
    tell_page(by_its_page(found))
    tell_look(by_its_look(found))
    tell_waiting(waiting(found))
    return tell_laid(by_its_look(found, pages=True), sum(counted[1].values()))


if __name__ == "__main__":
    main()
