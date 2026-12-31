#!/usr/bin/env python3
"""A question ended at a pause, and its rest came as a line of its own. Do the words alone show that it is the rest? Rows 2 and 6 of #13080.

    goes_on.py dry | goes_on.py | goes_on.py joined       68 lines, asked twice each, one short word at a time

"Who was the first person … to walk on the moon?" (the lamp, 29 Dec): nobody could tell by the voice whose the second line was, as it was too short for a number. So the answer to the half stayed, was said
once the whole had been heard ("Hm, the first one what?"), and the real one came 7.6 s after the question. By contract 0.506 such an answer stays, because a neighbour's words once took answers along that
somebody was owed. How soon the second line comes doesn't tell the two apart: a neighbour starts as soon.

`rest`       the second line is the rest of the first: it should say yes
`neighbour`  somebody else speaks right behind a whole question, to the lamp or to each other: no. Some begin as a rest would, with "to", "in", "and", "with"
`their own`  the same person adds a second request: either is fine, and it is only told

Asked of the model without thinking, as the mind asks its other questions of one word, and in two orders of the lines. Bars, set before any call, of 40 (two asks a line):
 - `rest`: a yes in 34 of 40 or more. Each missed is as today
 - `neighbour`: a yes in at most 2 of 80. Each one takes along an answer that somebody else is owed
 - nine in ten within 0.6 s: that is what the end of the second line leaves
Every line is invented.

**The first run (29 Dec, 04:18):** `rest` 31 of 40, missed; `neighbour` 2 of 80, held; nine in ten 0.78 s, missed. Missed were mostly halves that begin like a question of their own, "Who painted the ceiling
in Rome.": it was shown the parts and never the sentence. `joined` shows it both in one go as well (`goes_on_joined.md`), on these lines and on as many new ones that neither wording has seen; the first
wording is asked of the new ones too. The same bars, **for the new lines alone**: a yes in 34 of 40, in at most 2 of 80 of the neighbours'. There is no third wording."""
import collections
import json
import os
import pathlib
import random
import re
import sys
import time
import urllib.error
import urllib.request

QUESTION = pathlib.Path(__file__).with_name("goes_on.md").read_text(encoding="utf-8").rstrip()
REST = [("Hey Lamp, who was the first person?", "To walk on the moon."), ("Hey Lamp, what's the difference.", "Between a crocodile and an alligator?"), ("Hey Lamp, how long does it take?", "To boil an egg."),
        ("Hey Lamp, I was wondering.", "How many bones a shark has."), ("Can you remind me?", "To call my sister at six."), ("Hey Lamp, turn the light.", "A little lower please."), ("What's the best way?", "To get a stain out of a shirt."),
        ("Hey Lamp, tell me.", "What the word serendipity means."), ("Hey Lamp, set a timer.", "For twelve minutes."), ("How do you say good morning?", "In Japanese."), ("Hey Lamp, is it going to rain?", "In Hue tomorrow afternoon."),
        ("Hey Lamp, if I leave at seven.", "When do I get there?"), ("What was the name of the man?", "Who painted the ceiling in Rome."), ("Hey Lamp, how far is it?", "From here to the sea."), ("Wake me up tomorrow.", "At half past six."),
        ("Hey Lamp, which is bigger?", "Jupiter or Saturn."), ("Could you tell me a story?", "About a dragon who can't fly."), ("Hey Lamp, how many people live?", "In New Zealand."), ("Hey Lamp, what should I cook?", "With eggs and spinach."),
        ("Do you remember what I said?", "About my brother's birthday.")]
