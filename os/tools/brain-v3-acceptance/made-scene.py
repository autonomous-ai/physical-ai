#!/usr/bin/env python3
"""Scenes made from a number, for a count: made-scene.py KIND SEED FOLDER

One scene played a hundred times is one test a hundred times. Here each number gives another scene of its KIND, the same one each time for
the same number: what is asked, when, and in which order. It writes in FOLDER `made.scene`, the talk's script `made.model.json`, for some
the thinking's `made.thought.json`, and `cases.json`, what check.py counts, one line for each (`CASE ok` or `CASE bad`)."""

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


# How a person asks for each setting: the words, the setting, and the value the talk's model asks for.
ASKS = (("stop watching my desk", "watching_desk", "off"), ("don't look at me right now", "watching_desk", "off"),
        ("you can keep an eye on my desk again", "watching_desk", "on"), ("watch my desk again", "watching_desk", "on"),
        ("stop sending reports", "usage_reports", "off"), ("I don't want you to report anything", "usage_reports", "off"),
        ("send the reports again", "usage_reports", "on"), ("speak up a bit", "volume", "louder"),
        ("you're too quiet", "volume", "louder"), ("not so loud, please", "volume", "quieter"),
        ("turn your voice down", "volume", "quieter"), ("set your volume to forty", "volume", "40"),
        ("put your volume at seventy", "volume", "70"), ("speak Spanish from now on", "language", "es"),
        ("talk to me in French from today", "language", "fr"), ("use another voice, the one called Brian", "voice", "Brian"),
        ("go back to English", "language", "en"), ("I liked Sarah's voice more", "voice", "Sarah"),
        ("let Codex in the office do my work", "work_goes_to", "codex on office"), ("give my work to Claude in the office", "work_goes_to", "claude on office"),
        ("do my work yourself from now on", "work_goes_to", "robot"),
        ("mute yourself", "volume", "mute"), ("you can talk again", "volume", "unmute"))


def settings(draw):
    """Nine or ten settings asked for, in any order: some are so already, and some only the person can change."""
    events, cases, now = [(4, "arrive"), (7, "sit")], [], 13.0
    asked = draw.sample(ASKS[:-2], 9)
    # Its voice off, and on again with the next: how loud it is can't be judged in between.
    if draw.random() < 0.7:
        at_once = draw.randrange(9)
        asked[at_once:at_once + 1] = ASKS[-2:]
    for words, name, value in asked:
        events.append((now, f"say Hey Lamp, {words}."))
        cases.append({"words": words, "name": name, "value": value})
        now += draw.choice((8, 9, 10, 11))
    events.append((now, "end"))
    turns = [{"when": "Heard of the lamp's words", "again": True, "first_ms": 200, "say": "yes"},
             {"role": "tool", "when": "only the person can do that", "again": True, "say": "Only you can do that, in the app."},
             {"role": "tool", "when": '"already":true', "again": True, "say": "It was so already."},
             {"role": "tool", "when": '"state":"done"', "again": True, "say": "That's done."},
             {"role": "tool", "again": True, "say": "I couldn't change that."}]
    turns += [{"role": "user", "when": words, "again": True, "first_ms": draw.choice((300, 600, 900)),
               "calls": [{"name": "set_setting", "arguments": {"name": name, "value": value}}]} for words, name, value in ASKS]
    return events, turns + [{"again": True, "first_ms": 300, "say": "Okay."}], cases


# What somebody says to a lamp they have just set up, and what the talk's script answers.
FIRST_WORDS = (("what time is it", "It's ten o'clock."), ("who are you", "I'm Lamp, and I'm new."), ("my name is Tom", "Hello Tom."),
               ("can you hear me", "I hear you well."), ("what can you do", "I can look, listen and glow."), ("good morning", "Good morning to you."),
               ("how do you like this desk", "It's a lovely desk."), ("where do you come from", "From a box, a moment ago."),
               ("tell me something nice", "You have kind eyes."), ("is it going to rain", "I don't know yet."))


