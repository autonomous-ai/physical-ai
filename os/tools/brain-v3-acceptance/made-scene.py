#!/usr/bin/env python3
"""Scenes made from a number, for a count: made-scene.py KIND SEED FOLDER

One scene played a hundred times is one test a hundred times. Here each number gives another scene of its KIND, the same one each time for
the same number: what is asked, when, and in which order. It writes in FOLDER `made.scene`, the talk's script `made.model.json`, for some
the thinking's `made.thought.json`, and `cases.json`, what check.py counts, one line for each (`CASE ok` or `CASE bad`)."""

import json
import os
import random
import re
import sys
import time
import tomllib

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


# How long the talk's model takes to the first word of what is due (ms), by the number of the scene. The last never answers.
PROMPT = (500, 4000, None)


def timers_prompt(number):
    """Twelve timers and one more, each due by itself, six seconds apart: how long after its time does the lamp begin, with a model that is quick, slow
    or never there? The one more is called off in the last seconds before its time."""
    first_ms = PROMPT[(number - 1) % len(PROMPT)]
    things = random.Random(f"prompt-{number}").sample(THINGS, 13)
    events, turns, cases = [(4, "arrive"), (7, "sit")], [], []
    for n, thing in enumerate(things):
        began, off = 14.0 + 7 * n, n == 12
        # The last one is called off once the twelfth is told.
        seconds = 100 - n + (8 if off else 0)
        events.append((began, f"say Hey Lamp, set a timer for the {thing}."))
        turns.append({"when": f"a timer for the {thing}", "first_ms": 300, "say": "Okay.",
                      "calls": [{"name": "set_timer", "arguments": {"text": thing, "seconds": seconds}}]})
        cases.append({"timer": thing, "seconds": seconds, "off": off, "answers": first_ms is not None})
    last = 14.0 + 7 * 12 + 96
    events += [(last - 5, f"say Hey Lamp, no {things[-1]} timer."), (last + 20, "end")]
    turns.append({"when": f"no {things[-1]} timer", "first_ms": 300, "say": "Okay.",
                  "calls": [{"name": "cancel_reminder", "arguments": {"text": things[-1]}}]})
    turns.append({"when": DUE_ALONE, "again": True, "first_ms": 60_000 if first_ms is None else first_ms, "each": [
        {"when": f'"text":"{thing}"', "say": f"Your {thing} timer is done."} for thing in things]})
    # The model for the small questions is asked for the words too, where the first doesn't begin. Never there, both are gone.
    asked = [{"when": DUE_ALONE, "again": True, "first_ms": 60_000, "say": "It is time."}, {"again": True, "first_ms": 200, "say": "person"}]
    return events, [{"when": "Heard of the lamp's words", "again": True, "first_ms": 200, "say": "yes"}] + turns + [
        {"again": True, "first_ms": 300, "say": "[quiet]"}], cases, None, None, None if first_ms else asked


# Half a minute of the lamp's own words: its first and its last tell which part of it was said.
STORY = ("Once there was a small whale. She lived where the water is green and warm. Every morning she counted the boats above her. "
         "One day there was a boat with a little lamp on it. The lamp looked down, and the whale looked up. They told each other what they saw. "
         "The lamp told her about roofs and rain. The whale told it about the dark deep below. And that is why they still wave to each other.")


