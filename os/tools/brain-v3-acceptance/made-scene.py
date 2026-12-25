#!/usr/bin/env python3
"""Scenes made from a number, for a count: made-scene.py KIND SEED FOLDER

One scene played a hundred times is one test a hundred times. Here each number gives another scene of its KIND, the same one each time for
the same number: what is asked, when, and in which order. It writes in FOLDER `made.scene`, the talk's script `made.model.json`, and
`cases.json`, what check.py counts, one line for each (`CASE ok` or `CASE bad`)."""

import json
import os
import random
import sys

THINGS = ("eggs", "tea", "pasta", "laundry", "bread", "soup", "rice", "oven", "plants", "cake", "pizza", "coffee", "dishes", "potatoes",
          "phone", "window", "stretch", "heater")
WORDS = {15: "fifteen", 20: "twenty", 25: "twenty five", 30: "thirty", 40: "forty", 45: "forty five", 50: "fifty", 60: "sixty"}


def at(seconds):
    return f"{int(seconds) // 60}:{seconds - int(seconds) // 60 * 60:04.1f}"


def timers(draw):
    """Eight timers: set one after another, so several run at once; one is called off, and one falls due while somebody talks."""
    things = draw.sample(THINGS, 8)
    events, turns, cases = [(4, "arrive"), (7, "sit")], [], []
    now = 14.0
    lengths = {}
    for thing in things:
        seconds = draw.choice([s for s in WORDS if s != 15 or thing != things[0]])
        lengths[thing] = (now, seconds)
        now += draw.choice((7, 8, 9))
    off, talked, cancel = draw.choice(things[4:7]), things[-1], now
    lengths[off] = (lengths[off][0], 60)   # still running when it is called off
    now += 8
    began, _ = lengths[talked]
    lengths[talked] = (began, 30)
    for thing in things:
        began, seconds = lengths[thing]
        events.append((began, f"say Hey Lamp, set a timer of {WORDS[seconds]} seconds for the {thing}."))
        turns.append({"when": f"seconds for the {thing}", "first_ms": 400, "say": f"Okay, the {thing}.",
                      "calls": [{"name": "set_timer", "arguments": {"text": thing, "seconds": seconds}}]})
        cases.append({"timer": thing, "seconds": seconds, "set_s": began, "off": thing == off})
    events.append((cancel, f"say Hey Lamp, forget about my {off} timer."))
    turns.append({"when": f"my {off} timer", "first_ms": 400, "say": f"Okay, no {off}.",
                  "calls": [{"name": "cancel_reminder", "arguments": {"text": off}}]})
    due = lengths[talked][0] + 30
    start = max(due - 2, now)
    events.append((start, f"talk {at(due + draw.choice((4, 5, 6)))}"))
    events.append((max(b + s for b, s in lengths.values()) + 25, "end"))
    # Whether they have had one, by the words they heard: yes with its own telling among them, as a model that reads them says.
    had = [{"when": f'What is due: a timer: "{thing}"', "holds": [f"Your {thing} timer is done"], "again": True, "first_ms": 200,
            "say": "yes"} for thing in things]
    # Asked to tell of several, it tells of each.
    turns.append({"when": "you to tell them is due now", "again": True, "first_ms": 400, "each": [
        {"when": f'"text":"{thing}"', "say": f"Your {thing} timer is done."} for thing in things]})
    turns = had + [{"when": "Heard of the lamp's words", "again": True, "first_ms": 200, "say": "no"}] + turns + [
        {"again": True, "first_ms": 300, "say": "Okay."}]
    return events, turns, cases