def new_lamp(draw):
    """A lamp nobody has talked with: somebody comes in, says one to three things, is quiet, and talks with it again later."""
    said, turns = draw.sample(FIRST_WORDS, 5), [{"when": "Heard of the lamp's words", "again": True, "first_ms": 200, "say": "yes"}]
    came = draw.choice((3, 5, 7))
    events = [(2, "camera open"), (came, draw.choice(("arrive", "arrive left", "arrive right"))), (came + draw.choice((2, 3, 5)), "sit")]
    now, lines = came + draw.choice((7, 10, 14)), []
    first, later = draw.choice((1, 2, 3)), draw.choice((1, 2))
    for number in range(first + later):
        if number == first:
            now += draw.choice((26, 32, 40))   # the first talk is over 20 s after its last words
        words, answer = said[number]
        events.append((now, f"say Hey Lamp, {words}."))
        lines.append({"words": words, "answer": answer, "first_talk": number < first})
        turns.append({"when": words, "again": True, "first_ms": draw.choice((300, 700, 1100)), "say": answer})
        now += draw.choice((8, 10, 12))
    events.append((now, "end"))
    return events, turns + [{"again": True, "first_ms": 300, "say": "Okay."}], [{"lines": lines}]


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
    """One person's comings and goings, and somebody else's. They walk in; they are out of view for some seconds, three times, each time
    found again under a new number of the eyes'; somebody else looks in; and they are away for good and come back."""
    def comes():
        return draw.choice(("arrive", "arrive left there", "arrive right there"))
    events, cases, now = [(5, comes()), (8, "sit")], [{"arrival": 1, "what": "walks in"}], 8.0
    rounds, arrival, other = ["lost", "lost", "lost", "other", "away"], 1, 0
    draw.shuffle(rounds)
    for what in rounds:
        now += draw.choice((10, 13, 16))
        if what == "other":
            stays = draw.choice((12, 16, 20))
            events += [(now, "another arrives"), (now + stays, "another leaves")]
            cases.append({"arrival": arrival, "what": "somebody else", "stays_s": stays})
            now += stays
            continue
        arrival += 1
        gone = draw.choice((95, 105)) if what == "away" else draw.choice((4, 9, 17, 30, 45))
        # The eyes give a face they lost for longer than 1.5 s a new number, whoever it is.
        events += [(now, "leave"), (now + gone, "face new"), (now + gone, comes())]
        cases.append({"arrival": arrival, "what": "comes back" if what == "away" else "lost and found", "gone_s": gone})
        now += gone
    events.append((now + 14, "end"))
    return events, [{"again": True, "first_ms": 300, "say": "Hello."}], cases


# What somebody told it, and what it answered: invented, like Ana.
NEWS = (("my driving test is tomorrow", "Good luck tomorrow!"), ("my sister has her baby this week", "How lovely, a baby!"),
        ("I am baking bread for the first time", "I would love to smell that."), ("my knee hurts from running", "Be kind to that knee."),
        ("I have a hard talk with my boss later", "You will find the words."), ("we move to the new flat soon", "A new home, wonderful."),
        ("the cat has been hiding all day", "I hope she comes out soon."), ("I start piano lessons tonight", "I can not wait to hear you."),
        ("my friend from Porto is visiting", "What fun, enjoy it."), ("I am reading a book about whales", "Tell me the best part."))
ANA = "p-24d4b96f58da6d4a"


def returns(draw):
    """Ana tells the lamp something and goes; then she is back after an hour, the next morning or a week, or back with somebody beside her,
    or somebody it doesn't know comes in her place. Five times, in any order, each after other news of hers."""
    rounds, news = ["hour", "morning", "week", "two", "stranger"], draw.sample(NEWS, 5)
    draw.shuffle(rounds)
    events, turns, thoughts, cases, now, arrival = [(3, "arrive"), (3, f"known {ANA}")], [], [], [], 3.0, 1
    for what, (heard, said) in zip(rounds, news):
        now += draw.choice((7, 8, 9))
        # Their mouth moves while they say it, or the lamp can't tell whose line it is.
        events.append((now - 2.5, f"speak {at(now)} Hey Lamp, {heard}."))
        turns.append({"when": heard, "first_ms": 400, "every_ms": 20, "say": said})
        now += draw.choice((15, 17, 19))
        gone = {"hour": draw.randrange(3700, 7000), "morning": draw.randrange(14 * 3600, 18 * 3600),
                "week": draw.randrange(6 * 86400, 9 * 86400)}.get(what) or draw.randrange(3700, 18 * 3600)
        events += [(now, "leave"), (now + 4, f"pass {now + gone - 3:.1f}")]
        now += gone
        events += [(now, "face new"), (now, "known nobody" if what == "stranger" else f"known {ANA}"), (now, "arrive")]
        if what == "two":
            events.append((now, "another arrives"))
        elif what != "stranger":
            thoughts.append({"when": f"they said: \"hey lamp, {heard}", "first_ms": 700, "every_ms": 5,
                             "say": f"thought: she is back\nactions:\n- talk: greet her and ask about this: {heard}"})
        arrival += 1
        cases.append({"arrival": arrival, "what": what, "gone_s": gone, "heard": heard})
        now += draw.choice((14, 16, 18))
        if what == "two":
            events.append((now, "another leaves"))
        elif what == "stranger":
            events += [(now, "leave"), (now + 6, "face new"), (now + 6, f"known {ANA}"), (now + 6, "arrive")]
            now, arrival = now + 6, arrival + 1
    events.append((now + 6, "end"))
    turns.append({"again": True, "first_ms": 400, "every_ms": 20, "say": "Welcome back, Ana!"})
    thoughts.append({"again": True, "first_ms": 700, "every_ms": 5, "say": "thought: a quiet desk\nactions: nothing"})
    return events, turns, cases, thoughts


