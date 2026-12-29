#!/usr/bin/env python3
"""The thinking asks for some ten moves an hour by itself, most of them among people (29 Dec, row 3). What had come, each time it was asked what it wants to do, and how often did it then move?

    python3 -B why_it_moved.py RECORD [--day YYYY-MM-DD] [--from 08:02] [--to 18:57]        RECORD: the folder with `day.*.jsonl`
    python3 -B why_it_moved.py --test

No model is asked, no word is printed, nothing is written. Only steps that were asked count: one that only thinks is told so in its moment ("You have weighed all that came"), and the program takes its moves out. Each step
stands in one row, the first that fits: who is with it goes before who passes, and somebody before a thing.
- *with it*: a line for the lamp, its name, a talk, a face turned to it, a hand on it
- *somebody came or went* · *others talk*: a talk near it begins, stops or pauses · *somebody did something*: laughed, came near, raised a hand
- *different there now*, apart: a thing or the light, new or told in the ten minutes before; somebody who came or went, by its words; somebody who only sits otherwise. The last no longer asks from `802b8fa091` on
- *itself*: only an act or a word of its own had ended · *the room*: air, a sound, its health · *none of these*
A move is an act of the body, a look or a turn, as `with_me.MOVES` has it. Hours are the minutes in which a thought was had there, so that an empty morning isn't counted among people.

**It has no bar:** it says which row brings the moves. *Set before the run,* so that I don't pick by taste: the row with the most moves an hour in the room is looked at first, if it has a third of them or more and at least five.
Fewer: it waits for more of the day.

**The second table, since the desk (29 Dec, 11:19: 115 unasked moves an hour with people in front of it, 66 of them the thinking's):** which of the world's events brought the question, one by one (`weigh.rs`). An event that came
with others stands in each of their rows. *Again*: the same event had asked already in the two minutes before. **Set before its run:** an event that brings a fifth of the moves or more, and in half or more of its questions comes again
within two minutes, is no news there but what people at a desk do all the time. Then it asks once and not each time, and that is looked at first."""
import argparse
import collections
import datetime
import re

import what_is_different as differs
from with_me import KINDS, MOVES, ZONE, moments

# What `weigh.rs` takes for something new to weigh: each brings the question by itself, also in its own time.
NEW = {"arrived", "left", "known", "facing", "facing_away", "near", "moved_back", "touch", "hand_on", "hand_off", "called", "faced_line", "conversation", "conversation_over", "laughed", "hand_raised", "room_quiet", "room_busy",
       "sudden_sound", "air", "muted", "unmuted", "slide_shut", "slide_open", "quiet_hours", "quiet_hours_over", "health", "task_ended"}

ONLY_THINKS = "You have weighed all that came"
EVENTS = re.compile(r"^  - [^:\n]{1,24} ago: ([a-z_]+)", re.M)
DIFFERENT = re.compile(r'this is different there now: "([^"]*)"')
WITH_IT = {"called", "conversation", "conversation_over", "facing", "faced_line", "touch", "hand_on", "hand_off"}
CAME, TALK, DID = {"arrived", "left", "face_came", "face_gone", "known"}, {"talking", "talking_over", "paused"}, {"laughed", "near", "moved_back", "hand_raised", "facing_away", "sign"}
ROOM = {"air", "sudden_sound", "health", "room_busy", "room_quiet", "quiet_hours", "quiet_hours_over", "muted", "unmuted", "slide_shut", "slide_open", "task_began", "task_ended"}
LATELY = 600_000


def section(moment, head):
    # With more than twelve the oldest are left out, and a line above them says how many (`each_line`; Arena, 29 Dec, 19:53: without it the whole section read as empty).
    found = re.search(rf"^{head}[^\n]*:\n(?:  \(\d+ earlier, not told\)\n)?((?:  - .*\n?)*)", moment, re.M)
    return found[1] if found else ""


def why(moment, at, late):
    """The row of an asked moment. `late`: what was told as different in the ten minutes before, by its words."""
    events = set(EVENTS.findall(section(moment, "Events since the last moment")))
    heard = section(moment, "Heard since the last moment")
    if events & WITH_IT or "they said to you" in moment.split("What has happened since", 1)[-1] and "What has happened since" in moment or '"open":true' in heard:
        return "with it"
    if events & CAME:
        return "somebody came or went"
    if events & DID:
        return "somebody did something"
    if events & TALK or heard:
        return "others talk"
    for told in DIFFERENT.findall(moment):
        words = {word for word in re.findall(r"[a-z]+", told.lower()) if len(word) > 3}
        again = any(at - when < LATELY and words and len(words & old) * 2 > len(words) for when, old in late)
        late.append((at, words))
        if set(re.findall(r"[a-z]+", told.lower())) & differs.SOMEBODY:
            return "different there: somebody came or went" if differs.CAME.search(told) else "different there: somebody sits otherwise"
        return "different there: a thing, told before" if again else "different there: a thing, new"
    if events & ROOM:
        return "the room"
    return "itself" if "your act" in moment or "you said" in moment else "none of these"