def mutes(draw):
    """Ten mutes: in the quiet, right after a question, over the lamp's own words, and a short one after another."""
    events, turns, cases = [(4, "arrive"), (7, "sit")], [], []
    now = 12.0
    for number in range(10):
        kind = draw.choice(("quiet", "asked", "over its words"))
        if kind != "quiet":
            events.append((now, "say Hey Lamp, tell me about the sea."))
            now += draw.choice((0.2, 0.5, 0.8)) if kind == "asked" else draw.choice((2.5, 3.5, 4.5))
        span = draw.choice((2, 4, 6))
        events += [(now, "mute"), (now + span, "unmute")]
        cases.append({"mute_s": now, "until_s": now + span, "when": kind})
        now += span + draw.choice((4, 5, 6))
    events.append((now + 2, "end"))
    turns = [{"when": "tell me about the sea", "again": True, "first_ms": 600, "every_ms": 30,
              "say": "The sea covers most of the world. It is salty, and it is deep, and most of it nobody has ever seen. "
                     "The tides follow the moon, twice a day, and the waves follow the wind."},
             {"again": True, "first_ms": 300, "say": "Okay."}]
    return events, turns, cases


TOLD = ("regatta", "violin", "canoe", "marathon", "lasagna", "passport", "telescope", "harbour", "lantern", "orchard", "accordion",
        "castle")


def forgets(draw):
    """Eight things told, in the lamp's days; six of them are to be forgotten, in any order, and two stay. A forget comes among the tellings
    or after them, and the last question is what the lamp still has."""
    things = draw.sample(TOLD, 8)
    going = draw.sample(things, 6)
    events, turns, now = [(4, "arrive"), (7, "sit")], [], 14.0
    waiting, left, order = [], list(things), []
    while left or waiting:
        if left and (not waiting or draw.random() < 0.6):
            thing = left.pop(0)
            events.append((now, f"say Hey Lamp, the {thing} is on {draw.choice(('Monday', 'Tuesday', 'Friday', 'Sunday'))}."))
            turns.append({"when": f"the {thing} is on", "first_ms": 400, "say": f"The {thing}, lovely."})
            if thing in going:
                waiting.append(thing)
            now += draw.choice((7, 8, 9))
        else:
            thing = waiting.pop(draw.randrange(len(waiting)))
            order.append(thing)
            events.append((now, f"say Hey Lamp, forget about the {thing}."))
            turns.append({"when": f"forget about the {thing}", "first_ms": 400,
                          "calls": [{"name": "forget", "arguments": {"words": [thing]}}]})
            now += draw.choice((9, 10, 12))
    turns += [{"role": "tool", "first_ms": 300, "say": f"The {thing} is gone."} for thing in order]
    events += [(now, "say Hey Lamp, what do you still have of what I told you?"), (now + 14, "end")]
    turns.append({"again": True, "first_ms": 300, "say": "What I still have."})
    return events, turns, [{"thing": thing, "forgotten": thing in going} for thing in things]


CALLED_ABOUT = ("weather", "garden", "bicycle", "museum", "kettle", "ferry", "market", "piano", "library", "bakery", "train", "balcony")
STORIES = ("sea", "moon", "desert", "volcano", "forest", "river", "island", "glacier")
STORY = ("The {} is older than anybody can say. It is wide and quiet, and most of it nobody has ever seen. People have told of it for "
         "as long as there are songs, and every one of them tells it another way.")
CALLED_WHEN = ("in the talk", "after a stop", "over its words", "over a dance", "at rest again") + ("looking elsewhere",) * 4


