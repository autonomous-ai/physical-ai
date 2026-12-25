#!/usr/bin/env python3
"""Scenes made from a number, for a count: made-scene.py KIND SEED FOLDER

One scene played a hundred times is one test a hundred times. Here each number gives another scene of its KIND, the same one each time for
the same number: what is asked, when, and in which order. It writes in FOLDER `made.scene`, the talk's script `made.model.json`, for some
the thinking's `made.thought.json`, and `cases.json`, what check.py counts, one line for each (`CASE ok` or `CASE bad`)."""

import json
import os
import random
import sys
import time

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
    asks += [(f"make the reminder to {moved[0]} {clock(when[moved[0]])}.", "move_reminder", {"text": moved[0], "time": clock(when[moved[0]])}),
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


# The programs that hold what the lamp knows and says: killed at once, as by a fault that takes the brain with it.
BRAIN = ("pai-mind", "pai-thought", "pai-memory", "pai-world")


def timers_restarted(draw):
    """Six timers, and twice the schedule and the mind are killed and started again: once while all of them run, once just as one falls due."""
    things = draw.sample(THINGS, 6)
    events, turns, cases, now = [(4, "arrive"), (7, "sit")], [], [], 14.0
    for thing in things:
        seconds = draw.choice((50, 60))
        events.append((now, f"say Hey Lamp, set a timer of {WORDS[seconds]} seconds for the {thing}."))
        turns.append({"when": f"seconds for the {thing}", "first_ms": 400, "say": f"Okay, the {thing}.",
                      "calls": [{"name": "set_timer", "arguments": {"text": thing, "seconds": seconds}}]})
        cases.append({"timer": thing, "seconds": seconds, "set_s": now, "off": False, "restarted": {"schedule/next": 2, "mind/decision": 2}})
        now += draw.choice((7, 8))
    due = sorted(case["set_s"] + case["seconds"] for case in cases)
    for when in (now + 1, draw.choice(due[2:]) + draw.choice((-1, 0, 1))):
        events += [(when, f"restart {program}") for program in ("pai-schedule", "pai-mind")]
    events.append((due[-1] + 25, "end"))
    had = [{"when": f'What is due: a timer: "{thing}"', "holds": [f"Your {thing} timer is done"], "again": True, "first_ms": 200, "say": "yes"}
           for thing in things]
    turns.append({"when": "you to tell them is due now", "again": True, "first_ms": 400, "each": [
        {"when": f'"text":"{thing}"', "say": f"Your {thing} timer is done."} for thing in things]})
    return events, had + [{"when": "Heard of the lamp's words", "again": True, "first_ms": 200, "say": "no"}] + turns + [
        {"again": True, "first_ms": 300, "say": "Okay."}], cases


def forgets_restarted(draw):
    """The seven kinds of forgets, and then the brain is killed and started again before it is asked what it still has."""
    events, turns, cases, page = forgets_more(draw)
    (asked, question), (end, _) = events[-2:]
    events[-2:] = [(asked, f"restart {program}") for program in BRAIN] + [(asked + 12, question), (end + 14, "end")]
    return events, turns, [{**case, "restarted": {"mind/decision": 1, "thought/step": 1, "memory/today": 1, "world/state": 1}} for case in cases], page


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


# The same model scripts in both builds and all five situations. The stand-in
# can only follow up on a topic in its newest input. It never reads the seed,
# which kind of visit this is, or the interval, and never supplies a name.
FOLLOW_UP = (
    ("driving test", "How is the driving test going?"),
    ("sister has her baby", "How is your sister and the baby?"),
    ("baking bread", "How did your bread turn out?"),
    ("knee hurts", "How is your knee feeling?"),
    ("talk with my boss", "How did the talk with your boss go?"),
    ("new flat", "How is the move going?"),
    ("cat has been hiding", "Has your cat come out yet?"),
    ("piano lessons", "How are piano lessons going?"),
    ("friend from Porto", "How is your friend from Porto?"),
    ("book about whales", "How is that book about whales?"),
)


def revisit(seed):
    """One new desk per play. Simulate an empty room on both sides of the
    absence, so the first departure really registers before the return."""
    group, index = divmod(int(seed) - 1, 5)
    kind = ("hour", "morning", "week", "two", "stranger")[index]
    topic = group % len(NEWS)
    heard, initial = NEWS[topic]
    pos = ("left", "right")[group // len(NEWS) % 2]
    end = 10 + (group % 3)
    leave = end + 11
    gone = {"hour": 3600, "morning": 15 * 3600, "week": 7 * 86400 + 3600,
            "two": 3600, "stranger": 3600}[kind] + 60 * group
    back = leave + gone
    events = [(3, "arrive"), (3, f"known {ANA}"), (end - 2, f"speak {at(end)} Hey Lamp, {heard}."),
              (leave, "leave"), (leave + 1, "known nobody"), (leave + 2, f"pass {leave + 24}"),
              (leave + 27, f"pass {back - 4}"), (back, "face new"),
              (back, "known nobody" if kind == "stranger" else f"known {ANA}"),
              (back, f"arrive {pos} there")]
    if kind == "two":
        events.append((back, "another arrives"))
    events.append((back + 14, "end"))
    turns, thoughts = [], []
    for (fact, answer), (key, question) in zip(NEWS, FOLLOW_UP):
        assert key.lower() in fact.lower()
        turns.append({"when": fact, "first_ms": 350, "every_ms": 15, "say": answer})
        turns.append({"when": f"ask about {key}", "first_ms": 350, "every_ms": 15,
                      "say": f"Welcome back! {question}"})
        # The first visit is at 18:00. The second is at 19:xx or the next
        # morning. The model has no indication of which outcome is expected.
        for hour in ("19", "09"):
            for count in (1, 2):
                thoughts.append({"when": key, "holds": [f"It is {hour}:", f'"people_in_view":{count}'],
                                 "first_ms": 600, "every_ms": 5,
                                 "say": f"thought: the visitor is back\nactions:\n- talk: welcome them back and ask about {key}"})
    turns.append({"again": True, "first_ms": 300, "say": "Hello."})
    thoughts.append({"again": True, "first_ms": 600, "every_ms": 5, "say": "thought: a quiet desk\nactions: nothing"})
    case = dict(kind=kind, fact=heard, initial=initial, question=FOLLOW_UP[topic][1], key=FOLLOW_UP[topic][0],
                side=pos, away=gone, back=back, leave=leave)
    return events, turns, [case], None, thoughts


KINDS = {"revisit": revisit, "timers-restarted": timers_restarted, "forgets-restarted": forgets_restarted, "gate": gate, "timers": timers, "reminders": reminders, "mutes": mutes, "settings": settings, "new-lamp": new_lamp, "forgets": forgets, "arrivals": arrivals,
         "forgets-more": forgets_more, "stops": stops, "returns": returns}


def make(kind, seed, folder):
    # Some have a page of yesterday's too, some the thinking's own script.
    events, turns, cases, yesterday, thoughts = (*KINDS[kind](seed if kind == "revisit" else random.Random(f"{kind}-{seed}")), None, None)[:5]
    events.sort(key=lambda event: event[0])
    with open(os.path.join(folder, "made.scene"), "w") as out:
        out.write(f"# Made by made-scene.py: {kind}, number {seed}.\n" + "".join(f"{at(when)} {what}\n" for when, what in events))
    with open(os.path.join(folder, "made.model.json"), "w") as out:
        json.dump({"model": "lamp-mind", "turns": turns}, out, indent=1)
    if thoughts:
        with open(os.path.join(folder, "made.thought.json"), "w") as out:
            json.dump({"model": "lamp-stream", "turns": thoughts}, out, indent=1)
    with open(os.path.join(folder, "cases.json"), "w") as out:
        json.dump({"kind": kind, "seed": seed, "cases": cases}, out, indent=1)
    if yesterday:
        with open(os.path.join(folder, "yesterday.txt"), "w") as out:
            out.write(yesterday)


if __name__ == "__main__":
    if len(sys.argv) != 4 or sys.argv[1] not in KINDS:
        sys.exit("usage: made-scene.py " + "|".join(KINDS) + " SEED FOLDER")
    make(sys.argv[1], sys.argv[2], sys.argv[3])