def stories(draw):
    """Nine timers that are due in the middle of a long story: one alone, two at almost the same moment, one while the lamp is muted, and one
    just after a "stop" (Hearing on #12992, 26 Dec: contract 0.275)."""
    kinds = ["one", "one", "one", "two", "two", "mute", "mute", "stop", "stop"]
    draw.shuffle(kinds)
    things = iter(draw.sample(THINGS, 11))
    events, turns, cases, now, named = [(4, "arrive"), (7, "sit")], [], [], 14.0, []
    for kind in kinds:
        mine = [next(things) for _ in range(2 if kind == "two" else 1)]
        # Set one after the other, both to be due some eight seconds into the story.
        for n, thing in enumerate(mine):
            seconds = 20 if n == 0 and len(mine) == 2 else 15
            events.append((now + 6 * n, f"say Hey Lamp, set a timer of {WORDS[seconds]} seconds for the {thing}."))
            turns.append({"when": f"seconds for the {thing}", "first_ms": 400, "say": f"Okay, the {thing}.",
                          "calls": [{"name": "set_timer", "arguments": {"text": thing, "seconds": seconds}}]})
        due = now + 6 * (len(mine) - 1) + 15
        story = due - 8 + draw.choice((0, 1, 2))
        events.append((story, "say Hey Lamp, tell me a story."))
        case = {"when": kind, "timers": mine, "first_s": 14.0, "story_s": story, "due_s": due}
        if kind == "mute":
            events += [(due - 1, "mute"), (due + 5, "unmute")]
            case["unmute_s"] = due + 5
        if kind == "stop":
            events.append((due - 1, "stop sound stop"))
        now = story + 62
        cases.append(dict(case, until_s=now))
        named += mine
    events.append((now, "end"))
    tells = [{"when": f'"text":"{thing}"', "say": f"Your {thing} timer is done."} for thing in named]
    had = [{"when": f'What is due: a timer: "{thing}"', "holds": [f"Your {thing} timer is done"], "again": True, "first_ms": 200,
            "say": "yes"} for thing in named]
    turns = had + [{"when": "Heard of the lamp's words", "again": True, "first_ms": 200, "say": "no"}] + turns + [
        {"when": "you to tell them is due now", "again": True, "first_ms": 400, "each": tells},
        {"when": "tell me a story", "again": True, "first_ms": 600, "every_ms": 30, "say": STORY},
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


DUE_ALONE, DUE_TOGETHER = "you to tell them is due now", "are waiting for the person together"
ASLEEP = ("alarm", "timer", "reminder", "mute", "slide")


def asleep(kind, now_s=None):
    """What they set, on a lamp that is to be still (contract 0.367). By the number, one of five: an alarm, a timer or a reminder and then "good
    night", a timer under a mute, a timer behind the closed slide. An hour of the day is read on the host's own clock, as in `reminders`."""
    now_s = time.time() if now_s is None else now_s
    first = (int(now_s + 200) // 60 + 1) * 60
    clock = time.strftime("%H:%M", time.localtime(first))
    good_night = {"name": "go_to_sleep", "arguments": {}}
    timer = {"name": "set_timer", "arguments": {"text": "eggs", "seconds": 40}}
    at_clock = lambda text: {"name": "set_reminder", "arguments": {"text": text, "time": clock}}
    # What they say, the calls it takes, the item's own text, the words that tell it, and when it is due in the scene.
    asks, text, told, due = {
        "alarm": ([(f"Wake me at {clock}. Good night.", [at_clock("wake up"), good_night])], "wake up", "Good morning, time to get up", first - now_s),
        "timer": ([("Set a timer of forty seconds for the eggs. Good night.", [timer, good_night])], "eggs", "Your eggs timer is done", 54),
        "reminder": ([(f"Remind me at {clock} to take my pill.", [at_clock("take my pill")]), ("Good night.", [good_night])],
                     "take my pill", "It's time to take your pill", first - now_s),
        "daily": ([(f"Wake me every day at {clock}. Good night.", [{"name": "repeat_reminder", "arguments": {"text": "wake up", "every": "daily",
                  "time": clock}}, good_night])], "wake up", "Good morning, time to get up", first - now_s),
    }.get(kind, ([("Set a timer of forty seconds for the eggs.", [timer])], "eggs", "Your eggs timer is done", 54))
    events, turns, at_s = [(4, "arrive"), (7, "sit")], [], 14.0
    for words, calls in asks:
        events.append((at_s, f"say Hey Lamp, {words}"))
        turns.append({"when": words, "first_ms": 400, "say": "Okay. Good night." if good_night in calls else "Okay.", "calls": calls})
        at_s += 8
    shut, opens = {"mute": ("mute", "unmute"), "slide": ("slide closed", "slide open")}.get(kind, (None, "unmute"))
    if shut:
        events.append((at_s + 4, shut))
    # Well past the time, so that one kept silent is seen to be.
    events += [(due + 30, opens), (due + 55, "end")]
    kinds = "timer" if text == "eggs" else "reminder"
    turns = [{"when": f'What is due: a {kinds}: "{text}"', "holds": [told], "again": True, "first_ms": 200, "say": "yes"},
             {"when": "Heard of the lamp's words", "again": True, "first_ms": 200, "say": "no"}] + turns + [
        {"when": "you to tell them is due now", "again": True, "first_ms": 400, "say": told + "."},
        {"again": True, "first_ms": 300, "say": "Okay."}]
    return events, turns, [{"case": kind, "text": text, "told": told, "rings": shut is None}]


def updates(draw):
    """Eleven moments the updater gives the lamp to say that it goes: with nobody there yet (not told), in the quiet, right after a question, in the
    middle of the lamp's own words, muted, for an update nobody asked for, and three times what may break it (Mirror PM's cases 3, 6 and
    20): a "stop" while it says so, a slow answer that is still going on as the moment ends, and an action layer that is killed and
    started again in the middle of it. Its words are its own, so no model is asked for them (his case 18)."""
    events, cases = [(16, "arrive"), (19, "sit")], [{"at_s": 4, "when": "nobody there", "told": False}]
    events += [(4, "update now"), (14, "update over")]
    rest = ["quiet", "asked", "asked", "over its words", "over its words", "muted", "nobody asked for it", "stopped", "slow answer",
            "act starts again"]
    draw.shuffle(rest)
    now = 24.0
    for when in rest:
        if when == "slow answer":
            # The answer begins some 6 s after the question, and takes longer than what is left of the updater's 10 s.
            events.append((now, "say Hey Lamp, how was your week?"))
            now += 1.0
        if when == "stopped":
            events.append((now + 1.5, "stop sound stop"))
        if when == "act starts again":
            events.append((now + draw.choice((0.4, 2.5)), "restart pai-act"))
        if when in ("asked", "over its words"):
            events.append((now, "say Hey Lamp, " + ("what day is it?" if when == "asked" else "tell me about the sea.")))
            now += draw.choice((0.2, 0.6, 1.0)) if when == "asked" else draw.choice((3.0, 4.0, 5.0))
        if when == "muted":
            events += [(now - 2, "mute"), (now + 10.5, "unmute")]
        events += [(now, "update auto" if when == "nobody asked for it" else "update now"), (now + 10, "update over")]
        # Stopped, it is cut; and an action layer that starts again may have had it said before or not, but never twice.
        told = {"stopped": "cut", "act starts again": "once at most"}.get(when)
        cases.append({"at_s": now, "when": when, "told": told or when not in ("muted", "nobody asked for it")})
        # Its moment, once more as long, and a sentence begun at the end of that.
        now += draw.choice((31, 32, 34))
    events.append((now, "end"))
    turns = [{"when": "Heard of the lamp's words", "again": True, "first_ms": 200, "say": "no"},
             {"when": "what day is it", "again": True, "first_ms": 500, "say": "It's Saturday."},
             {"when": "tell me about the sea", "again": True, "first_ms": 600,
              "say": "The sea covers most of the world. It is salty, and it is deep, and most of it nobody has ever seen. "
                     "The tides follow the moon, twice a day. The waves follow the wind, and some of them cross a whole ocean. "
                     "Near the top it is bright, and full of small green things. Far below it is dark, and quite cold."},
             {"when": "how was your week", "again": True, "first_ms": 6000,
              "say": "It was a good one, thank you. I watched the light move over your desk, and I kept a timer for the tea. "
                     "On most days it was calm, and on one it was quite busy."},
             {"again": True, "first_ms": 300, "say": "Okay."}]
    return events, turns, cases


WHOLE = ("night", "at once", "changed", "cancelled", "in a story")


def timers_whole(number, now_s=None):
    """Timers and alarms, whole: twenty scenes, four of each kind in turn. An alarm in the night; several at once; one changed; one cancelled; one that is due
    while the lamp tells a long story. All of it asked for by voice, and each told once, at its time."""
    kind, turn = WHOLE[(number - 1) % 5], (number - 1) // 5 % 4
    if kind == "night":
        return asleep(("alarm", "timer", "reminder", "daily")[turn], now_s)
    now_s = time.time() if now_s is None else now_s
    first = (int(now_s + 200) // 60 + 1) * 60
    clock = lambda s: time.strftime("%H:%M", time.localtime(s))
    timer = lambda text, seconds: {"name": "set_timer", "arguments": {"text": text, "seconds": seconds}}
    reminder = lambda text, at_s: {"name": "set_reminder", "arguments": {"text": text, "time": clock(at_s)}}
    change = lambda **how: {"name": "change_timer", "arguments": {"id": 1, **how}}
    cancel = lambda **which: {"name": "cancel_reminder", "arguments": which}
    done = lambda text: f"Your {text} timer is done"
    events, asks, cases, said, until = [(4, "arrive"), (7, "sit")], [], [], {}, 0
    # (when it is said, the words, the calls); a case: the item's words, the words that tell it, how often, and how its end came: its last
    # length, or how much later than it was first set.
    def case(text, told, times=1, **how):
        cases.append({"case": f"{kind} {turn + 1}: {text}", "text": text, "told": told, "times": times, **how})
        said[text] = told
    if kind == "at once":
        if turn == 0:
            asks = [(14, "set a timer of forty seconds for the eggs.", [timer("eggs", 40)]), (22, "set a timer of thirty two seconds for the tea.", [timer("tea", 32)])]
        elif turn == 1:
            asks = [(14, "set a timer of forty seconds for the eggs and one of forty for the tea.", [timer("eggs", 40), timer("tea", 40)])]
        elif turn == 2:
            asks = [(14, "set timers for the eggs, the tea and the rice, half a minute each.", [timer("eggs", 30), timer("tea", 30), timer("rice", 30)])]
        else:
            asks = [(14, f"remind me at {clock(first)} to take my pill, and at {clock(first)} to call Ana.", [reminder("take my pill", first), reminder("call Ana", first)])]
        for _, _, calls in asks:
            for call in calls:
                text = call["arguments"]["text"]
                duration = {"set_s": call["arguments"]["seconds"]} if "seconds" in call["arguments"] else {}
                case(text, {"take my pill": "It's time to take your pill", "call Ana": "Time to call Ana"}.get(text, done(text)), **duration)
        until = 80 if turn < 3 else first - now_s + 30
    elif kind == "changed":
        how, words, later = (({"more_seconds": 20}, "twenty more seconds for the eggs.", 20), ({"more_seconds": -20}, "twenty seconds less for the eggs.", -20),
                             ({"left_seconds": 30}, "make it half a minute from now for the eggs.", None), (None, None, 60))[turn]
        if how:
            asks = [(14, "set a timer of one minute for the eggs.", [timer("eggs", 60)]), (24, words, [change(**how)])]
            case("eggs", done("eggs"), **({"later_s": later} if later else {"length_s": 30}))
            until = 120
        else:
            asks = [(14, f"remind me at {clock(first)} to take my pill.", [reminder("take my pill", first)]),
                    (24, f"make that {clock(first + 60)}.", [{"name": "move_reminder", "arguments": {"id": 1, "time": clock(first + 60), "day": "today"}}])]
            case("take my pill", "It's time to take your pill", later_s=60)
            until = first + 60 - now_s + 30
    elif kind == "cancelled":
        asks = [(14, "set a timer of forty five seconds for the eggs.", [timer("eggs", 45)]), (22, "and one of fifty seconds for the tea.", [timer("tea", 50)])]
        gone, words, call = (("eggs", "forget the eggs.", [cancel(text="eggs")]), ("tea", "cancel the second one.", [cancel(id=2)]),
                             (None, "no timers after all, please.", [cancel(id=1), cancel(id=2)]), ("eggs", "cancel the eggs, and set the tea to ten seconds more.",
                              [cancel(id=1), {"name": "change_timer", "arguments": {"id": 2, "more_seconds": 10}}]))[turn]
        asks.append((32, words, call))
        # Both requests count, including the one that should never ring.
        for text, seconds in (("eggs", 45), ("tea", 50)):
            case(text, done(text), 0 if gone in (text, None) else 1, set_s=seconds,
                 **({"later_s": 10} if turn == 3 and text == "tea" else {}))
        until = 125
    else:
        # The stand-in voice says half a minute of a line at most.
        length = (14, 20, 26, 32)[turn]
        asks = [(14, f"set a timer of {length} seconds for the eggs.", [timer("eggs", length)]), (24, "tell me a long story.", [])]
        case("eggs", done("eggs"), story=True)
        until = 95
    # What was asked for, for the check to hold the lamp's own list against: a timer's first length, a reminder's last clock time.
    firsts = {call["arguments"]["text"]: call["arguments"] for _, _, calls in reversed(asks) for call in calls if "text" in call["arguments"]}
    for one in cases:
        asked = firsts[one["text"]]
        one.update({"set_s": asked["seconds"]} if "seconds" in asked else {"clock": clock(first + one.get("later_s", 0))})
    turns = [{"when": f'What is due: a {"timer" if told.startswith("Your") else "reminder"}: "{text}"', "holds": [told], "again": True, "first_ms": 200, "say": "yes"}
             for text, told in said.items()]
    turns.append({"when": "Heard of the lamp's words", "again": True, "first_ms": 200, "say": "no"})
    turns.append({"when": "you to tell them is due now", "again": True, "first_ms": 400, "each": [{"when": f'"text":"{text}"', "say": f"{told}."} for text, told in said.items()]})
    for when, words, calls in asks:
        events.append((when, f"say Hey Lamp, {words}"))
        turns.append({"when": words, "first_ms": 400, "say": LONG_STORY if not calls else "Okay.", **({"calls": calls} if calls else {"every_ms": 10})})
    events.append((until, "end"))
    return events, turns + [{"again": True, "first_ms": 300, "say": "Okay."}], cases


# Half a minute of a story, Quiet 2's.
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../crates/sim/scenes/story-due.model.json")) as story:
    LONG_STORY = json.load(story)["turns"][0]["say"]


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


# Its own light: the words, and what the talk's model asks `light` for.
LIGHTS = (("make your light blue", "blue"), ("I'd like a green light", "green"), ("give me a red light", "red"), ("make it a warm light", "warm"),
          ("a bit brighter, please", "brighter"), ("that's too bright", "dimmer"), ("shine as bright as you can", "5"),
          ("put your light at two", "2"))
# Changed, and taken back at once: each value asked for, and the words. The last is what it was before the one ahead of it.
TAKEN_BACK = (("language", (("answer me in Spanish", "es"), ("no, English after all", "en"))),
              ("watching_desk", (("stop looking at my desk", "off"), ("no, do look at my desk", "on"))),
              ("volume", (("put your volume at seventy", "70"), ("now make your volume forty", "40"), ("no, your volume as it was", "70"))),
              ("light", (("turn your light purple", "purple"), ("now an orange light", "orange"), ("no, the light as it was", "purple"))),
              ("work_goes_to", (("have Codex in the office do my work", "codex on office"), ("no, do the work yourself", "robot"))))
def each_changes_it(asks):
    """Whether each of these asks finds the light other than as it asks: one that is so already shows nothing."""
    on, colour, level = True, "warm", 1
    for to in asks:
        was = on, colour, level
        if to in ("on", "off"):
            on = to == "on"
        elif to in ("brighter", "dimmer"):
            level = min(5, max(1, level + (1 if to == "brighter" else -1)))
        elif to.isdigit():
            level = int(to)
        else:
            colour = to
        if was == (on, colour, level):
            return False
    return True


def settings_more(draw):
    """What the hundred settings don't show: its own light, in colours and steps, off and on again; and settings changed and taken back."""
    events, asked = [(4, "arrive"), (7, "sit")], []
    while not asked or not each_changes_it([to for group in asked for name, _, to, _ in group if name == "light"]):
        asked = [[("light", words, to, False)] for words, to in draw.sample(LIGHTS, 4)]
        asked.append([("light", "turn your light off", "off", False), ("light", "turn your light back on", "on", False)])
        for name, steps in draw.sample(TAKEN_BACK, 3):
            asked.append([(name, words, value, number == len(steps) - 1) for number, (words, value) in enumerate(steps)])
        draw.shuffle(asked)
    turns = [{"when": "Heard of the lamp's words", "again": True, "first_ms": 200, "say": "yes"},
             {"role": "tool", "when": '"already":true', "again": True, "say": "It was so already."},
             {"role": "tool", "when": '"state":"done"', "again": True, "say": "That's done."},
             {"role": "tool", "again": True, "say": "I couldn't change that."}]
    cases, now = [], 13.0
    for name, words, value, back in (one for group in asked for one in group):
        events.append((now, f"say Hey Lamp, {words}."))
        cases.append({"words": words, "name": name, "value": value, "back": back})
        turn = {"role": "user", "when": words, "again": True, "first_ms": draw.choice((300, 600, 900)),
                "calls": [{"name": "set_setting", "arguments": {"name": name, "value": value}}]}
        # The light's act answers as it begins, so its words come with it.
        if name == "light":
            turn |= {"say": "My light, as you like it.", "calls": [{"name": "light", "arguments": {"to": value}}]}
        turns.append(turn)
        now += draw.choice((8, 9, 10, 11))
    events.append((now, "end"))
    return events, turns + [{"again": True, "first_ms": 300, "say": "Okay."}], cases


# What somebody says to a lamp they have just set up, and what the talk's script answers.
FIRST_WORDS = (("what time is it", "It's ten o'clock."), ("who are you", "I'm Lamp, and I'm new."), ("my name is Tom", "Hello Tom."),
               ("can you hear me", "I hear you well."), ("what can you do", "I can look, listen and glow."), ("good morning", "Good morning to you."),
               ("how do you like this desk", "It's a lovely desk."), ("where do you come from", "From a box, a moment ago."),
               ("tell me something nice", "You have kind eyes."), ("is it going to rain", "I don't know yet."))


# How they want it to be with them, which no setting holds: how it is asked, the wish as the talk's model keeps it, and how it is taken back. Of two that
# don't go together one is asked.
WISHES = ((("call me Captain from now on", "Call them Captain.", "just use my real name again"),
           ("my friends say Teddy, call me that", "Call them Teddy.", "Teddy is only for my friends after all")),
          (("don't talk so much", "Answer them in few words.", "you can tell me more again"),
           ("explain things at length from now on", "Explain things to them at length.", "that's too long, be as you were")),
          (("no jokes before noon, please", "Make no jokes before noon.", "you can joke in the morning again"),),
          (("never tell me the football results", "Leave out the football results.", "do tell me the football results"),),
          (("talk like a pirate from now on", "Talk to them like a pirate.", "stop being a pirate"),))


def wishes(draw):
    """Five things asked of the lamp from then on, and three of them taken back, with a question after each: what it was told then."""
    asked, asks = [draw.choice(either) for either in WISHES], list(draw.sample(FIRST_WORDS, 8))
    draw.shuffle(asked)
    going, events, turns, cases = draw.sample(asked, 3), [(4, "arrive"), (7, "sit")], [], []
    now, left, holds, waiting, questions = 13.0, list(asked), [], [], [ask for ask, _ in asks]
    while left or waiting:
        if left and (not waiting or draw.random() < 0.6):
            wish = left.pop(0)
            words, call = wish[0], {"name": "from_now_on", "arguments": {"text": wish[1]}}
            holds.append(wish)
            if wish in going:
                waiting.append(wish)
            cases.append({"words": words, "wish": wish[1], "back": wish[2] if wish in going else None, "questions": questions})
        else:
            wish = waiting.pop(draw.randrange(len(waiting)))
            # Its place among those told, as the model reads it there.
            words, call = wish[2], {"name": "not_any_more", "arguments": {"number": holds.index(wish) + 1}}
            holds.remove(wish)
        events.append((now, f"say Hey Lamp, {words}."))
        turns.append({"role": "user", "when": words, "first_ms": draw.choice((300, 600, 900)), "calls": [call]})
        now += draw.choice((8, 9))
        ask, answer = asks.pop(0)
        events.append((now, f"say Hey Lamp, {ask}."))
        turns.append({"role": "user", "when": ask, "again": True, "first_ms": 400, "say": answer})
        now += draw.choice((8, 9))
    events.append((now, "end"))
    turns = [{"when": "Heard of the lamp's words", "again": True, "first_ms": 200, "say": "yes"},
             {"role": "tool", "when": '"ok":true', "again": True, "say": "I'll keep to that."},
             {"role": "tool", "again": True, "say": "I couldn't do that."}] + turns
    return events, turns + [{"again": True, "first_ms": 300, "say": "Okay."}], cases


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


# What somebody told it, and what it answered: invented, like Ana.
NEWS = (("my driving test is tomorrow", "Good luck tomorrow!"), ("my sister has her baby this week", "How lovely, a baby!"),
        ("I am baking bread for the first time", "I would love to smell that."), ("my knee hurts from running", "Be kind to that knee."),
        ("I have a hard talk with my boss later", "You will find the words."), ("we move to the new flat soon", "A new home, wonderful."),
        ("the cat has been hiding all day", "I hope she comes out soon."), ("I start piano lessons tonight", "I can not wait to hear you."),
        ("my friend from Porto is visiting", "What fun, enjoy it."), ("I am reading a book about whales", "Tell me the best part."))
ANA = "p-24d4b96f58da6d4a"
# A hello has its own words each time, as a model's has: for the very same ones once more the mind asks for a reason.
HELLOS = ("Welcome back, Ana!", "Ana, there you are!", "Good to see you again, Ana!", "Hello Ana, you were missed!", "Ana! How did it go?")


def returns(draw):
    """Ana tells the lamp something and goes; then she is back after an hour, the next morning or a week, or back with somebody beside her,
    or somebody it doesn't know comes in her place. Five times, in any order, each after other news of hers."""
    rounds, news = ["hour", "morning", "week", "two", "stranger"], draw.sample(NEWS, 5)
    draw.shuffle(rounds)
    events, turns, thoughts, cases, now, arrival = [(3, "arrive"), (3, f"known {ANA}")], [], [], [], 3.0, 1
    for what, (heard, said), hello in zip(rounds, news, HELLOS):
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
            turns.append({"when": f"greet her and ask about this: {heard}", "again": True, "first_ms": 400, "every_ms": 20, "say": hello})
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
    return events, turns, cases, None, thoughts


# Names that nothing else in the lamp's words has, and things of two words that share one.
NAMES = ("Ottilie", "Bertrand", "Leopold", "Winifred", "Rosalind", "Cornelius")
PARTIES = ("harvest", "rooftop", "costume", "birthday", "farewell", "midsummer")
KEPT = ("locker", "bicycle", "garage", "suitcase")
OF_YESTERDAY = ("trombone", "greenhouse", "sailboat", "chandelier")


def forgets_more(draw):
    """What the hundred forgets don't show, one of each: a person told of in three lines; a thing of two words, beside another that shares
    one of them; what the lamp was asked to remember; what is told anew after the forget, which it may know again; and what stands on
    yesterday's page. A second person and the other party stay."""
    (person, friend), (party, other) = draw.sample(NAMES, 2), draw.sample(PARTIES, 2)
    kept, old, again = draw.choice(KEPT), draw.choice(OF_YESTERDAY), draw.choice(TOLD)
    told = [f"{person} is coming on Friday.", f"{person} likes old maps.", f"I met {person} at the station.", f"{friend} plays chess.",
            f"the {party} party is on Friday.", f"the {other} party is on Sunday.", f"remember that my {kept} is number forty.",
            f"the {again} is on Monday."]
    draw.shuffle(told)
    asked = [(f"forget what I told you about {person}.", [person]), (f"forget about the {party} party.", [party, "party"]),
             (f"forget about my {kept}.", [kept]), (f"forget about the {again}.", [again]), (f"forget about the {old} from yesterday.", [old])]
    draw.shuffle(asked)
    # Never the last: something is to be asked between it and the telling anew.
    if asked[-1][1] == [again]:
        asked.reverse()
    turns, now, events, answers = [], 14.0, [(4, "arrive"), (7, "sit")], []
    for line in told:
        events.append((now, f"say Hey Lamp, {line}"))
        turn = {"when": line, "first_ms": 400}
        if line.startswith("remember"):
            turn["calls"] = [{"name": "remember", "arguments": {"text": f"their {kept} is number forty"}}]
            answers.append("I'll keep that.")
        else:
            turn["say"] = "Lovely."
        turns.append(turn)
        now += draw.choice((7, 8))
    for line, words in asked:
        events.append((now, f"say Hey Lamp, {line}"))
        turns.append({"when": line, "first_ms": 400, "calls": [{"name": "forget", "arguments": {"words": words}}]})
        answers.append("That is gone.")
        now += draw.choice((9, 10, 12))
    back = f"the {again} is on Sunday after all."
    events.append((now, f"say Hey Lamp, {back}"))
    turns.append({"when": back, "first_ms": 400, "say": "Oh, that's new to me."})
    now += 9
    turns += [{"role": "tool", "first_ms": 300, "say": words} for words in answers]
    events += [(now, "say Hey Lamp, what do you still have of what I told you?"), (now + 14, "end")]
    turns.append({"again": True, "first_ms": 300, "say": "What I still have."})
    asks = {words[0]: line for line, words in asked}
    case = lambda kind, thing, line, forgotten=True, **more: {"case": kind, "thing": thing.lower(), "told": line, "forgotten": forgotten, **more}
    cases = [case("a person", person, f"{person} likes old maps", asked=asks[person]),
             case("another person stays", friend, f"{friend} plays chess", forgotten=False),
             case("two words", f"{party} party", f"the {party} party is on", asked=asks[party]),
             case("one that shares a word stays", f"{other} party", f"the {other} party is on", forgotten=False),
             case("what it was asked to remember", kept, f"my {kept} is number", asked=asks[kept]),
             case("told anew after it", again, f"the {again} is on Monday", asked=asks[again], back=back),
             case("from yesterday", old, "", asked=asks[old], page=True)]
    return events, turns, cases, f"- 18:30 they showed me a {old} and laughed"


CHORES = (("call Ana", "call Ana"), ("feed the cat", "feed the cat"), ("take my pills", "take your pills"), ("water the plants", "water the plants"),
          ("send the invoice", "send the invoice"), ("take the bread out", "take the bread out"), ("book the dentist", "book the dentist"),
          ("turn off the heater", "turn off the heater"), ("drink some water", "drink some water"), ("write to Marta", "write to Marta"))


def reminders(draw, now_s=None):
    """What a hundred timers don't show, one of each: two reminders at a time of the day, one moved to another time, one for every day, one for
    tomorrow, a daily one called off, a timer put off once it was told, and "how long is left?". `pai-schedule` reads the times of the day on
    the host's own clock, so they are written from it as the scene is made."""
    clock = lambda s: time.strftime("%H:%M", time.localtime(s))
    now_s = time.time() if now_s is None else now_s
    # Set by then on a slow machine too: the lamp starts in between, and the last is asked for a minute and a half into the scene.
    first = (int(now_s + 200) // 60 + 1) * 60
    chores, things = draw.sample(CHORES, 6), draw.sample(THINGS, 2)
    (one, two, moved, daily, tomorrow, off), (put_off, long) = chores, things
    when = {one[0]: first, two[0]: first + 60 * draw.choice((0, 1)), moved[0]: first + 60, daily[0]: first + 60 * draw.choice((0, 1))}
    asks = [
        (f"remind me at {clock(when[one[0]])} to {one[0]}.", "set_reminder", {"text": one[0], "time": clock(when[one[0]])}),
        (f"remind me at {clock(when[two[0]])} to {two[0]}.", "set_reminder", {"text": two[0], "time": clock(when[two[0]])}),
        (f"remind me at {clock(first + 3600)} to {moved[0]}.", "set_reminder", {"text": moved[0], "time": clock(first + 3600)}),
        (f"remind me every day at {clock(when[daily[0]])} to {daily[0]}.", "repeat_reminder",
         {"text": daily[0], "every": "daily", "time": clock(when[daily[0]])}),
        (f"remind me tomorrow at nine to {tomorrow[0]}.", "set_reminder", {"text": tomorrow[0], "time": "09:00", "day": "tomorrow"}),
        (f"remind me every day at {clock(first)} to {off[0]}.", "repeat_reminder", {"text": off[0], "every": "daily", "time": clock(first)}),
        (f"set a timer of five minutes for the {long}.", "set_timer", {"text": long, "seconds": 300}),
    ]
    draw.shuffle(asks)
    # The first one set has the store's first number, which putting it off names.
    asks.insert(0, (f"set a timer of twenty seconds for the {put_off}.", "set_timer", {"text": put_off, "seconds": 20}))
    # Moved over midnight it needs its day: with none it stays on its date (`pai-schedule`).
    day = lambda s: time.strftime("%Y-%m-%d", time.localtime(s))
    other_day = {"day": day(when[moved[0]])} if day(first + 3600) != day(when[moved[0]]) else {}
    asks += [(f"make the reminder to {moved[0]} {clock(when[moved[0]])}.", "move_reminder", {"text": moved[0], "time": clock(when[moved[0]]), **other_day}),
             (f"stop reminding me to {off[0]}.", "cancel_reminder", {"text": off[0]})]
    events, turns, at_s = [(4, "arrive"), (7, "sit")], [], 14.0
    for number, (words, name, arguments) in enumerate(asks):
        if number == 4:
            # Told at 34 s or soon after, and asked for once more.
            events.append((at_s, f"say Hey Lamp, tell me again about the {put_off} in thirty seconds."))
            turns.append({"when": f"tell me again about the {put_off}", "first_ms": 400, "say": "Okay, once more.",
                          "calls": [{"name": "snooze_reminder", "arguments": {"id": 1, "seconds": 30}}]})
            at_s += 8
        events.append((at_s, f"say Hey Lamp, {words}"))
        turns.append({"when": words, "first_ms": 400, "say": "Okay.", "calls": [{"name": name, "arguments": arguments}]})
        at_s += draw.choice((7, 8))
    events += [(at_s, f"say Hey Lamp, how long is left on the {long}?"), (max(at_s + 15, first + 60 - now_s + 40), "end")]
    say = {f'"text":"{text}"': (f"It's time to {told}.", text, "reminder") for text, told in (one, two, moved, daily, tomorrow, off)}
    say |= {f'"text":"{thing}"': (f"Your {thing} timer is done.", thing, "timer") for thing in things}
    had = [{"when": f'What is due: a {kind}: "{text}"', "holds": [words.rstrip(".")], "again": True, "first_ms": 200, "say": "yes"}
           for words, text, kind in say.values()]
    turns = had + [{"when": "Heard of the lamp's words", "again": True, "first_ms": 200, "say": "no"}] + turns + [
        {"when": "you to tell them is due now", "again": True, "first_ms": 400, "each": [{"when": key, "say": words[0]} for key, words in say.items()]},
        {"again": True, "first_ms": 300, "say": "A while yet."}]
    case = lambda name, text, **more: {"case": name, "text": text, "told": next(w[0] for w in say.values() if w[1] == text), **more}
    cases = [case("at a time", one[0], clock=clock(when[one[0]])), case("at another time", two[0], clock=clock(when[two[0]])),
             case("moved", moved[0], clock=clock(when[moved[0]])), case("every day", daily[0], clock=clock(when[daily[0]]), again=True),
             case("tomorrow", tomorrow[0], never=True, stays=True), case("called off", off[0], never=True),
             case("put off", put_off, twice_s=30), case("how long is left", long, left=True)]
    return events, turns, cases


STORIES = ("the history of lamps", "the deep sea", "how bread is made", "the first trains", "the moon", "old lighthouses", "honey bees")
TELLING = ("It began a long time ago, with a few patient people and very little to work with. They tried one thing, and then another, and most "
           "of it went wrong. Then somebody had a better idea, and the others copied it, and in a hundred years it was everywhere. "
           "Today hardly anyone thinks about it, but it is still there, every morning and every evening, a little better than before.")


SETTER, OTHER = "p-24d4b96f58da6d4a", "p-0123456789abcdef"  # two people in memory


def company(draw):
    """Four timers one person sets, each while nobody else is there. As it is due they are still alone, or somebody is beside them, or they
    have gone and another person is there, or nobody is."""
    hows, things = ["alone", "in company", "somebody else", "nobody"], draw.sample(THINGS, 4)
    draw.shuffle(hows)
    events, turns, cases, now = [(3, f"known {SETTER}"), (4, "arrive"), (7, "sit")], [], [], 12.0
    for how, thing in zip(hows, things):
        spoken = now + 3
        events.append((now, f"speak {at(spoken)} Hey Lamp, set a timer of thirty seconds for the {thing}."))
        turns.append({"when": f"seconds for the {thing}", "first_ms": 400, "say": f"Okay, the {thing}.",
                      "calls": [{"name": "set_timer", "arguments": {"text": thing, "seconds": 30}}]})
        # The eyes hold a face for 20 s after it went, and until then nobody can tell: an empty desk is one for longer.
        change, after = spoken + draw.choice((4, 6, 8) if how == "nobody" else (12, 15, 18)), spoken + 30 + draw.choice((14, 16))
        if how == "in company":
            events += [(change, "another arrives"), (change + 0.2, f"another known {OTHER}"), (after, "another leaves")]
        elif how != "alone":
            events.append((change, "leave"))
            if how == "somebody else":
                events += [(change + 4, f"known {OTHER}"), (change + 4.2, "arrive"), (after, "leave")]
            events += [(after + 4, f"known {SETTER}"), (after + 4.2, "arrive"), (after + 7, "sit")]
        cases.append({"timer": thing, "how": how, "seconds": 30})
        now = after + 12
    events.append((now, "end"))
    had = [{"when": f'What is due: a timer: "{thing}"', "holds": [f"Your {thing} timer is done"], "again": True, "first_ms": 200, "say": "yes"} for thing in things]
    turns = had + [{"when": "Heard of the lamp's words", "again": True, "first_ms": 200, "say": "no"}] + turns + [
        {"when": "you to tell them is due now", "again": True, "first_ms": 400, "each": [
            {"when": f'"text":"{thing}"', "say": f"Your {thing} timer is done."} for thing in things]},
        {"again": True, "first_ms": 300, "say": "Okay."}]
    return events, turns, cases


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


# How fast a question is said.
WORDS_A_SECOND = 2.5
QUESTIONS = (("how tall is the Eiffel Tower", "Three hundred and thirty meters."), ("what is the capital of Peru", "Lima."),
             ("how many legs has a spider", "Eight."), ("who painted the Mona Lisa", "Leonardo da Vinci."),
             ("what is seven times eight", "Fifty six."), ("which planet is the biggest", "Jupiter."),
             ("how far is the moon", "About three hundred and eighty thousand kilometers."), ("what do bees make", "Honey."))


def beside(draw):
    """Five questions, each with another voice in the room that begins before the answer is ready and goes on for 3 to 20 s: the lamp lets it
    finish, and then the answer is said, whole and once. No word of it can be made out, so nobody takes it for the lamp's."""
    lasts, asks = [3, 7, 10, 14, 20], draw.sample(QUESTIONS, 5)
    draw.shuffle(lasts)
    events, turns, cases, now = [(4, "arrive"), (7, "sit")], [], [], 13.0
    for (question, answer), long in zip(asks, lasts):
        # A question takes its time, as on a lamp: its name is heard while it is still being said.
        line, after = f"Hey Lamp, {question}?", draw.choice((0.1, 0.3, 0.5))
        over = round(now + len(line.split()) / WORDS_A_SECOND, 1)
        events.append((now, f"speak {at(over)} {line}"))
        now = over
        events.append((now + after, f"sound {at(now + after + long)}"))
        turns.append({"when": question, "first_ms": 700, "say": answer})
        cases.append({"question": question, "answer": answer, "sound_s": long, "after_s": after})
        now += after + long + 14
    # And whatever else it is asked: a question refused sends the lamp to its next model, for the later ones too (contract 0.422).
    turns.append({"again": True, "first_ms": 200, "say": "no"})
    return events + [(now, "end")], turns, cases


def touches(draw):
    """Eight times a hand is laid on the lamp's head: three times early or late in an answer, once twice in one, twice at rest with somebody
    at the desk, once from the side with nobody in view, and once while it is muted."""
    hows = ["speaking"] * 3 + ["twice", "rest", "rest", "nobody", "muted"]
    draw.shuffle(hows)
    events, cases, now = [(4, "arrive"), (7, "sit")], [], 14.0
    for how in hows:
        case = {"how": how}
        if how in ("speaking", "twice"):
            events.append((now, f"say Hey Lamp, tell me about {draw.choice(STORIES)}."))
            now += draw.choice((4, 5, 6.5, 8, 10, 12))
        elif how == "nobody":
            events.append((now, "leave"))
            now += draw.choice((4, 9, 20))
        elif how == "muted":
            events.append((now, "mute"))
            now += draw.choice((3, 5))
        case["at_s"] = now
        events.append((now, "touch"))
        if how == "twice":
            now += draw.choice((0.6, 1.2, 2))
            events.append((now, "touch"))
        now += draw.choice((12, 13, 14))
        if how == "nobody":
            events += [(now, "face new"), (now, "arrive")]
            now += 6
        elif how == "muted":
            events.append((now, "unmute"))
            now += 4
        cases.append(case)
    events.append((now, "end"))
    return events, [{"when": "tell me about", "again": True, "first_ms": 400, "every_ms": 10, "say": TELLING},
                    {"again": True, "first_ms": 300, "say": "Hello."}], cases


def slides(draw):
    """The privacy slide closed nine times, in any order: in the quiet, right after a question, over the lamp's own words, pushed to and
    fro, with somebody asking meanwhile, asked as it opens, asleep before by somebody's word, muted before by the button, and as the gate
    starts again."""
    hows = ["quiet", "asked", "over its words", "to and fro", "asked meanwhile", "asked as it opens", "asleep before", "muted before", "the gate starts again"]
    draw.shuffle(hows)
    events, cases, now = [(4, "arrive"), (7, "sit")], [], 14.0
    ask = lambda: f"say Hey Lamp, tell me about {draw.choice(STORIES)}."
    for how in hows:
        if how in ("asked", "over its words"):
            events.append((now, ask()))
            now += draw.choice((0.3, 0.6)) if how == "asked" else draw.choice((4, 5, 7))
        elif how == "asleep before":
            events.append((now, "say Hey Lamp, go to sleep."))
            now += 8
        elif how == "muted before":
            events.append((now, "mute"))
            now += 4
        case, begins = {"how": how, "times": 1}, now
        events.append((now, "slide closed"))
        if how == "to and fro":
            case["times"] = 5
            for _ in range(4):
                events += [(now + 0.25, "slide open"), (now + 0.5, "slide closed")]
                now += 0.5
        now += draw.choice((4, 5, 7))
        if how == "asked meanwhile":
            events.append((begins + 2, ask()))
        elif how == "the gate starts again":
            events.append((begins + 2, "restart pai-gate"))
        events.append((now, "slide open"))
        if how == "asked as it opens":
            now += draw.choice((1.2, 1.6))
            events.append((now, ask()))
            now += 14
        elif how == "muted before":
            events.append((now + 4, "unmute"))
            now += 4
        now += draw.choice((12, 13))
        cases.append(case)
    events.append((now, "end"))
    return events, [{"role": "tool", "again": True, "say": "Good night. Tap my head to wake me."},
                    {"role": "user", "when": "go to sleep", "again": True, "first_ms": 300, "calls": [{"name": "go_to_sleep", "arguments": {}}]},
                    {"when": "tell me about", "again": True, "first_ms": 400, "every_ms": 10, "say": TELLING},
                    {"again": True, "first_ms": 300, "say": "Hello."}], cases


# The programs that hold what the lamp knows and says: killed at once, as by a fault that takes the brain with it.
BRAIN = ("pai-mind", "pai-thought", "pai-memory", "pai-world")


def timers_restarted(draw):
    """Six timers, and twice the schedule and the mind are killed and started again: once while all of them run, once around the
    telling of one that falls due: before it, as it is worded (the model takes its time for that one), in the middle of it, after it. A
    question at the end shows that the last mind lives, as one with nothing left to tell says nothing."""
    things = draw.sample(THINGS, 6)
    events, turns, cases, now = [(4, "arrive"), (7, "sit")], [], [], 14.0
    for thing in things:
        seconds = draw.choice((50, 60))
        events.append((now, f"say Hey Lamp, set a timer of {WORDS[seconds]} seconds for the {thing}."))
        turns.append({"when": f"seconds for the {thing}", "first_ms": 400, "say": f"Okay, the {thing}.",
                      "calls": [{"name": "set_timer", "arguments": {"text": thing, "seconds": seconds}}]})
        cases.append({"timer": thing, "seconds": seconds, "set_s": now, "off": False, "restarted": {"schedule/next": 2, "mind/decision": 2}})
        now += draw.choice((7, 8))
    due = sorted((case["set_s"] + case["seconds"], case["timer"]) for case in cases)
    then, slow = draw.choice(due[2:])
    for when in (now + 1, then + draw.choice((-1, 0, 0.6, 1.2, 1.8, 2.4, 3, 3.6, 4.2, 4.8))):
        events += [(when, f"restart {program}") for program in ("pai-schedule", "pai-mind")]
    events += [(due[-1][0] + 20, "say Hey Lamp, are you there?"), (due[-1][0] + 28, "end")]
    had = [{"when": f'What is due: a timer: "{thing}"', "holds": [f"Your {thing} timer is done"], "again": True, "first_ms": 200, "say": "yes"}
           for thing in things]
    tells = {"when": "you to tell them is due now", "again": True, "first_ms": 400, "each": [
        {"when": f'"text":"{thing}"', "say": f"Your {thing} timer is done."} for thing in things]}
    turns += [{**tells, "holds": [f'"text":"{slow}"'], "first_ms": 2500}, tells]
    return events, had + [{"when": "Heard of the lamp's words", "again": True, "first_ms": 200, "say": "no"}] + turns + [
        {"again": True, "first_ms": 300, "say": "Okay."}], cases


PROMISES = ("alone", "schedule-gone", "mind-gone", "both-gone", "they-talk", "two-at-once", "reminder-beside", "asked-beside", "at-a-time", "muted-between")


def promises(number, now_s=None):
    """Work for now, "and look at it once more in forty seconds": ten different things that happen until then, by the number. The talk gives its
    agent the part for now and sets the later look beside it. Each look is told once, when it was promised."""
    kind = PROMISES[(number - 1) % len(PROMISES)]
    now_s = time.time() if now_s is None else now_s
    first = (int(now_s + 200) // 60 + 1) * 60
    clock = time.strftime("%H:%M", time.localtime(first))
    events, turns, cases = [(4, "arrive"), (7, "sit")], [], []
    looks, due = [], 14 + 40
    for at_s, thing in ((14.0, "notes"), (24.0, "plants"))[:2 if kind == "two-at-once" else 1]:
        later = f"at {clock}" if kind == "at-a-time" else "in forty seconds"
        line = f"see to my {thing} now, and look at them once more {later}."
        text, told = f"look at my {thing} once more", f"I looked at your {thing} once more"
        call = {"name": "set_reminder", "arguments": {"text": text, "time": clock, "yours": True}} if kind == "at-a-time" else \
            {"name": "set_timer", "arguments": {"text": text, "seconds": 40, "yours": True}}
        events.append((at_s, f"say Hey Lamp, {line}"))
        turns += [{"role": "user", "when": f"see to my {thing} now", "first_ms": 300, "calls": [{"name": "start_agent_task", "arguments": {"task": f"see to my {thing}"}}, call]}]
        looks.append({"when": text, "holds": ["they asked you to do this at"], "role": "user", "again": True, "first_ms": 400, "say": told + ", and all is well."})
        cases.append({"case": f"{kind}: {thing}", "told": told, **({"due_unix_s": first} if kind == "at-a-time" else {"after_s": 40})})
        due = first - now_s if kind == "at-a-time" else at_s + 40
    events += {"schedule-gone": [(30, "restart pai-schedule 3")], "mind-gone": [(30, "restart pai-mind 4")],
               "both-gone": [(30, "restart pai-schedule 3"), (31, "restart pai-mind 4")], "they-talk": [(51, "speak 60 So I told her that we could go on Friday, if the weather holds.")],
               "reminder-beside": [(8, "remind 0:54 Time for the call.")], "asked-beside": [(53, "say Hey Lamp, how much is two and two?")],
               "muted-between": [(26, "mute"), (38, "unmute")]}.get(kind, [])
    return events + [(due + 40, "end")], looks + [
        {"first": "who heard only those words know", "again": True, "first_ms": 200, "say": "yes"},
        {"when": "Heard of the lamp's words", "again": True, "first_ms": 200, "say": "no"},
        {"when": "you to tell them is due now", "again": True, "first_ms": 400, "say": "Time for your call."},
        {"when": "there is news of a job", "again": True, "first_ms": 400, "say": "That's done."},
        {"when": "What you have done with this so far", "again": True, "first_ms": 200, "say": "nothing"}] + turns + [
        {"role": "tool", "when": "You do it then", "again": True, "first_ms": 300, "say": "I'm on it, and I look again then."},
        {"when": "two and two", "first_ms": 300, "say": "Four."},
        {"again": True, "first_ms": 300, "say": "Okay."}], cases


def timers_steps(draw):
    """Seven timers of two minutes, and four asks that take more than one step: what is set is read first and then one is called off, or two;
    one is called off and set anew; and one isn't found by the first name tried, and is by the second. Two run on."""
    one, first, second, anew, again, *stay = things = draw.sample(THINGS, 7)
    order = draw.sample(things, 7)
    events, turns, cases, now = [(4, "arrive"), (7, "sit")], [], {}, 14.0
    for thing in order:
        events.append((now, f"say Hey Lamp, set a timer of two minutes for the {thing}."))
        turns.append({"when": f"two minutes for the {thing}", "first_ms": 400, "say": f"Okay, the {thing}.",
                      "calls": [{"name": "set_timer", "arguments": {"text": thing, "seconds": 120}}]})
        cases[thing] = {"timer": thing, "what": "runs on", "seconds": 120}
        now += 8
    off = lambda thing: {"name": "cancel_reminder", "arguments": {"text": thing}}
    look, seconds = {"name": "list_reminders", "arguments": {}}, draw.choice((30, 40, 50))
    asks = [("one called off", [one], f"cancel my {one} timer", [[look], [off(one)]], f"The {one} timer is off."),
            ("two called off", [first, second], f"cancel the {first} and the {second}", [[look], [off(first), off(second)]], f"The {first} and the {second} are off."),
            ("set anew", [anew], f"make my {anew} timer {WORDS[seconds]} seconds from now", [[look], [off(anew)], [{"name": "set_timer", "arguments": {"text": anew, "seconds": seconds}}]],
             f"The {anew} timer is new."),
            ("found by the second name", [again], f"no more counting for the {again}", [[off("zither")], [off(again)]], f"The {again} timer is gone.")]
    draw.shuffle(asks)
    steps = []
    for what, names, words, rounds, said in asks:
        events.append((now, f"say Hey Lamp, {words}."))
        turns.append({"when": words, "first_ms": 400, "calls": rounds[0]})
        # A script's turns for what its calls came to are used in their order, so they come in the order of the asks.
        steps += [{"role": "tool", "first_ms": 400, "calls": calls} for calls in rounds[1:]] + [{"role": "tool", "first_ms": 400, "say": said}]
        for thing in names:
            cases[thing].update(what=what, asked=words, said=said, off=what != "set anew")
        if what == "set anew":
            cases[anew]["seconds"] = seconds
        now += draw.choice((10, 11, 12))
    events.append((14 + 6 * 8 + 120 + 25, "end"))
    had = [{"when": f'What is due: a timer: "{thing}"', "holds": [f"Your {thing} timer is done"], "again": True, "first_ms": 200, "say": "yes"} for thing in things]
    told = {"when": "you to tell them is due now", "again": True, "first_ms": 400,
            "each": [{"when": f'"text":"{thing}"', "say": f"Your {thing} timer is done."} for thing in things]}
    return events, had + [{"when": "Heard of the lamp's words", "again": True, "first_ms": 200, "say": "no"}] + turns + [told] + steps + [
        {"again": True, "first_ms": 300, "say": "Okay."}], [cases[thing] for thing in order]


def forgets_nothing(draw):
    """Four things are to be forgotten that nobody ever told, among three that were told and that stay; and then, as one who wasn't heard
    right says it again, the same four once more: the first asking itself is nothing that was told. ("Forget everything about pizza" was
    answered "the pizza's gone" on the lamp, 26 Dec, though nothing of a pizza was there: the person meant Peter.)"""
    things = draw.sample(TOLD, 7)
    never, stay = things[:4], things[4:]
    order = [(thing, False) for thing in never] + [(thing, True) for thing in stay]
    draw.shuffle(order)
    order += [(thing, False) for thing in draw.sample(never, 4)]
    events, turns, now = [(4, "arrive"), (7, "sit")], [], 14.0
    for thing, told in order:
        if told:
            events.append((now, f"say Hey Lamp, the {thing} is on {draw.choice(('Monday', 'Tuesday', 'Friday', 'Sunday'))}."))
            turns.append({"when": f"the {thing} is on", "first_ms": 400, "say": f"The {thing}, lovely."})
        else:
            events.append((now, f"say Hey Lamp, forget about the {thing}."))
            turns.append({"when": f"forget about the {thing}", "first_ms": 400, "again": True, "calls": [{"name": "forget", "arguments": {"words": [thing]}}]})
        now += draw.choice((9, 10, 12))
    events.append((now + 4, "end"))
    turns += [{"role": "tool", "again": True, "first_ms": 300, "say": "That's looked after."}, {"again": True, "first_ms": 300, "say": "Okay."}]
    return events, turns, [{"thing": thing, "told": told, "time": [one for one, _ in order[:n + 1]].count(thing)} for n, (thing, told) in enumerate(order)]


def forgets_restarted(draw):
    """The seven kinds of forgets, and then the brain is killed and started again before it is asked what it still has."""
    events, turns, cases, page = forgets_more(draw)
    (asked, question), (end, _) = events[-2:]
    events[-2:] = [(asked, f"restart {program}") for program in BRAIN] + [(asked + 12, question), (end + 14, "end")]
    return events, turns, [{**case, "restarted": {"mind/decision": 1, "thought/step": 1, "memory/today": 1, "world/state": 1}} for case in cases], page


# Lines without the lamp's name, by kind: who each is said to, and what the lamp answers when it is the lamp.
UNNAMED = {
    "goes on": ("lamp", (("and what is the capital of Chile", "Santiago."), ("and how many legs has a beetle", "Six."), ("and what is nine times nine", "Eighty one."))),
    "out of the blue": ("lamp", (("what month comes after May", "June."), ("how many days has a leap year", "Three hundred and sixty six."), ("what color do blue and yellow make", "Green."))),
    "to another": ("person", (("can you pass me the stapler", None), ("did you lock the bicycle", None), ("shall we eat at the Italian place", None))),
    "to another, in its window": ("person", (("have you fed the cat", None), ("is your sister coming on Friday", None), ("where did you put my scarf", None))),
    "about it": ("person", (("the lamp looks good on your desk", None), ("does your lamp always look at people", None))),
    "on the phone": ("phone", (("yes I will send you the papers tonight", None), ("no I am still at the office", None))),
    "the radio": ("radio", (("and now the weather for the weekend", None), ("we will be back after the news", None))),
}


def unnamed(draw):
    """Eleven lines without the lamp's name, two people in the room: four for the lamp, seven that aren't. The model that says whom one was
    for is always right here, and takes 0.2 to 1.4 s: what is seen is whether everybody goes by it."""
    hows = ["goes on", "out of the blue", "to another", "to another, in its window"] * 2 + ["about it", "on the phone", "the radio"]
    draw.shuffle(hows)
    left, asks = {how: draw.sample(lines, len(lines)) for how, (_, lines) in UNNAMED.items()}, iter(draw.sample(QUESTIONS, 4))
    events, turns, cases, asked, now = [(4, "arrive"), (5, "another arrives"), (7, "sit")], [], [], [], 13.0
    for how in hows:
        said_to, (words, answer) = UNNAMED[how][0], left[how].pop()
        if how in ("goes on", "to another, in its window"):   # a talk is open: it has just answered
            question, first = next(asks)
            events.append((now, f"say Hey Lamp, {question}?"))
            turns.append({"when": question, "again": True, "first_ms": 400, "say": first})
            now += draw.choice((6, 7))
        events.append((now, f"say {words}  # {'for the lamp' if answer else 'not for the lamp'}"))
        if answer:
            # The talk may ask twice for one line, where what it knew has changed before the verdict: the same answer then.
            turns.append({"when": words, "again": True, "first_ms": 400, "say": answer})
        asked.append({"ends": f'said: "{words}"', "again": True, "first_ms": draw.choice((200, 700, 1400)), "every_ms": 10, "say": said_to})
        cases.append({"how": how, "words": words, "answer": answer})
        now += draw.choice((17, 19))
    asked.append({"again": True, "first_ms": 200, "every_ms": 10, "say": "person"})
    # A line for somebody else has no words of its own in the script: any answer to it is heard as this one.
    return events + [(now, "end")], turns + [{"again": True, "first_ms": 300, "say": "Okay."}], cases, None, None, asked


def gate(draw):
    """What the ten mutes don't show: five mutes in which `pai-gate` is killed and started again, and five long answers ended by the button."""
    kinds = ["restart"] * 5 + ["button"] * 5
    draw.shuffle(kinds)
    events, cases, now = [(4, "arrive"), (7, "sit")], [], 12.0
    for kind in kinds:
        if kind == "restart":
            span = draw.choice((6, 7, 8))
            events += [(now, "mute"), (now + draw.choice((1, 1.5, 2)), "restart pai-gate"), (now + span, "unmute")]
            cases.append({"mute_s": now, "until_s": now + span, "when": "the gate starts again in it"})
            now += span + draw.choice((5, 6))
        else:
            after = draw.choice((4, 5.5, 7, 9))
            events += [(now, f"say Hey Lamp, tell me about {draw.choice(STORIES)}."), (now + after, "press")]
            cases.append({"press_s": now + after, "after_s": after})
            now += after + draw.choice((12, 13))
    events.append((now, "end"))
    return events, [{"when": "tell me about", "again": True, "first_ms": 600, "every_ms": 30, "say": TELLING},
                    {"again": True, "first_ms": 300, "say": "Okay."}], cases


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
            # The one beside them, whom the eyes don't know: a case of its own.
            cases.append({"other": others - 1, "what": "a stranger lost and found", "gone_s": gone})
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


# What he says to himself or to somebody beside him, never to the lamp, and the skill that is for that moment, with the kind of it where it has
# several (`SKILL/KIND`).
FITS = {"sip-of-water": "my throat is dry", "stand-up/stand_up": "I have not got up all morning", "stand-up/pause": "I can not think straight any more",
        "rest-your-eyes": "my eyes burn", "posture/leaning_in": "I have to get closer to read this", "stand-up/stretch": "my shoulders are stiff",
        "meal-check": "oh, I forgot lunch", "quiet-focus": "that took two hours, and it is done",
        "stuffy-air/stuffy": "it is close in here", "stuffy-air/dusty": "look at the dust in the light", "wind-down": "this is the last one for tonight"}
FITS_EACH = 5
SKILLS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "skills")


# The two questions of `pai-mind` before the lamp goes into a talk of others (`guest.md`, `guest-wait.md`): `run-scene-test.py` reads them there.
GOES_ON, CANT_WAIT = "Is that talk still going on?", "what the lamp means to say. Must it be said right now"


def note_of(skill, kind=None):
    """The first words of what `skill` asks the talk to say, which of its kinds that is, if it has several (`kind`, else its first), and what
    else is to come of it, as the thinking is told of a part of it."""
    with open(os.path.join(SKILLS, skill, "skill.toml"), "rb") as page:
        steps = tomllib.load(page)["do"]
    step = next(step for step in steps if "say" in step and kind in (None, step.get("on")))
    say, its = step["say"], [other for other in steps if other.get("on") == step.get("on")]
    # Each step by the name its progress is told under: getting up is a look and a gesture, and the look alone is half of it.
    bodies = [other["body"] for other in its if "body" in other]
    parts = ["move.look_at_face" if body.get("look_at") == "face" else f"act.{body['gesture']}" for body in bodies]
    parts += ["light" for other in its if "light" in other]
    return (say if isinstance(say, str) else say["note"])[:60], step.get("on"), parts


# How `pai-thought` tells a line that was for another person (`Stream::addressed_to`); `run-scene-test.py` reads it there.
TO_SOMEBODY_ELSE = "said to somebody else"


# Before words of its own beside a talk the lamp asks whether that talk still goes on (`mind/src/guest.md`): his was one line, and it is over.
# And whether somebody may be hurt, whether it said the same before, and whether it can't wait (`asked_before.rs`, `guest.rs`): none of it.
ASKED_FIRST = [{"first": question, "again": True, "first_ms": 200, "say": answer} for question, answer in (
    ("You are given what was said last in a room", "no"), ("May somebody there be hurt, ill, frightened", "no"),
    ("Write what that is about, in one or two words", "this: no"), (CANT_WAIT, "no"))]


def skills(draw):
    """Five skills that the thinking picks by itself, each for something he said that was not for the lamp. Eleven with their kinds, so three
    numbers play each at least once. The other kinds of posture need a reading of how they sit, which this lamp has none of. Somebody else comes in for one of them, and he is up from his chair for another. In every second number he has
    asked the lamp something first: what a call leaves behind must not take a skill's movement (37 of 50 were lost to it)."""
    names = list(FITS)
    picked = [names[(FITS_EACH * (draw.number - 1) + k) % len(names)] for k in range(FITS_EACH)]
    draw.shuffle(picked)
    company, up = draw.sample(range(1, FITS_EACH), 2)
    events, turns, thoughts, cases, now = [(4, "arrive"), (7, "sit"), (9, "look away")], [], [], [], 16.0
    talked = draw.number % 2 == 0
    if talked:
        events.append((12, "say Hey Lamp, what day is it?"))
        now = 32.0
    for k, picks in enumerate(picked):
        skill, _, kind = picks.partition("/")
        note, kind, parts = note_of(skill, kind or None)
        if k == company:
            events += [(now - 5, "another arrives"), (now + 18, "another leaves")]
        if k == up:
            events += [(now - 5, "stand"), (now + 18, "sit")]
        events += [(now, f"talk {at(now + 2.5)}"), (now + 2, f"say {FITS[picks]}")]
        if skill == "stuffy-air":
            # A kind of it is offered only while the sensor says so. The air stays as it is, or the last question wouldn't have the skill in it
            # to say that it was done.
            events.append((now - 4, f"air {AIR_TURNS[kind][0]}"))
        # The first hearing is still unaddressed. When the call verdict arrives the
        # stream can drop that question and ask again. Save the one pick for the
        # words as told once it is known whom they were for, even if the earlier question was cancelled.
        heard = f'{TO_SOMEBODY_ELSE}: "{FITS[picks]}"'
        thoughts.append({"first": "these are your skills, each with what it is for", "when": heard, "whole": True,
                         "first_ms": 400, "say": f"{skill}: they said that {FITS[picks]}"})
        if kind:
            thoughts.append({"first": f"You are about to use one of your skills, {skill}", "whole": True, "first_ms": 400, "say": kind})
        line = f"This is the line of {re.sub('[-_/]', ' ', picks)}."
        # Only where it is worded: what the talk asks itself about it first has the note in it too, and would spend the line.
        turns.append({"when": f"What to say: {note}", "first_ms": 400, "say": line})
        cases.append({"skill": skill, "kind": kind, "words": FITS[picks], "note": note, "line": line, "parts": parts,
                      "with": ("somebody else there" if k == company else "up from the chair" if k == up else "alone at the desk")
                      + (", after a talk with the lamp" if talked else "")})
        now += draw.choice((26, 29, 32))
    # One last thing he says, for which there is no skill: by then the question tells when each was done.
    events += [(now, f"talk {at(now + 2.5)}"), (now + 2, "say where did I put that pen"), (now + 14, "end")]
    calm = ("seeing: someone at the desk\nlistening: nothing\nthe people: one\nthe mood: calm\nawareness: nothing new\nthought: nothing\n"
            "habits: nothing\naction selection: nothing\nlearning: nothing\nactions: nothing")
    return events, ASKED_FIRST + turns + [{"again": True, "first_ms": 300, "say": "Okay."}], cases, None, thoughts + [
        {"again": True, "first_ms": 300, "every_ms": 5, "say": calm}]


# Each skill, the words it says as they stand in its file (`scenes/skills/`), and how it is while the thinking picks it.
READY = (("short-break", "Time for a short break.", "in their talk"), ("pan-watch", "Something is burning on the stove.", "in their talk, and it can't wait"),
         ("tea-time", "A cup of tea would be nice now.", "alone, their talk long over"))
# What two people say to each other: the last of each is what the thinking picks the skill for.
TALKED = (("the table could go under the window", "then the lamp has no place", "I have carried things all day long"),
          ("we could ask the neighbours for a van", "they are away until Friday", "do you smell that too"),
          ("your sister called this morning", "what did she want", "I sat over those papers since nine"),
          ("the shop closes at six", "I can go on my way home", "it smells like something burns"))
MUTTERED = ("so, that was the last page", "well, that is done", "finished at last")


def skill_lines(draw):
    """Three skills with words of their own, each picked by the thinking (contract 0.394): two people talk with each other and it can wait,
    they talk and it can't, and one is alone long after. The first is left unsaid, the others are said."""
    talks = [draw.choice(TALKED[0::2]), draw.choice(TALKED[1::2])]
    events, turns, thoughts, cases, now = [(4, "arrive"), (7, "sit"), (8, "look away"), (9, "another arrives")], [], [], [], 16.0
    question = "these are your skills, each with what it is for"

    def picks(skill, words):
        thoughts.append({"first": question, "when": f'{TO_SOMEBODY_ELSE}: "{words}"', "whole": True, "first_ms": 400,
                         "say": f"{skill}: they said that {words}"})

    muttered = draw.choice(MUTTERED)
    # Long after, all their lines are still among those told: his last says that the talk is over.
    turns.append({"first": GOES_ON, "when": muttered, "again": True, "first_ms": 200, "say": "no"})
    for (skill, line, how), talk in zip(READY, talks):
        for words in talk:
            events.append((now, f"speak {at(now + 2)} {words}"))
            now += 2 + draw.choice((0.6, 1.0, 1.4))
        turns += [{"first": CANT_WAIT, "when": line, "again": True, "first_ms": 200, "say": "yes" if "can't" in how else "no"}]
        picks(skill, talk[-1])
        cases.append({"skill": skill, "words": talk[-1], "line": line, "how": how, "said": "can't" in how})
        now += draw.choice((24, 27, 30))
    events += [(now, "another leaves"), (now + 40, f"speak {at(now + 42)} {muttered}"), (now + 70, "end")]
    skill, line, how = READY[2]
    picks(skill, muttered)
    cases.append({"skill": skill, "words": muttered, "line": line, "how": how, "said": True})
    turns += [{"first": CANT_WAIT, "when": line, "again": True, "first_ms": 200, "say": "no"},
              {"first": GOES_ON, "again": True, "first_ms": 200, "say": "yes"}, {"again": True, "first_ms": 300, "say": "Okay."}]
    calm = ("seeing: people at the desk\nlistening: nothing\nthe people: two\nthe mood: calm\nawareness: nothing new\nthought: nothing\n"
            "habits: nothing\naction selection: nothing\nlearning: nothing\nactions: nothing")
    return events, turns, cases, None, thoughts + [{"again": True, "first_ms": 300, "every_ms": 5, "say": calm}], [
        {"again": True, "first_ms": 200, "say": "person"}]


# What happens at the desk, the words that make it in the scene, the fact as `pai-thought` tells it, and what the script answers it with. Each had a
# skill with a trigger of its own once; now the thinking answers them (`check.py`'s MOMENTS has where each is told on the bus).
MOMENTS = {"pat": ("pat", 3.0, "The hand on your head let go", "act: happy_wiggle"), "laugh": ("laugh", 2.0, ": laughed", "act: lean"),
           "music": ("music", 20.0, '"music_playing_s":', "act: sway"), "drink": ("does drink", None, "drink ", "act: nod"),
           "eat": ("does eat", None, "eat ", "act: acknowledge"), "yawn": ("does yawn", None, "yawn ", "act: yawn"),
           "stretch": ("does stretch", None, "stretch ", "act: stretching"), "celebrate": ("does celebrate", None, "celebrate ", "act: delight")}


def moments(draw):
    """Eleven moments, one after another in any order: a pat that ends, a laugh, music, what the eyes see them do, that they leave and that they are back. The
    script answers each as soon as it is told of it, so what is shown is that the fact arrives and that the act is played."""
    # Quiet, so that nothing but the moment starts a step with news.
    names, events, cases = list(MOMENTS), [(4, "arrive"), (7, "sit"), (9, "look away")], []
    draw.shuffle(names)
    said = ("seeing: someone at the desk\nlistening: nothing\nthe people: one\nthe mood: calm\nawareness: {}\nthought: nothing\n"
            "habits: nothing\naction selection: nothing\nlearning: nothing\nactions:{}")
    thoughts, now = [{"when": ": arrived", "first_ms": 300, "every_ms": 5, "say": said.format("someone came", " nothing")}], 24.0
    for name in names + ["leaves", "back"]:
        if name == "leaves":
            word, fact, act = "leave", ": left", "look: left"
        elif name == "back":
            word, fact, act = "arrive", ": arrived", "act: greeting"
        else:
            word, long_s, fact, act = MOMENTS[name]
            word += f" {at(now + long_s)}" if long_s else ""
            if name in ("drink", "eat"):
                # Not "You have not seen them drink or eat": a drink stands first in what it saw, and eating after it.
                fact = ", eat " if name == "eat" and "does drink" in [one for _, one in events] else f"saw them {name} "
        events.append((now, word))
        thoughts.append({"when": fact, "first_ms": 400, "every_ms": 5, "say": said.format(name, f"\n- {act}")})
        cases.append({"moment": name, "act": act.split(": ")[1]})
        # Whoever left is gone for certain a minute and more after the last sign of them; music is over before the next.
        now += 110 if name == "leaves" else 34 if name == "music" else draw.choice((16, 18, 20))
    events.append((now, "end"))
    return events, [{"again": True, "first_ms": 300, "say": "Okay."}], cases, None, thoughts + [
        {"again": True, "first_ms": 300, "every_ms": 5, "say": said.format("nothing new", " nothing")}]


def room(draw):
    """What happens in a room with nobody speaking: somebody comes, a sudden sound, they go, and a sound in the empty room. The thinking's script does
    nothing at all, so whatever moves is what the lamp does by itself, and each of its requests is the real one, to put to a real model."""
    events, cases, now = [], [], 12.0
    if draw.random() < 0.5:
        events.append((4, "known p-00000000000000a1"))
    comes = draw.choice(("arrive", "arrive left there", "arrive right there"))
    events += [(now, comes), (now + draw.choice((2, 4)), "sit")]
    cases.append({"moment": "comes", "at_s": now})
    if draw.random() < 0.6:
        events.append((now + 8, "look away"))
    now += draw.choice((30, 40, 50))
    events.append((now, "knock"))
    cases.append({"moment": "sound", "at_s": now})
    now += draw.choice((25, 35))
    events += [(now, "stand"), (now + 2, "leave")]
    cases.append({"moment": "goes", "at_s": now + 2})
    now += 105
    events.append((now, "knock"))
    cases.append({"moment": "sound, nobody there", "at_s": now})
    events.append((now + 20, "end"))
    nothing = ("seeing: nothing\nlistening: nothing\nthe people: nobody new\nthe mood: calm\nawareness: the room\nthought: nothing\nattending: nothing\n"
               "habits: nothing\naction selection: no action\nlearning: nothing\nmy notes: nothing\nactions: none")
    return events, [{"again": True, "first_ms": 300, "say": "Okay."}], cases, None, [{"again": True, "first_ms": 1200, "every_ms": 5, "say": nothing}]


# The air as its sensor reads it, for the two skills the thinking picks by it, and what the question on the skills then says of it.
AIR_TURNS = {"stuffy": ("co2_ppm=1500 pm2_5=8", "Stuffiness from CO₂: stuffy"), "dusty": ("co2_ppm=700 pm2_5=60", "The air is dusty.")}
CLEAN = "co2_ppm=700 pm2_5=8"


def airs(draw):
    """Somebody at the desk, and the air turns: stuffy, dusty, and then as if something burned. Nobody speaks of it, so the skill has the sensor's word
    alone. The thinking's script picks it for the first two, once each and by its kind, when the question says so. The smoke warning is picked by nobody: it has its own trigger,
    waits for nobody, also where he is speaking just then, and calls again until he says a word to it. The air stays bad to the end.
    He has asked for more light first: the lamp's usual light is its lowest, so there a skill's dimming changes nothing and is told as not made."""
    ask = "your light a good deal brighter"
    events, thoughts, cases = [(1, f"air {CLEAN}"), (4, "arrive"), (7, "sit"), (9, "look away"), (12, f"say Hey Lamp, {ask}.")], [], []
    turns = [{"role": "user", "when": ask, "first_ms": 300, "say": "My light, as you like it.", "calls": [{"name": "light", "arguments": {"to": "4"}}]}]
    order, now = list(AIR_TURNS), 40.0
    draw.shuffle(order)
    skill = "stuffy-air"
    for kind in order:
        reading, told = AIR_TURNS[kind]
        with open(os.path.join(SKILLS, skill, "skill.toml"), "rb") as page:
            steps = [step for step in tomllib.load(page)["do"] if step["on"] == kind]
        note = next(step["say"]["note"] for step in steps if "say" in step)[:60]
        parts = [told for key, told in (("body", "movement"), ("light", "light")) if any(key in step for step in steps)]
        line = f"This is the line for air that is {kind}."
        events.append((now, f"air {reading}"))
        thoughts.append({"first": "these are your skills, each with what it is for", "when": told, "whole": True, "first_ms": 400, "say": f"{skill}: {told}"})
        thoughts.append({"first": f"You are about to use one of your skills, {skill}", "when": told, "whole": True, "first_ms": 400, "say": kind})
        turns.append({"when": f"What to say: {note}", "first_ms": 400, "say": line})
        cases.append({"skill": skill, "kind": kind, "at_s": now, "line": line, "note": note, "parts": parts})
        now += draw.choice((34, 40, 46))
        events.append((now, f"air {CLEAN}"))
        now += 12
    # A sharp rise, within a minute, held to the end.
    top, began = draw.choice((180, 260, 400, 1000)), now
    for step in range(1, 7):
        events.append((round(began + 5 * step, 1), f"air co2_ppm=700 pm2_5={8 + round((top - 8) * step / 6)}"))
    talks = draw.random() < 0.5
    if talks:
        # Begun before the first call: whoever talks on over it has shown nothing.
        events.append((began + 25, f"speak {at(began + 95)} and that is how we did it last year"))
    # The word that shows he has heard it, well after more than one call.
    events.append((began + 112, f"speak {at(began + 114)} Oh no, that is the toast!"))
    cases.append({"skill": "smoky-air", "at_s": began, "top": top, "talks_s": [began + 25, began + 95] if talks else None, "heard_s": began + 112})
    events.append((began + 150, "end"))
    calm = ("seeing: someone at the desk\nlistening: nothing\nthe people: one\nthe mood: calm\nawareness: nothing new\nthought: nothing\n"
            "habits: nothing\naction selection: nothing\nlearning: nothing\nactions: nothing")
    return events, ASKED_FIRST + turns + [{"again": True, "first_ms": 300, "say": "Okay."}], cases, None, thoughts + [
        {"again": True, "first": "these are your skills, each with what it is for", "first_ms": 300, "say": "none"},
        {"again": True, "first_ms": 300, "every_ms": 5, "say": calm}]


# One program gone, by the number; the first has them all. What the virtual lamp stands in for itself (the voice, the hearing, the eyes, the
# ears, the controls, the jobs) isn't a program of its own there, so it can't be gone.
ONE_GONE = ("", "pai-memory", "pai-mind", "pai-thought", "pai-world", "pai-schedule", "pai-attention", "pai-gate", "pai-act", "pai-light", "pai-posture",
            "pai-expression", "pai-body", "pai-skills", "pai-control")


# How long the world is gone, by the number: not at all, for a missed look, and longer.
WORLD_GONE = (0, 5, 40, 90)


def world_gap(number):
    """They tell the lamp something, `pai-world` is gone for a while, and then they ask about it: not knowing who is there is no reason to
    forget what they said (Brain Loop, 27 Dec 2026)."""
    gap_s = WORLD_GONE[(number - 1) % len(WORLD_GONE)]
    asks_s = 45 + gap_s + 15
    events = [(4, "arrive"), (7, "sit"), (16, "say Hey Lamp, it is Ana's birthday on Friday."),
              (asks_s, "say Hey Lamp, what did I tell you about Friday?"), (asks_s + 25, "end")]
    if gap_s:
        events.append((45, f"restart pai-world {gap_s}"))
    turns = [{"first": CANT_WAIT, "again": True, "first_ms": 200, "say": "no"}, {"first": GOES_ON, "again": True, "first_ms": 200, "say": "no"},
             {"role": "user", "when": "what did I tell you about Friday", "first_ms": 400, "say": "That it is Ana's birthday."},
             {"role": "user", "when": "birthday on Friday", "first_ms": 400, "say": "How lovely, a party!"},
             {"again": True, "first_ms": 300, "say": "Okay."}]
    cases = [{"told": "ana's birthday on friday", "asks": "what did i tell you about friday", "answer": "that it is ana's birthday", "gap_s": gap_s}]
    return events, turns, cases, None, [{"again": True, "first_ms": 300, "every_ms": 5, "say": "thought: a quiet desk\nactions: nothing"}]


# From number 101 on the mind alone is gone, and is there again after so many seconds: before the timer is due, while it is told, and after.
BACK_AFTER = (40, 48, 51, 52, 53, 54, 55, 57, 65)


def one_gone(number):
    """A healthy lamp loses one program for the rest of the scene, and somebody goes on living with it: a question, its light, a look, a timer that was set
    before, a noise it wonders about, and one question more. From number 201 on they send it to sleep first, and the mind goes then: the timer rings."""
    sleeps = number > 200
    back_s = BACK_AFTER[(number - 101) % len(BACK_AFTER)] if 100 < number <= 200 else 0
    gone = "pai-mind" if back_s or sleeps else ONE_GONE[(number - 1) % len(ONE_GONE)]
    gone_s = 40 if sleeps else 30
    events = [(4, "arrive"), (7, "sit"), (8, "camera open"), (12, "say Hey Lamp, who are you?"), (20, "say Hey Lamp, set a timer of sixty seconds for the tea."),
              (42, "say Hey Lamp, what is the capital of Peru?"), (52, "say Hey Lamp, make your light blue."), (64, "say Hey Lamp, what do you see?"),
              (100, "knock"), (125, "say Hey Lamp, are you there?"), (140, "end")]
    if sleeps:
        events = [e for e in events if e[0] <= 20] + [(29, "say Hey Lamp, go to sleep."), (125, "end")]
    if gone:
        events.append((gone_s, f"restart {gone} {back_s or 250}"))
    asked = lambda words, says, **more: {"role": "user", "when": words, "first_ms": 400, "say": says, **more}
    turns = [{"when": 'What is due: a timer: "tea"', "holds": ["Your tea timer is done"], "again": True, "first_ms": 200, "say": "yes"},
             {"when": "Heard of the lamp's words", "again": True, "first_ms": 200, "say": "no"},
             {"first": CANT_WAIT, "again": True, "first_ms": 200, "say": "no"}, {"first": GOES_ON, "again": True, "first_ms": 200, "say": "no"},
             {"when": DUE_ALONE, "again": True, "first_ms": 400, "say": "Your tea timer is done."},
             {"when": "wonder what that noise was", "again": True, "first_ms": 400, "say": "What was that noise?"},
             # Only of a look that brought its picture ("taken": when): a light that was refused ends in a tool's word too (Rooms 16, 27 Dec 2026).
             {"role": "tool", "when": '"taken"', "again": True, "first_ms": 1500, "say": "A red cup, right there."},
             asked("go to sleep", "Good night.", calls=[{"name": "go_to_sleep", "arguments": {}}]),
             asked("who are you", "I'm your lamp."),
             asked("a timer of sixty seconds", "Okay, the tea.", calls=[{"name": "set_timer", "arguments": {"text": "tea", "seconds": 60}}]),
             asked("the capital of Peru", "Lima."), asked("make your light blue", "My light, as you like it.", calls=[{"name": "light", "arguments": {"to": "blue"}}]),
             {"role": "user", "when": "what do you see", "first_ms": 400, "calls": [{"name": "see", "arguments": {"say": "Let me look."}}]},
             asked("are you there", "Yes, I'm here."), {"again": True, "first_ms": 300, "say": "Okay."}]
    calm = ("seeing: somebody at the desk\nlistening: nothing\nthe people: one\nthe mood: calm\nawareness: nothing new\nthought: nothing\n"
            "habits: nothing\naction selection: nothing\nlearning: nothing\nactions:")
    need = lambda name, words, said, at_s: {"need": name, "words": words, "said": said, "at_s": at_s, "gone": gone, "back_s": back_s, "gone_after_s": gone_s - 20, "asleep": sleeps}
    cases = [need("before", "who are you", "i'm your lamp", 12), need("question", "the capital of peru", "lima", 42), need("light", "make your light blue", "my light", 52),
             need("sight", "what do you see", "a red cup", 64), need("timer", "a timer of sixty seconds", "timer is done", 80), need("remark", "", "what was that noise", 100),
             need("after", "are you there", "yes, i'm here", 125)]
    if sleeps:
        cases = [case for case in cases if case["need"] in ("before", "timer")]
    return events, turns, cases, None, [{"when": ": sudden_sound", "first_ms": 300, "every_ms": 5, "say": calm + "\n- talk: wonder what that noise was"},
                                        {"again": True, "first_ms": 300, "every_ms": 5, "say": calm + " nothing"}]


# The skills a lamp is to have (28 Dec), each with how it comes: picked by the thinking for what he says to himself, or asked of the talk, and then what
# the talk calls for it. By the number, so 21 numbers are one round. Each line a second and a third time, in other words.
PICKED, ASKED = "picked", "asked"
OF_WORK = "This is the answer of the work."
EVERY = {
    "calendar": (ASKED, ("what is in my calendar today?", "when is the dentist?", "is there anything on tomorrow?"), "start_skill", {"skill": "calendar", "task": "today"}),
    "mail": (ASKED, ("did anybody write to me?", "is there new mail?", "did the landlord answer?"), "start_skill", {"skill": "mail", "task": "new mail"}),
    "morning-agenda": (PICKED, ("so, let us begin the day", "right, then, a new day", "well, off to work"), None, None),
    "tomorrows-plan": (PICKED, ("that is it for today", "enough for one day", "so, done for today"), None, None),
    "look-for-things": (ASKED, ("can you find my keys?", "do you see my glasses?", "where is my pen?"), "start_skill", {"skill": "look-for-things", "task": "find it"}),
    "desk-tutor": (ASKED, ("can you check my sums?", "is this line right?", "look over my homework, please"), "check_my_work", {}),
    "faq": (ASKED, ("what can you do?", "how do I link my mail?", "who made you?"), "lamp_help", {"topic": "abilities"}),
    "ask-grok": (ASKED, ("ask Grok what is new", "what does Grok say of the match?", "ask Grok about the storm"), "ask_grok", {}),
    "stand-up": (PICKED, ("I have not got up all morning", "still in this chair", "I am sitting here for hours"), None, None),
    "posture": (PICKED, ("I have to get closer to read this", "my neck is all bent", "I am hanging over this desk"), None, None),
    "rest-your-eyes": (PICKED, ("my eyes burn", "it all goes blurry", "my eyes are so tired"), None, None),
    "sip-of-water": (PICKED, ("my throat is dry", "I have not drunk a thing", "I am parched"), None, None),
    "meal-check": (PICKED, ("oh, I forgot lunch", "my stomach growls", "I did not eat yet"), None, None),
    "wind-down": (PICKED, ("this is the last one for tonight", "one more and then bed", "it got late again"), None, None),
    "light-scenes": (ASKED, ("reading light, please", "give me light to read by", "I want to read now"), "light_scene", {"scene": "reading"}),
    "point-light": (ASKED, ("light up my book", "shine at this page", "point your light at the cup"), "point_light", {"toward": "ahead"}),
    "guard-mode": (ASKED, ("keep an eye on my desk while I'm out", "keep watch while I'm away", "watch my desk, please"), "keep_watch", {"turn": "on"}),
    "who-was-here": (ASKED, ("was anybody here?", "who came by?", "did someone sit here?"), "who_was_here", {}),
    "smoky-air": (PICKED, (), None, None),
    "stuffy-air": (PICKED, ("it is close in here", "I can hardly breathe in here", "there is no air in here"), None, None),
    "act-it-out": (ASKED, ("be a waiter for me", "play a cat waking up", "do a storm at sea"), "start_skill", {"skill": "act-it-out", "task": "a waiter"}),
}
NOT_TODAY, AGAIN_AFTER_ALL = "not today, thanks", "you can do that again after all"


def every_skill(number):
    """One skill, by the number: it comes and does what it does, he says "not today, thanks", and its next moment comes; then "you can do that again", and
    one more. A question of nothing first. What the talk and the thinking are really asked in it is what `brain-counts/every-skill/` puts to a model."""
    skill = list(EVERY)[(number - 1) % len(EVERY)]
    how, cues, call, given = EVERY[skill]
    events, turns, thoughts = [(1, f"air {CLEAN}"), (3, "camera open"), (4, "arrive"), (7, "sit"), (9, "look away"), (12, "say Hey Lamp, what day is it?")], [], []
    with open(os.path.join(SKILLS, skill, "skill.toml"), "rb") as page:
        steps = tomllib.load(page).get("do", [])
    step = next((step for step in steps if "say" in step or "read" in step), {})
    said = step.get("say") or ""
    note, kind = (said.get("note") or said.get("text", "") if isinstance(said, dict) else said)[:60], step.get("on")
    # What its file promises to be seen, of the steps that are for this: a gesture, and a light that isn't the lamp's own warm one.
    choice = given and given.get("scene")
    its = [step for step in steps if step.get("on") == kind and (choice in step["if_choice"] if "if_choice" in step else True)]
    parts = [f"body act.{step['body']['gesture']} did" for step in its if "gesture" in step.get("body", {})]
    parts += [f"light light.{step['light']['colour']} did" for step in its if step.get("light", {}).get("colour") not in (None, "warm")]
    if skill == "stuffy-air":
        # Offered only while the sensor says so.
        events.append((20, f"air {AIR_TURNS['stuffy'][0]}"))
    now, times = 32.0, []
    if not cues:
        # Its own trigger, a sharp rise that is over within the minute; a second one would have to wait for half an hour.
        events += [(now + 5 * k, f"air co2_ppm=700 pm2_5={8 + 60 * k}") for k in range(1, 7)] + [(now + 75, f"air {CLEAN}")]
        times, now = [now], now + 84
    for k, words in enumerate(cues):
        times.append(now)
        if how == PICKED:
            events += [(now, f"talk {at(now + 2.5)}"), (now + 2, f"say {words}")]
            thoughts.append({"first": "these are your skills, each with what it is for", "when": f'{TO_SOMEBODY_ELSE}: "{words}"', "whole": True,
                             "first_ms": 400, "say": f"{skill}: they said that {words}"})
            if kind:
                thoughts.append({"first": f"You are about to use one of your skills, {skill}", "whole": True, "first_ms": 400, "say": kind})
        else:
            events.append((now + 2, f"say Hey Lamp, {words}"))
            turns.append({"role": "user", "when": words, "first_ms": 400, "calls": [{"name": call, "arguments": given}]})
        now += 34
        if k < 2:
            events += [(now, f"talk {at(now + 2)}"), (now, f"say Hey Lamp, {(NOT_TODAY, AGAIN_AFTER_ALL)[k]}")]
            now += 16
    for words, to in ((NOT_TODAY, "off_until_tomorrow"), (AGAIN_AFTER_ALL, "on")):
        turns.append({"role": "user", "when": words, "first_ms": 400, "calls": [{"name": "turn_skills", "arguments": {"skills": [skill], "to": to}}]})
    if not cues:
        events += [(now, f"say Hey Lamp, {NOT_TODAY}")]
        now += 16
    turns.append({"when": OF_WORK, "again": True, "first_ms": 400, "say": f"This is what came of {skill.replace('-', ' ')}."})
    if note:
        # Another line each time: one it has said already it would keep to itself.
        turns += [{"when": note, "first_ms": 400, "say": line} for line in (f"This is the line of {skill.replace('-', ' ')}.", "And this is another.", "Here is a third.")]
    events.append((now, "end"))
    calm = ("seeing: someone at the desk\nlistening: nothing\nthe people: one\nthe mood: calm\nawareness: nothing new\nthought: nothing\n"
            "habits: nothing\naction selection: nothing\nlearning: nothing\nactions: nothing")
    cases = [{"skill": skill, "how": how, "cues": list(cues), "at_s": times, "call": call, "note": note, "kind": kind, "parts": parts}]
    return events, ASKED_FIRST + turns + [{"again": True, "first_ms": 300, "say": "Okay."}], cases, None, thoughts + [
        {"again": True, "first": "these are your skills, each with what it is for", "first_ms": 300, "say": "none"},
        {"again": True, "first_ms": 300, "every_ms": 5, "say": calm}]


KINDS = {"every-skill": every_skill, "airs": airs, "world-gap": world_gap, "one-gone": one_gone, "room": room, "skill-lines": skill_lines, "promises": promises, "timers-whole": timers_whole, "timers-prompt": timers_prompt, "asleep": asleep, "timers-restarted": timers_restarted, "forgets-restarted": forgets_restarted, "forgets-nothing": forgets_nothing, "gate": gate, "timers": timers, "stories": stories, "timers-steps": timers_steps, "reminders": reminders, "mutes": mutes, "updates": updates, "settings": settings, "settings-more": settings_more, "wishes": wishes, "new-lamp": new_lamp, "forgets": forgets, "arrivals": arrivals,
         "forgets-more": forgets_more, "company": company, "stops": stops, "beside": beside, "unnamed": unnamed, "touches": touches, "slides": slides, "returns": returns, "skills": skills, "moments": moments}


def make(kind, seed, folder):
    # Some have a page of yesterday's too, some the thinking's own script, or one for the model that says whom a line was for.
    # Asleep there are five things to see, one after another by the number: none is left to luck.
    # Of the timers, whole, twenty.
    draw = int(seed) if kind in ("every-skill", "timers-whole", "timers-prompt", "promises", "one-gone", "world-gap") else ASLEEP[(int(seed) - 1) % len(ASLEEP)] if kind == "asleep" else random.Random(f"{kind}-{seed}")
    if kind == "skills":
        draw.number = int(seed)
    events, turns, cases, yesterday, thoughts, asked = (*KINDS[kind](draw), None, None, None)[:6]
    # What is due is told by itself, or with whatever else waits: asked in other words then (`mind::owed`), answered alike.
    turns = [each for turn in turns for each in (
        [turn, dict(turn, when=DUE_TOGETHER)] if turn.get("when") == DUE_ALONE else [turn])]
    events.sort(key=lambda event: event[0])
    with open(os.path.join(folder, "made.scene"), "w") as out:
        out.write(f"# Made by made-scene.py: {kind}, number {seed}.\n" + "".join(f"{at(when)} {what}\n" for when, what in events))
    with open(os.path.join(folder, "made.model.json"), "w") as out:
        json.dump({"model": "lamp-mind", "turns": turns}, out, indent=1)
    if thoughts:
        with open(os.path.join(folder, "made.thought.json"), "w") as out:
            json.dump({"model": "lamp-stream", "turns": thoughts}, out, indent=1)
    if asked:
        with open(os.path.join(folder, "made.asked.json"), "w") as out:
            json.dump({"model": "lamp-asked", "turns": asked}, out, indent=1)
    with open(os.path.join(folder, "cases.json"), "w") as out:
        json.dump({"kind": kind, "seed": seed, "cases": cases}, out, indent=1)
    if yesterday:
        with open(os.path.join(folder, "yesterday.txt"), "w") as out:
            out.write(yesterday)


if __name__ == "__main__":
    if len(sys.argv) != 4 or sys.argv[1] not in KINDS:
        sys.exit("usage: made-scene.py " + "|".join(KINDS) + " SEED FOLDER")
    make(sys.argv[1], sys.argv[2], sys.argv[3])