def calls(draw):
    """Ten calls by the name, from somebody at the left, at the right or in the middle: the first at rest, then in any order
    four while it looks elsewhere because it was asked to, and one each in the open talk, after a stop, over the lamp's own words, over a dance
    and after a long quiet. Among them is a line for somebody else, which has no name in it."""
    side = draw.choice(("arrive left there", "arrive right there", "arrive"))
    events, turns, cases = [(4, side), (7, "sit")], [], []
    things, stories = draw.sample(CALLED_ABOUT, 10), draw.sample(STORIES, 2)
    whens = ["at rest"] + draw.sample(CALLED_WHEN, 9)
    aside, now = draw.randrange(2, 10), 14.0
    for number, (when, thing) in enumerate(zip(whens, things)):
        if number == aside:
            now += 32   # the talk is over by then
            events.append((now, "say I told my sister to buy a new umbrella."))
            cases.append({"aside": "my sister", "said_s": now})
            now += 8
        if when == "at rest again":
            now += 40
        elif when in ("after a stop", "over its words"):
            story = stories.pop()
            events.append((now, f"say Hey Lamp, tell me the story of the {story}."))
            turns.append({"when": f"story of the {story}", "first_ms": 400, "every_ms": 30, "say": STORY.format(story)})
            now += draw.choice((4, 5, 6))
            if when == "after a stop":
                events.append((now, "say Hey Lamp, stop."))
                now += draw.choice((3, 4, 6))
        elif when == "looking elsewhere":
            away = "left" if "right" in side else "right" if "left" in side else draw.choice(("left", "right"))
            events.append((now, f"say Hey Lamp, look to your {away}."))
            turns += [{"when": f"look to your {away}", "first_ms": 300, "calls": [{"name": "look", "arguments": {"at": away}}]},
                      {"role": "tool", "first_ms": 200, "say": "Looking."}]
            now += draw.choice((4, 5, 6))
        elif when == "over a dance":
            events.append((now, "say Hey Lamp, do the 529 dance."))
            turns.append({"when": "529", "first_ms": 300, "say": "[dance_529] Here I go."})
            now += draw.choice((4, 5, 6))
        events.append((now, f"say Hey Lamp, what about the {thing}?"))
        turns.append({"when": f"about the {thing}", "first_ms": 400, "say": f"The {thing} is fine."})
        cases.append({"thing": thing, "when": when, "side": side.split()[1] if " " in side else "middle", "said_s": now})
        now += draw.choice((7, 8, 9))
    events.append((now + 2, "end"))
    turns.append({"again": True, "first_ms": 300, "say": "Okay."})
    return events, turns, cases


def callers(draw):
    """Eight calls by the name from where the lamp doesn't have them close in front, in any order: four from across the room, at the left or
    the right, and four from where it can't see them, who come round into its picture a moment later. Before each they were gone for a while."""
    events, turns, cases, now = [(4, "arrive"), (7, "sit")], [], [], 12.0
    for when, thing in zip(draw.sample(("across the room",) * 4 + ("from behind",) * 4, 8), draw.sample(CALLED_ABOUT, 8)):
        side = draw.choice(("left", "right"))
        events.append((now, "leave"))
        now += draw.choice((14, 16, 18))
        if when == "across the room":
            events += [(now, f"arrive {side} there"), (now, "far")]
            now += draw.choice((4, 5, 6))
        else:
            events.append((now + draw.choice((1, 2, 3)), f"arrive {side} there"))
        events.append((now, f"say Hey Lamp, what about the {thing}?"))
        turns.append({"when": f"about the {thing}", "first_ms": 400, "say": f"The {thing} is fine."})
        cases.append({"thing": thing, "when": when, "side": side, "said_s": now, "unseen": when == "from behind"})
        now += draw.choice((10, 11, 12))
    events.append((now + 2, "end"))
    turns.append({"again": True, "first_ms": 300, "say": "Okay."})
    return events, turns, cases


KINDS = {"timers": timers, "mutes": mutes, "forgets": forgets, "calls": calls, "callers": callers}


def make(kind, seed, folder):
    events, turns, cases = KINDS[kind](random.Random(f"{kind}-{seed}"))
    events.sort(key=lambda event: event[0])
    with open(os.path.join(folder, "made.scene"), "w") as out:
        out.write(f"# Made by made-scene.py: {kind}, number {seed}.\n" + "".join(f"{at(when)} {what}\n" for when, what in events))
    with open(os.path.join(folder, "made.model.json"), "w") as out:
        json.dump({"model": "lamp-mind", "turns": turns}, out, indent=1)
    with open(os.path.join(folder, "cases.json"), "w") as out:
        json.dump({"kind": kind, "seed": seed, "cases": cases}, out, indent=1)


if __name__ == "__main__":
    if len(sys.argv) != 4 or sys.argv[1] not in KINDS:
        sys.exit("usage: made-scene.py " + "|".join(KINDS) + " SEED FOLDER")
    make(sys.argv[1], sys.argv[2], sys.argv[3])
