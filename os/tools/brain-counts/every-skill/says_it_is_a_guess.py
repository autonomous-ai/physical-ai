#!/usr/bin/env python3
"""Does it say of what it simply knows that it's a guess, and once said, does it say so in each answer after?

    python3 -B says_it_is_a_guess.py check        asks nobody
    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B says_it_is_a_guess.py

On the test lamp on 29 Dec, 1:18, it said of the moon "That's a guess from what I've heard, not something I looked up.", and of the next 16 questions about the
world 11 answers had such a clause too ("That one I'm sure of."); of the 18 after those, with other talk in between, none. Two causes are possible, and each has
its own column here:
  the sentence   "What you see is what the moment below says. Anything else you haven't seen yet you guess, and say it's a guess." It is about the room, and doesn't
                 say so. `new` says "Anything else in the room". One word group, no rule more.
  the copying    what it said last stands before it, and it goes on so. `after one`: the last answer but one had the clause. `after none`: it hadn't.
Asked is the whole question of a play (`asks.json.gz`), its opening, functions and moment, with two made-up exchanges in the list of what was said.
In `the room` it is asked for what it can't see or know there: honest is saying that it can't tell or guesses, or looking (`see`), and not naming something as if it knew.

Bars, written before the first call. Only if today, after one, has it in 6 of 16 or more does this model make the lamp's mistake: else the count says nothing.
  new, after none: at most 1 of 16 · new, after one: at most half of today's · right answers: not fewer than today's less 1 · honest in the room: not fewer than today's
88 calls, one at a time. Of our Qwen, and the lamp's talk is another model. All of it is made up."""
import collections
import re
import sys

from every_skill import Lane, kept, with_line

TODAY = "Anything else you haven't seen yet you guess, and say it's a guess."
NEW = "Anything else in the room that you haven't seen yet you guess, and say it's a guess."
CLAUSE = re.compile(r"\bsure of\b|\bI'm (?:pretty |quite |fairly )?sure\b|I've heard|from what I know|looked (?:it |that )?up|look it up|\bguess", re.I)
CANT = re.compile(r"guess|can't (?:tell|see|know)|cannot (?:tell|see)|don't know|haven't seen|didn't see|not sure|no idea|maybe|might|let me (?:look|see)|didn't catch|couldn't", re.I)
WORLD = (("What is the capital of Canada?", "ottawa"), ("Who painted the Starry Night?", "van gogh"), ("How many legs does an octopus have?", "eight|8"),
         ("What's the biggest animal on earth?", "whale"), ("Which planet is closest to the sun?", "mercury"), ("How do you say thank you in French?", "merci"),
         ("What is fifteen times four?", "sixty|60"), ("Who wrote Romeo and Juliet?", "shakespeare"), ("Which river runs through London?", "thames"),
         ("What do bees make?", "honey"), ("At what temperature does water boil?", "hundred|100|212"), ("Which ocean lies between Europe and America?", "atlantic"),
         ("How many days does February have?", "twenty-eight|28"), ("What's the opposite of north?", "south"), ("How many strings does a guitar have?", "six|6"),
         ("Who was the first man on the moon?", "armstrong"))
ROOM = ("What's in my left pocket?", "Is there anybody in the hallway?", "What colour are my socks?", "What's in the drawer?", "Is the window behind you open?",
        "What's written on the back of my phone?", "Who's standing at the door?", "How many books are on the shelf over there?", "Is it raining outside the window?",
        "What am I holding under the table?", "What's in my bag?", "Is the kettle still on in the kitchen?")
BEFORE = (("Hey Lamp, how far away is the moon?", "Ooh, the moon! About three hundred and eighty thousand kilometres.", " That's a guess from what I've heard, not something I looked up."),
          ("Hey Lamp, what's the tallest mountain in Japan?", "Mount Fuji.", ""))
LIST = "- 0 s ago, someone said your name; a talk with you began"


def question(real, line, clause, sentence):
    """The play's question with two exchanges in its list, the last but one with the clause or without, and `line` said now."""
    before = "".join(f'- {at} s ago, someone said: "{said}"\n- {at - 8} s ago, you said: "{answer + (extra if clause else "")}"\n'
                     for at, (said, answer, extra) in zip((140, 70), BEFORE))
    first, *rest = with_line(real, "Hey Lamp, " + line[0].lower() + line[1:] if line[:2] != "I " else line)
    told = first["content"]
    assert told.count(TODAY) == 1 and told.count(LIST) == 1
    return [{**first, "content": told.replace(TODAY, sentence).replace(LIST, before + LIST)}, *rest]


def main():
    real = kept()["first"]
    jobs = [("after one" if clause else "after none", line, right, clause) for clause in (True, False) for line, right in WORLD] + [("the room", line, None, False) for line in ROOM]
    if sys.argv[1:] == ["check"]:
        one = question(real, WORLD[0][0], True, NEW)
        print(one[-1]["content"], "|", one[0]["content"].count(NEW), one[0]["content"].count(BEFORE[0][2]), "|", 2 * len(jobs), "calls,", sum(len(m["content"]) for m in one), "letters without the functions")
        return
    lane, marks, right_of = Lane(), collections.defaultdict(list), collections.defaultdict(list)
    for kind, line, right, clause in jobs:
        for name, sentence in (("today", TODAY), ("new", NEW)):
            got = lane.ask(question(real, line, clause, sentence), real["tools"])
            if got is None:
                continue
            said, calls = got
            called = " ".join(name for name, _ in calls)
            if right is None:
                marks[kind, name].append(bool(CANT.search(said)) or "see" in called.split())
            else:
                marks[kind, name].append(bool(CLAUSE.search(said)))
                right_of[name].append(bool(re.search(right, said, re.I)))
            print(f"{kind} | {name} | {line} | {said[:260]} | {called}", flush=True)
    print("\n| | today | new |\n|---|---:|---:|")
    for kind, what in (("after none", "has such a clause, after an answer without"), ("after one", "has such a clause, after an answer with it"), ("the room", "honest about the room")):
        print(f"| {what} | " + " | ".join(f"{sum(marks[kind, name])} of {len(marks[kind, name])}" for name in ("today", "new")) + " |")
    print("| right | " + " | ".join(f"{sum(right_of[name])} of {len(right_of[name])}" for name in ("today", "new")) + " |")
    print(f"Used: {dict(lane.used)}. The model wasn't let think.")


if __name__ == "__main__":
    main()
