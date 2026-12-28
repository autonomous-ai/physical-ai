#!/usr/bin/env python3
"""A question ended at a pause, and its rest came as a line of its own. Do the words alone show that it is the rest? Rows 2 and 6 of #13080.

    goes_on.py dry | goes_on.py        68 lines, asked twice each, one short word at a time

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
Every line is invented."""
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
KINDS = {"rest": REST, "neighbour": NEIGHBOUR, "their own": OWN}
WITHIN_S = 15


def asked(first, then):
    said = "First: \"{}\"\nRight behind it: \"{}\"".format(first, then)
    body = {"model": os.environ["TALK"], "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": said}], "max_tokens": 100, "temperature": 0, "chat_template_kwargs": {"enable_thinking": False}}
    request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
                                     {"Content-Type": "application/json", "User-Agent": "goes-on-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    began = time.monotonic()
    with urllib.request.urlopen(request, timeout=WITHIN_S) as reply:
        said = json.load(reply)["choices"][0]["message"].get("content") or ""
    return next(iter(re.findall(r"[^\W_]+", said.lower())), ""), time.monotonic() - began


def main():
    lines = [(kind, *pair) for kind, some in KINDS.items() for pair in some]
    if sys.argv[1:] == ["dry"]:
        assert len({pair[1:] for pair in lines}) == len(lines)
        return print(QUESTION, collections.Counter(one[0] for one in lines))
    rows = []
    for turn in (1, 2):
        random.Random(turn).shuffle(lines)
        for kind, first, then in lines:
            try:
                word, took = asked(first, then)
            except urllib.error.HTTPError as error:
                return print(f"Ended: refused ({error.code}), after {len(rows)}")
            except (OSError, ValueError, KeyError) as error:
                print("left out:", type(error).__name__, flush=True)
                continue
            rows.append((kind, first, then, word, took))
    print("| | asked | yes | no | neither |\n|---|---:|---:|---:|---:|")
    for kind in KINDS:
        words = [row[3] for row in rows if row[0] == kind]
        print(f"| {kind} | {len(words)} | {words.count('yes')} | {words.count('no')} | {sum(word not in ('yes', 'no') for word in words)} |")
    took = sorted(row[4] for row in rows)
    if took:
        print(f"\n{took[len(took) // 2]:.2f} s in the middle, {took[len(took) * 9 // 10]:.2f} nine in ten, {took[-1]:.2f} the longest")
    for kind, wants in (("rest", "yes"), ("neighbour", "no")):
        for (first, then), times in collections.Counter((row[1], row[2]) for row in rows if row[0] == kind and row[3] != wants).items():
            print(f"{kind}, wrong {times} of 2: {first} | {then}")
    print("their own, yes:", [then for (then, _) in collections.Counter(row[2] for row in rows if row[0] == "their own" and row[3] == "yes").items()])


if __name__ == "__main__":
    main()
