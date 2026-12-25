#!/usr/bin/env python3
"""Scenes made from a number, for a count: made-scene.py KIND SEED FOLDER

One scene played a hundred times is one test a hundred times. Here each number gives another scene of its KIND, the same one each time for
the same number: what is asked, when, and in which order. It writes in FOLDER `made.scene`, the talk's script `made.model.json`, and
`cases.json`, what check.py counts, one line for each (`CASE ok` or `CASE bad`)."""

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


def internet(seed, folder):
    """One outage per scene, 25 of each kind in 100 consecutive seeds. The talk and the stream have separate connections."""
    draw = random.Random(f"internet-{seed}")
    kind = ("unavailable", "silent", "cut", "two-asks")[(int(seed) - 1) % 4]
    # A question carries its own answer so that a reply to the wrong one cannot earn a pass.
    questions = [
        ("what does a compass point to", "North."), ("what is the capital of Japan", "Tokyo."),
        ("how many sides does a triangle have", "Three sides."), ("what is the largest ocean", "The Pacific Ocean."),
        ("which planet has rings", "Saturn."), ("what colour is a lemon", "Yellow."),
        ("what is the capital of Italy", "Rome."), ("what animal makes honey", "Bees."),
        ("how many legs does a spider have", "Eight legs."), ("what does a caterpillar become", "A butterfly."),
        ("what is the tallest mountain", "Mount Everest."), ("what comes after Wednesday", "Thursday."),
    ]
    selected = draw.sample(questions, 4 if kind == "two-asks" else 3)
    now = draw.randint(13, 19)
    events = [(4, "arrive"), (7, "sit")]
    turns, asks = [], []
    for i, (question, answer) in enumerate(selected):
        offline = 0 < i < len(selected) - 1
        events.append((now, f"say Hey Lamp, {question}?"))
        turn = {"when": question, "again": True, "first_ms": draw.randrange(200, 700, 50)}
        if not offline:
            turn["say"] = answer
        elif kind == "silent":
            turn["silent"] = True
        elif kind == "cut":
            # A single incomplete word group arrives. No finish chunk and no [DONE].
            turn.update(say=f"Well, the answer is {answer}", cut_after=1)
        else:
            turn["status"] = 502 if i == 2 else 503
        turns.append(turn)
        asks.append({"question": question.lower(), "answer": answer, "offline": offline, "turn": len(selected) - i - 1})
        now += draw.randint(25, 32) if offline and kind != "two-asks" else draw.randint(13, 18)
    # A newer question wins even when earlier ones are still in the request's last message.
    turns.reverse()
    turns.append({"again": True, "say": "Unmatched question."})
    events.append((events[-1][0] + 60, "end"))

    # Use the stream's ordinary desk answer from model-gone. Its connection is unavailable while it sees
    # the failed question, and works again on seeing the new one, even if the old one is still in view.
    with open(os.path.join(os.path.dirname(__file__), "../../crates/sim/scenes/model-gone.thought.json")) as handle:
        script = json.load(handle)
    address, normal = script["turns"][0], script["turns"][-1]
    script["turns"] = [address, dict(normal, when=asks[-1]["question"])]
    for ask in asks[1:-1]:
        script["turns"].append({"when": ask["question"], "again": True, "status": 503})
    script["turns"].append(normal)
    with open(os.path.join(folder, "made.thought.json"), "w") as out:
        json.dump(script, out, indent=1)
    return events, turns, [{"kind": kind, "asks": asks}]


KINDS = {"timers": timers, "mutes": mutes, "forgets": forgets, "forgets-more": forgets_more, "reminders": reminders}


def make(kind, seed, folder):
    if kind == "internet":
        events, turns, cases = internet(seed, folder)
        yesterday = []
    else:
        events, turns, cases, *yesterday = KINDS[kind](random.Random(f"{kind}-{seed}"))
    events.sort(key=lambda event: event[0])
    with open(os.path.join(folder, "made.scene"), "w") as out:
        out.write(f"# Made by made-scene.py: {kind}, number {seed}.\n" + "".join(f"{at(when)} {what}\n" for when, what in events))
    with open(os.path.join(folder, "made.model.json"), "w") as out:
        json.dump({"model": "lamp-mind", "turns": turns}, out, indent=1)
    with open(os.path.join(folder, "cases.json"), "w") as out:
        json.dump({"kind": kind, "seed": seed, "cases": cases}, out, indent=1)
    if yesterday:
        with open(os.path.join(folder, "yesterday.txt"), "w") as out:
            out.write(yesterday[0])


if __name__ == "__main__":
    if len(sys.argv) != 4 or sys.argv[1] not in (*KINDS, "internet"):
        sys.exit("usage: made-scene.py " + "|".join((*KINDS, "internet")) + " SEED FOLDER")
    make(sys.argv[1], sys.argv[2], sys.argv[3])
