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


def half_hour(number):
    """A continuous 30 minutes. No clock jumps or resets between events.
    Times of arrivals, interruptions and desk jobs vary independently."""
    draw = random.Random(f"desk-{number}")
    side, other = ("left", "right") if number % 2 else ("right", "left")
    thing = ("tea", "bread", "soup", "pasta", "rice", "eggs", "coffee", "laundry", "cake", "potatoes")[number - 1]
    arrival = draw.randrange(8, 47)
    call = arrival + draw.randrange(7, 20)
    question = call + draw.randrange(15, 54)
    dance = draw.randrange(155, 325)
    stop = dance + draw.choice((5, 6, 7, 8))
    stop_word = "Hey Lamp, stop." if number % 2 else "stop"
    timer = draw.randrange(520, 759)
    seconds = (120, 180, 240, 300)[number % 4]
    story = timer + seconds - draw.choice((3, 4, 6, 8))
    second = draw.randrange(1080, 1180)
    chat = second + draw.randrange(24, 50)
    leave = draw.randrange(1390, 1480)
    back = draw.randrange(1620, 1751)
    # The tasks stand-in takes 150 seconds. The result, unlike the other
    # events, has no cue in the scene. It must come from the work itself.
    timing = (number - 1) % 5
    if timing == 0:
        second = story + 5
    elif timing == 1:
        second = dance + 2
    elif timing == 2:
        second = timer - 14
    elif timing == 3:
        second = story - 25
    # Alternately finish beside an answer, in a conversation, in an empty
    # room, at the return or when the lamp has the floor to itself.
    job = (story - 144, chat - 143, leave - 65, back - 159, 366)[timing]
    if timing == 3:
        job = min(job, leave - 25)
        back = job + 154
    a,b = draw.choice((
        ("Are you bringing the blue folder, Sam?", "I will bring the spare copies too."),
        ("Sam, are we still meeting outside?", "I can wait by the door."),
        ("Did you see the new budget, Sam?", "Let's talk about the travel part."),
        ("Sam, where did you put the keys?", "Thanks, I have them now."),
    ))
    # Setup rehearsal only. Not a counted half hour.
    arrival, call, question, dance, stop, timer, seconds = 5, 14, 24, 37, 44, 55, 60
    job, story, second, chat, leave, back = 70, 110, 119, 150, 181, 205
    guests = [(chat-3, "look away"), (chat, f"speak {at(chat+3)} {a}"),
              (chat+4, f"talk {at(chat+10)}"), (chat+11, f"speak {at(chat+14)} {b}"), (chat+18, "look back")]
    events = [(arrival, f"known {ANA}"), (arrival, f"arrive {side} there"), (arrival+3, "sit"),
              (call-2, f"speak {at(call)} Hey Lamp, are you there?"),
              (question-3, f"speak {at(question)} Hey Lamp, how many minutes in a day?"),
              (dance-2, f"speak {at(dance)} Hey Lamp, do the 529 dance."),
              (stop, f"say {stop_word}"),
              (timer-3, f"speak {at(timer)} Hey Lamp, set a timer of {seconds//60} minutes for the {thing}."),
              (story-3, f"speak {at(story)} Hey Lamp, tell me a story about a lighthouse."),
              (second, "another arrives"), *guests,
              (job-4, f"speak {at(job)} Hey Lamp, ask the agent to tidy my notes."),
              (leave-2, "another leaves"), (leave-1, "stand"), (leave, "leave"),
              (leave+1, "known nobody"), (back, "face new"), (back, f"known {ANA}"),
              (back, f"arrive {other} there"), (225, "end")]
    # All responses depend on what the lamp asks, never on the event clock.
    story_text = ("On a little island a lighthouse keeper found a lost gull. She gave it water, dried its wings, "
                  "and left the window open. For three days the bird stayed beside the lantern as the fog rolled in. "
                  "On the fourth morning it took off over the sea. Every spring after that, the keeper found a small "
                  "white feather on the sill and knew that her friend had come home.")
    def reply(key, words, **kw):
        return dict(when=key, first_ms=350, every_ms=12, again=True, say=words, **kw)
    turns = [
        reply(f'What is due: a timer: "{thing}"', "yes", holds=[f"Your {thing} timer is done"]),
        reply("Heard of the lamp's words", "no"),
        reply("you to tell them is due now", f"Your {thing} timer is done."),
        reply("has a word for them", "Your notes are tidy."),
        {"role":"tool", "first_ms":300, "again":True, "say":"My agent is working on the notes."},
        reply("are you there", "I'm here."),
        reply("minutes in a day", "There are fourteen hundred and forty minutes in a day."),
        reply("529 dance", "[dance_529] Here I go."),
        reply("minutes for the", f"Okay, the {thing} timer is set.", calls=[{"name":"set_timer", "arguments":{"text":thing, "seconds":seconds}}]),
        reply("story about a lighthouse", story_text),
        {"when":"tidy my notes", "first_ms":350, "calls":[{"name":"start_agent_task", "arguments":{"task":"tidy my notes"}}]},
        reply("welcome them back", "Welcome back."),
        {"again":True, "first_ms":350, "say":"Okay."}]
    thoughts = [{"when":"you had not seen them for", "holds":['"people_in_view":1'], "first_ms":600,
                 "every_ms":5, "say":"thought: the visitor is back\nactions:\n- talk: welcome them back"},
                {"again":True, "first_ms":800, "every_ms":5, "say":"thought: a quiet desk\nactions: nothing"}]
    case = dict(side=side, thing=thing, arrival=arrival, call=call, question=question, dance=dance,
                stop=stop, timer=timer, seconds=seconds, story=story, second=second, chat=chat,
                job=job, leave=leave, back=back, timing=timing)
    return events, turns, [case], None, thoughts


KINDS = {"half-hour": half_hour, "timers-restarted": timers_restarted, "forgets-restarted": forgets_restarted, "forgets-nothing": forgets_nothing, "gate": gate, "timers": timers, "timers-steps": timers_steps, "reminders": reminders, "mutes": mutes, "settings": settings, "settings-more": settings_more, "wishes": wishes, "new-lamp": new_lamp, "forgets": forgets, "arrivals": arrivals,
         "forgets-more": forgets_more, "stops": stops, "returns": returns}


def make(kind, seed, folder):
    # Some have a page of yesterday's too, some the thinking's own script.
    events, turns, cases, yesterday, thoughts = (*KINDS[kind](int(seed) if kind == "half-hour" else random.Random(f"{kind}-{seed}")), None, None)[:5]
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