def count(found):
    asked, moved, minutes, steps, late = collections.Counter(), collections.Counter(), collections.defaultdict(set), collections.Counter(), []
    for one in found:
        place, moment = one["where"], one["messages"][-1][1]
        minutes[place].add(one["at"] // 60_000)
        steps[place] += 1
        if ONLY_THINKS in moment:
            continue
        row = why(moment, one["at"], late)
        asked[place, row] += 1
        moved[place, row] += any(kind in MOVES for kind in one["wished"])
    return asked, moved, minutes, steps


def by_event(found):
    """{(place, event): [asked, moved, asked by it in the two minutes before too]}, and how many of each place moved at all."""
    rows, all_, last = collections.defaultdict(lambda: [0, 0, 0]), collections.Counter(), {}
    for one in found:
        moment, does = one["messages"][-1][1], any(kind in MOVES for kind in one["wished"])
        if ONLY_THINKS in moment:
            continue
        all_[one["where"]] += does
        for event in sorted(set(EVENTS.findall(section(moment, "Events since the last moment"))) & NEW) or ["none of them"]:
            row = rows[one["where"], event]
            row[0] += 1
            row[1] += does
            row[2] += event in last and one["at"] - last[event] < 120_000
            last[event] = one["at"]
    return rows, all_


def tell_events(rows, all_):
    for place in KINDS:
        its = sorted(((event, row) for (where_, event), row in rows.items() if where_ == place), key=lambda one: (-one[1][1], -one[1][0]))
        if its:
            print(f"\n{place}: what of the world's asked it, one by one\n\n| event | asked | it then moved | asked by it already within two minutes |\n|---|---:|---:|---:|")
            for event, (asked, moved, again) in its:
                mark = " ← no news here" if event != "none of them" and moved * 5 >= all_[place] and all_[place] and again * 2 >= asked else ""
                print(f"| {event} | {asked} | {moved} | {again}{mark} |")


def tell(asked, moved, minutes, steps):
    for place in KINDS:
        hours = len(minutes[place]) / 60
        if not hours:
            continue
        rows = sorted((row for where_, row in asked if where_ == place), key=lambda row: (-moved[place, row], -asked[place, row]))
        all_asked, all_moved = sum(asked[place, row] for row in rows), sum(moved[place, row] for row in rows)
        print(f"\n{place}, {len(minutes[place])} min, {steps[place]} thoughts, {all_asked} of them asked\n\n| what had come | asked | an hour | it then moved | an hour | of 100 |\n|---|---:|---:|---:|---:|---:|")
        for row in [*rows, "all"]:
            a, m = (all_asked, all_moved) if row == "all" else (asked[place, row], moved[place, row])
            print(f"| {row} | {a} | {a / hours:.0f} | {m} | {m / hours:.1f} | {100 * m / a:.0f} |" if a else f"| {row} | 0 | | 0 | | |")
        if place == "in the room" and rows:
            most = moved[place, rows[0]]
            print(f"\nlooked at first: {rows[0]}" if most >= 5 and most * 3 >= all_moved else "\nno row has a third and five: it waits for more of the day")


def test():
    page = lambda text, at, wished=(), where="in the room": {"at": at, "messages": [("system", "x"), ("user", text)], "where": where, "wished": list(wished)}
    event = lambda *names: "Events since the last moment:\n" + "".join(f"  - 0 s ago: {name}\n" for name in names)
    told = lambda words: f'What has happened since, oldest first:\n  - 3 s ago, you looked where you had looked 2 min before, and this is different there now: "{words}"\n'
    found = [page(event("arrived", "air"), 0, ["look"]), page(event("called", "arrived"), 1_000), page(event("talking (h-1)"), 2_000), page(told("a green bottle beside the keyboard"), 3_000, ["act"]),
             page(told("the green bottle beside that keyboard"), 60_000), page(told("the man leans forward, his hand at his chin"), 61_000), page(told("another person has appeared"), 62_000),
             page(event("health"), 63_000), page("What has happened since, oldest first:\n  - 1 s ago, your act: look (did)\n", 64_000), page(ONLY_THINKS + event("arrived"), 65_000, ["look"]), page("Heard since the last moment:\n  - x\n", 66_000)]
    many = "Events since the last moment:\n  (3 earlier, not told)\n" + "  - 0 s ago: arrived\n" * 12
    assert section(many, "Events since the last moment").count("arrived") == 12 and why(many, 0, []) == "somebody came or went"
    asked, moved, minutes, steps = count(found)
    rows = {row: n for (_, row), n in asked.items()}
    assert rows == {"somebody came or went": 1, "with it": 1, "others talk": 2, "different there: a thing, new": 1, "different there: a thing, told before": 1, "different there: somebody sits otherwise": 1,
                    "different there: somebody came or went": 1, "the room": 1, "itself": 1}, rows
    assert sum(moved.values()) == 2 and steps["in the room"] == 11 and len(minutes["in the room"]) == 2
    tell(asked, moved, minutes, steps)
    glances = [page(event("facing (f1)"), 1_000 * n, ["look"] if n % 2 else []) for n in range(6)] + [page(event("called"), 9_000)]
    rows, all_ = by_event(glances)
    assert rows["in the room", "facing"] == [6, 3, 5] and rows["in the room", "called"] == [1, 0, 0] and all_["in the room"] == 3, rows
    tell_events(rows, all_)
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--from", dest="begin", default="08:02")
    given.add_argument("--to", default="18:57")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)
    found = moments(given.record, ms(given.begin), ms(given.to))
    tell(*count(found))
    return tell_events(*by_event(found))


if __name__ == "__main__":
    main()