STORIES = ("the history of lamps", "the deep sea", "how bread is made", "the first trains", "the moon", "old lighthouses", "honey bees")
TELLING = ("It began a long time ago, with a few patient people and very little to work with. They tried one thing, and then another, and most "
           "of it went wrong. Then somebody had a better idea, and the others copied it, and in a hundred years it was everywhere. "
           "Today hardly anyone thinks about it, but it is still there, every morning and every evening, a little better than before.")


def stops(draw):
    """Eight long answers, each cut by a person: "stop" alone, with the lamp's name, or heard in the sound before its word is known, and "wait",
    after which it goes on when asked to. Early in the answer or late in it."""
    hows = ["word", "name", "sound", "wait"] * 2
    draw.shuffle(hows)
    events, turns, cases, now = [(4, "arrive"), (7, "sit")], [], [], 12.0
    for how in hows:
        story = draw.choice(STORIES)
        events.append((now, f"say Hey Lamp, tell me about {story}."))
        after = draw.choice((5, 6.5, 8, 10, 12, 14))
        now += after
        if how == "sound":
            events.append((now, "stop sound"))
            now += draw.choice((0.6, 1, 1.4))
        events.append((now, {"name": "say Hey Lamp, stop.", "wait": "say wait"}.get(how, "say stop")))
        if how == "wait":
            now += draw.choice((5, 7, 9))
            events += [(now, "say go on"), (now + 6, "say Hey Lamp, stop.")]
            now += 6
        cases.append({"how": how, "after_s": after})
        now += draw.choice((12, 13, 14))
    events.append((now, "end"))
    turns = [{"when": "tell me about", "again": True, "first_ms": 400, "every_ms": 10, "say": TELLING},
             {"again": True, "first_ms": 300, "say": TELLING}]
    return events, turns, cases


KINDS = {"timers": timers, "mutes": mutes, "settings": settings, "new-lamp": new_lamp, "forgets": forgets, "stops": stops,
         "arrivals": arrivals, "returns": returns}


def make(kind, seed, folder):
    events, turns, cases, *thoughts = KINDS[kind](random.Random(f"{kind}-{seed}"))
    events.sort(key=lambda event: event[0])
    with open(os.path.join(folder, "made.scene"), "w") as out:
        out.write(f"# Made by made-scene.py: {kind}, number {seed}.\n" + "".join(f"{at(when)} {what}\n" for when, what in events))
    with open(os.path.join(folder, "made.model.json"), "w") as out:
        json.dump({"model": "lamp-mind", "turns": turns}, out, indent=1)
    if thoughts:
        with open(os.path.join(folder, "made.thought.json"), "w") as out:
            json.dump({"model": "lamp-stream", "turns": thoughts[0]}, out, indent=1)
    with open(os.path.join(folder, "cases.json"), "w") as out:
        json.dump({"kind": kind, "seed": seed, "cases": cases}, out, indent=1)


if __name__ == "__main__":
    if len(sys.argv) != 4 or sys.argv[1] not in KINDS:
        sys.exit("usage: made-scene.py " + "|".join(KINDS) + " SEED FOLDER")
    make(sys.argv[1], sys.argv[2], sys.argv[3])