NEIGHBOUR = [("Hey Lamp, what is the capital of Norway?", "The printer is out of paper again."), ("Hey Lamp, how many legs does a spider have?", "To the left, no, the other one."), ("What time is it?", "In the kitchen, I think."),
             ("Hey Lamp, what is nine times seven?", "And then he just left."), ("Hey Lamp, is it going to rain today?", "With milk, please."), ("How do you spell rhythm?", "I'll get myself a coffee."), ("Hey Lamp, set a timer for ten minutes.", "Can you play some music?"),
             ("Hey Lamp, can you hear me?", "Yeah, me too."), ("Hey Lamp, who painted the Mona Lisa?", "What's the weather like?"), ("Turn the light down a bit.", "About three, I'd say."), ("Hey Lamp, how far away is the moon?", "Did you send the file?"),
             ("Hey Lamp, what do bees do in the winter?", "At my sister's place."), ("Hey Lamp, how old is the universe?", "Tell me a joke."), ("Which planet is the largest?", "The one with the beans."), ("Hey Lamp, tell me something about whales.", "Okay, see you tomorrow."),
             ("Hey Lamp, what is seventeen times four?", "For lunch or for dinner?"), ("Remind me to water the plants at five.", "And how is your back?"), ("Hey Lamp, what does serendipity mean?", "No, that's mine."), ("Hey Lamp, how long do I boil an egg?", "From Monday on, she said."),
             ("Hey Lamp, what's the tallest mountain?", "Turn it off."), ("Hey Lamp, how do I get to the station?", "To be honest, I liked it."), ("What day is it today?", "Because of the snow."), ("Hey Lamp, how many days are in a leap year?", "In the second drawer."),
             ("Hey Lamp, what is water made of?", "Who wants some tea?"), ("Hey Lamp, did anybody call?", "Between you and me, no."), ("Hey Lamp, what is half of ninety?", "What's half of eighty?"), ("Hey Lamp, how are you?", "Good, and you?"),
             ("Hey Lamp, which month comes after June?", "When are you back?"), ("How warm is it outside?", "Or we take the bus."), ("Hey Lamp, what do you call a baby cat?", "Of course I did."), ("Hey Lamp, what's the time in Paris?", "Stop pushing."),
             ("Hey Lamp, how many strings does a violin have?", "To Anna, or to both?"), ("Hey Lamp, what is a hexagon?", "With whom?"), ("Hey Lamp, make it brighter.", "In my opinion it's fine."), ("Hey Lamp, who was here this morning?", "And where are my keys?"),
             ("Hey Lamp, what is the largest ocean?", "Hello?"), ("Hey Lamp, how do you say thank you in French?", "In a minute."), ("Tell me a story about a fox.", "About the invoice, call me."), ("Hey Lamp, what's twelve times twelve?", "Which one do you want?"),
             ("Hey Lamp, how many weeks are in a year?", "At last, the sun.")]
OWN = [("Hey Lamp, what's the weather?", "And set a timer for five minutes."), ("Hey Lamp, how high is Everest?", "And in feet?"), ("Turn the light on.", "Not so bright."), ("Hey Lamp, what's the capital of Canada?", "I always forget it."), ("Hey Lamp, how do I make rice?", "For four people."),
       ("Hey Lamp, wake me at seven.", "No, at eight."), ("Hey Lamp, tell me a joke.", "A short one."), ("Hey Lamp, who won last night?", "The football, I mean.")]
NEW_REST = [("Hey Lamp, what was the first film?", "That had sound in it."), ("Hey Lamp, how many cups of flour?", "Do I need for a pizza."), ("Can you tell me when?", "The next full moon is."), ("Hey Lamp, what happens if I mix?", "Vinegar and baking soda."), ("Remind me on Friday.", "To pay the rent."),
            ("Hey Lamp, do you know anybody?", "Who can fix a bike."), ("Hey Lamp, I need a word.", "That rhymes with orange."), ("Make the light.", "A bit more blue."), ("Hey Lamp, what's the quickest way?", "To dry wet shoes."), ("Hey Lamp, when it's dark in Hanoi.", "What time is it in New York?"),
            ("Is it true?", "That cats always land on their feet."), ("Hey Lamp, how much is thirty percent?", "Of two hundred and fifty."), ("Hey Lamp, what do you think?", "Of the painting on the wall."), ("Read me the news.", "About the elections."), ("Hey Lamp, why is the sea?", "Salty and rivers aren't."),
            ("Hey Lamp, which country has?", "The most islands."), ("If somebody comes in while I'm away.", "Tell them I'm back at three."), ("Hey Lamp, what's the word for?", "Someone who collects stamps."), ("Hey Lamp, how old was Mozart?", "When he wrote his first piece."), ("Could you wake me?", "Twenty minutes before the meeting.")]
NEW_NEIGHBOUR = [("Hey Lamp, what's the longest river?", "Who took my charger?"), ("Hey Lamp, how high can a cat jump?", "To the right a bit more."), ("What's thirteen times six?", "With you in a second."), ("Hey Lamp, who wrote Hamlet?", "When does your train go?"), ("Hey Lamp, how many cents are in a dollar?", "Of course, no problem."),
                 ("Turn the light on, please.", "That was my grandmother's."), ("Hey Lamp, what's the weather tomorrow?", "In the end we stayed home."), ("Hey Lamp, set an alarm for seven.", "About what?"), ("Hey Lamp, what is a haiku?", "The blue one is mine."), ("How long is a marathon?", "And she said yes."),
                 ("Hey Lamp, what do pandas eat?", "Two coffees, please."), ("Hey Lamp, is a tomato a fruit?", "Someone's at the door."), ("Hey Lamp, how do I say goodbye in Italian?", "To my mother, not to you."), ("Hey Lamp, what's the boiling point of water?", "Where did you put the scissors?"), ("What's the date today?", "Who can fix this chair?"),
                 ("Hey Lamp, how many bones do we have?", "That's what I thought."), ("Hey Lamp, tell me a fun fact.", "Before the holidays, I hope."), ("Hey Lamp, who invented the telephone?", "Is this seat free?"), ("Hey Lamp, what is the speed of light?", "Because he was late."), ("Hey Lamp, dim the light.", "When it's done, call me."),
                 ("Hey Lamp, how do planes fly?", "With the red cover."), ("Hey Lamp, what's the smallest country?", "On the third floor."), ("How many hours until midnight?", "If you ask me, no."), ("Hey Lamp, what's a good name for a dog?", "Of the two I'd take this one."), ("Hey Lamp, remind me at four.", "What a day."),
                 ("Hey Lamp, what sound does a fox make?", "Can you pass me the salt?"), ("Hey Lamp, where do penguins live?", "Next to the bank."), ("Hey Lamp, is it cold outside?", "Not again."), ("Hey Lamp, what's fifteen percent of eighty?", "For the birthday, you mean?"), ("Hey Lamp, when was the moon landing?", "I was ten, I think."),
                 ("Hey Lamp, how do you make a paper plane?", "How was the dentist?"), ("Hey Lamp, what's the opposite of loud?", "That she knows herself."), ("What's the tallest animal?", "But it was cheaper."), ("Hey Lamp, play something quiet.", "To be fair, he tried."), ("Hey Lamp, how many keys does a piano have?", "Which one is yours?"),
                 ("Hey Lamp, what's in a pesto?", "At noon it's too hot."), ("Hey Lamp, what colour is Mars?", "Since last Tuesday."), ("Hey Lamp, how deep is the ocean?", "Under the table."), ("Hey Lamp, what's the plural of mouse?", "While you're up, close the window."), ("Hey Lamp, good morning.", "Morning, how was the trip?")]
