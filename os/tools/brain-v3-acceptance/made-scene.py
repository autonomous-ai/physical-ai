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
        turns.append({"when": f'"text":"{thing}"', "again": True, "first_ms": 400, "say": f"Your {thing} timer is done."})
        cases.append({"timer": thing, "seconds": seconds, "set_s": began, "off": thing == off})
    events.append((cancel, f"say Hey Lamp, forget about my {off} timer."))
    turns.append({"when": f"my {off} timer", "first_ms": 400, "say": f"Okay, no {off}.",
                  "calls": [{"name": "cancel_reminder", "arguments": {"text": off}}]})
    due = lengths[talked][0] + 30
    start = max(due - 2, now)
    events.append((start, f"talk {at(due + draw.choice((4, 5, 6)))}"))
    events.append((max(b + s for b, s in lengths.values()) + 25, "end"))
    # Whether they have had one, by the words they heard: yes with its own telling among them, as a model that reads them says.
    had = [{"when": f'"{thing}"\nHeard of the lamp\'s words: "Your {thing} timer is done', "again": True, "first_ms": 200, "say": "yes"}
           for thing in things]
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


def arrivals(draw):
    """One person the eyes know, and who else comes by. They walk in; they are out of view for some seconds, each time found again under
    the eyes' next number; somebody else looks in; both are lost in one look, as when the head turns, and both found under new numbers;
    three times the detector takes something small for a face; and they are away for good and come back."""
    def comes():
        return draw.choice(("arrive", "arrive left there", "arrive right there"))
    events = [(4, "known p-00000000000000a1"), (5, comes()), (8, "sit")]
    cases, now = [{"arrival": 1, "what": "walks in"}], 8.0
    rounds, arrival, others, blurs = ["lost", "lost", "other", "both", "blur", "away"], 1, 0, 0
    draw.shuffle(rounds)
    # Somebody who comes within a minute of the other one's going may be that one again, and is told as nobody new. So first comes first.
    other, both = sorted((rounds.index("other"), rounds.index("both")))
    rounds[other], rounds[both] = "other", "both"
    for what in rounds:
        now += draw.choice((10, 13, 16))
        if what == "other":
            stays = draw.choice((12, 16, 20))
            events += [(now, "another arrives"), (now + stays, "another leaves"), (now + stays, "another new")]
            cases.append({"other": others, "what": "somebody else", "stays_s": stays})
            others, now = others + 1, now + stays
        elif what == "blur":
            for _ in range(3):
                stays = draw.choice((1, 2, 4))
                events += [(now, "blur"), (now + stays, "blur over")]
                now, blurs = now + stays + draw.choice((3, 5)), blurs + 1
            cases.append({"what": "nobody there", "blurs": blurs})
        elif what == "both":
            gone = draw.choice((3, 5, 8, 12))
            events += [(now, "another arrives"), (now + 10, "leave"), (now + 10, "another leaves"), (now + 10 + gone, "face new"),
                       (now + 10 + gone, "another new"), (now + 10 + gone, comes()), (now + 10 + gone, "another arrives"),
                       (now + 22 + gone, "another leaves"), (now + 22 + gone, "another new")]
            arrival, others, now = arrival + 1, others + 2, now + 22 + gone
            cases.append({"arrival": arrival, "what": "both lost and found", "gone_s": gone})
        else:
            arrival += 1
            gone = draw.choice((95, 105)) if what == "away" else draw.choice((4, 9, 17, 30, 45))
            # The eyes know a face some looks after it is there, not with the first one.
            events += [(now, "leave"), (now, "known nobody"), (now + gone, "face new"), (now + gone, comes()),
                       (now + gone + draw.choice((1, 2, 3)), "known p-00000000000000a1")]
            cases.append({"arrival": arrival, "what": "comes back" if what == "away" else "lost and found", "gone_s": gone})
            now += gone
    events.append((now + 14, "end"))
    return events, [{"again": True, "first_ms": 300, "say": "Hello."}], cases


OWNS = ("cat", "dog", "sister", "boat", "neighbour", "teacher", "horse", "parrot", "cousin", "guitar")
NAMES = ("Luna", "Nora", "Bruno", "Olive", "Hugo", "Pixie", "Wanda", "Otto", "Fergus", "Mabel", "Clive", "Dora", "Igor", "Tilda", "Basil", "Greta")


def corrects(draw):
    """Eight names told and kept; six of them are put right later, in any order; then each is asked for."""
    whose, names = draw.sample(OWNS, 8), draw.sample(NAMES, 16)
    first, right = dict(zip(whose, names)), dict(zip(whose, names[8:]))
    going = draw.sample(whose, 6)
    events, turns, now = [(4, "arrive"), (7, "sit")], [], 14.0
    for one in whose:
        events.append((now, f"say Hey Lamp, remember that my {one} is called {first[one]}."))
        turns.append({"when": f"my {one} is called {first[one]}", "first_ms": 400,
                      "calls": [{"name": "remember", "arguments": {"text": f"The {one} is called {first[one]}."}}]})
        now += draw.choice((7, 8))
    for one in going:
        events.append((now, f"say Hey Lamp, no, my {one} is called {right[one]}."))
        turns.append({"when": f"my {one} is called {right[one]}", "first_ms": 400,
                      "calls": [{"name": "correct", "arguments": {"text": f"The {one} is called {right[one]}."},
                                 "number_of": f"The {one} is called {first[one]}"}]})
        now += draw.choice((7, 8, 9))
    for one in draw.sample(whose, 8):
        events.append((now, f"say Hey Lamp, what is my {one} called?"))
        now += 6
    events.append((now + 4, "end"))
    turns += [{"role": "tool", "again": True, "first_ms": 300, "say": "Noted."}, {"again": True, "first_ms": 300, "say": "As I have it."}]
    return events, turns, [{"thing": one, "first": first[one], "right": right[one] if one in going else first[one]} for one in whose]


KINDS = {"timers": timers, "mutes": mutes, "forgets": forgets, "corrects": corrects, "arrivals": arrivals}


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