KINDS = {"rest": REST, "neighbour": NEIGHBOUR, "their own": OWN}
NEW = {"rest": NEW_REST, "neighbour": NEW_NEIGHBOUR}
WITHIN_S = 15


def in_one_go(first, then):
    """Both without what speech to text put between them."""
    one, two = first.rstrip(" .?!"), then.rstrip(" .?!")
    return f"{one} {two if two.split()[0] in ('I', 'I\'m', 'I\'d') else two[0].lower() + two[1:]}"


def asked(first, then, question=QUESTION):
    said = "First: \"{}\"\nRight behind it: \"{}\"".format(first, then)
    if question is not QUESTION:
        said += "\nIn one go: \"{}\"".format(in_one_go(first, then))
    body = {"model": os.environ["TALK"], "messages": [{"role": "system", "content": question}, {"role": "user", "content": said}], "max_tokens": 100, "temperature": 0, "chat_template_kwargs": {"enable_thinking": False}}
    request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
                                     {"Content-Type": "application/json", "User-Agent": "goes-on-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    began = time.monotonic()
    with urllib.request.urlopen(request, timeout=WITHIN_S) as reply:
        said = json.load(reply)["choices"][0]["message"].get("content") or ""
    return next(iter(re.findall(r"[^\W_]+", said.lower())), ""), time.monotonic() - began


def play(kinds, question):
    lines, rows = [(kind, *pair) for kind, some in kinds.items() for pair in some], []
    for turn in (1, 2):
        random.Random(turn).shuffle(lines)
        for kind, first, then in lines:
            try:
                word, took = asked(first, then, question)
            except urllib.error.HTTPError as error:
                sys.exit(f"Ended: refused ({error.code}), after {len(rows)}")
            except (OSError, ValueError, KeyError) as error:
                print("left out:", type(error).__name__, flush=True)
                continue
            rows.append((kind, first, then, word, took))
    print("| | asked | yes | no | neither |\n|---|---:|---:|---:|---:|")
    for kind in kinds:
        words = [row[3] for row in rows if row[0] == kind]
        print(f"| {kind} | {len(words)} | {words.count('yes')} | {words.count('no')} | {sum(word not in ('yes', 'no') for word in words)} |")
    took = sorted(row[4] for row in rows)
    if took:
        print(f"\n{took[len(took) // 2]:.2f} s in the middle, {took[len(took) * 9 // 10]:.2f} nine in ten, {took[-1]:.2f} the longest")
    for kind, wants in (("rest", "yes"), ("neighbour", "no")):
        for (first, then), times in collections.Counter((row[1], row[2]) for row in rows if row[0] == kind and row[3] != wants).items():
            print(f"{kind}, wrong {times} of 2: {first} | {then}")


def main():
    every = [pair for kinds in (KINDS, NEW) for some in kinds.values() for pair in some]
    assert len(set(every)) == len(every)
    joined = pathlib.Path(__file__).with_name("goes_on_joined.md").read_text(encoding="utf-8").rstrip()
    if sys.argv[1:] == ["dry"]:
        return print(joined, *(in_one_go(*pair) for pair in NEW_REST[:4]), {kind: len(some) for kind, some in NEW.items()}, sep="\n")
    if sys.argv[1:] == ["joined"]:
        for name, kinds, question in (("the new lines, joined: the bars are for these", NEW, joined), ("the new lines, the first wording", NEW, QUESTION), ("the first lines, joined", KINDS, joined)):
            print(f"\n## {name}")
            play(kinds, question)
        return None
    return play(KINDS, QUESTION)


if __name__ == "__main__":
    main()
