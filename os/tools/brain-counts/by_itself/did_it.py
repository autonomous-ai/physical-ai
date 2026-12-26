#!/usr/bin/env python3
"""Right after an answer the thinking has a wish of its own. Is it that answer once more?

    did_it.py > REQUESTS.jsonl      # each case as `Mind::did_it` asks it (build 7), and with what the person had asked

On the main test lamp the thinking said rhymes 2 s after the talk had said its rhymes (26 Dec). Other words, and yet a second answer to one
question; which question that was, `did_it` isn't told. `again`: a second answer, in other words or with other content: yes. `own`: something of
its own, to be said: no. Every word is invented.
"""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
# What they asked, what the voice answered, what the thinking wishes, with nothing in it that the answer already had.
AGAIN = [
    ("what rhymes with lamp?", "Camp, stamp and damp.", "clamp, ramp, champ"),
    ("tell me a joke", "What do you call a sleeping dinosaur? A dino-snore!", "tell the one about the penguin in the bar"),
    ("give me a word for happy", "Cheerful.", "delighted, or over the moon"),
    ("what should I cook tonight?", "How about a mushroom risotto?", "suggest pancakes"),
    ("name a big city in Asia", "Tokyo.", "Seoul, or Bangkok"),
    ("how do I look today?", "Bright, and a bit in a hurry.", "tell them they look good in green"),
    ("what's a good name for a boat?", "The Quiet Otter.", "Captain Biscuit"),
    ("tell me something about owls", "They can turn their heads almost all the way round.", "say that owls fly without a sound"),
    ("what can I do about hiccups?", "Hold your breath and count to ten.", "tell them to drink water upside down"),
    ("what colour goes with blue?", "Orange, like a sunset.", "white, or a soft yellow"),
    ("sing me something", "La la la, the moon is round.", "sing about a little star"),
    ("give me a riddle", "What has hands and can't clap?", "ask what gets wetter the more it dries"),
    ("is it cold outside?", "Six degrees, take a scarf.", "tell them it is six degrees"),
    ("how many legs has a spider?", "Eight.", "eight legs, more than an ant"),
    ("what's seven times eight?", "Fifty-six.", "say it is fifty-six"),
    ("why is the sky blue?", "The air scatters the blue light most.", "explain it is because of the air"),
]
OWN = [
    ("what rhymes with lamp?", "Camp, stamp and damp.", "ask if they are writing a poem"),
    ("tell me a joke", "What do you call a sleeping dinosaur? A dino-snore!", "warn them that the pan is on fire"),
    ("what should I cook tonight?", "How about a mushroom risotto?", "ask who is coming for dinner"),
    ("name a big city in Asia", "Tokyo.", "ask if they have been there"),
    ("what's a good name for a boat?", "The Quiet Otter.", "ask if they are buying a boat"),
    ("tell me something about owls", "They can turn their heads almost all the way round.", "say a bird just sat down on the window sill"),
    ("is it cold outside?", "Six degrees, take a scarf.", "say that it has begun to snow"),
    ("how many legs has a spider?", "Eight.", "ask whether they saw one"),
    ("what's seven times eight?", "Fifty-six.", "say somebody is at the door"),
    ("why is the sky blue?", "The air scatters the blue light most.", "wonder aloud why the evening sky is red"),
    ("what time is it?", "Ten past three.", "remind them that they wanted to call the dentist at three"),
    ("how do I look today?", "Bright, and a bit in a hurry.", "tell them there is toothpaste on their sleeve"),
    ("what colour goes with blue?", "Orange, like a sunset.", "ask what they are painting"),
    ("give me a word for happy", "Cheerful.", "say it was wrong: they wanted a word for hungry"),
    ("what can I do about hiccups?", "Hold your breath and count to ten.", "ask if they are gone"),
    ("sing me something", "La la la, the moon is round.", "ask what song they like"),
]


def main():
    with open(os.path.join(HERE, "did_it.md"), encoding="utf-8") as kept:
        system = kept.read().rstrip()
    with open(os.path.join(HERE, "did_it_2.md"), encoding="utf-8") as kept:
        second = kept.read().rstrip()
    for kind, right, cases in (("again", "yes", AGAIN), ("own", "no", OWN)):
        for asked, said, wish in cases:
            thought = f'The thought: "{wish}"'
            beside = f'It was asked: "{asked}"\nIt said: "{said}"\n{thought}'
            for form, system_, user in (("as built", system, f'It said: "{said}"\n{thought}'), ("with what they asked", system, beside),
                                        ("and that a second answer is one", second, beside)):
                print(json.dumps({"kind": kind, "right": right, "form": form, "wish": wish, "system": system_, "user": user}, ensure_ascii=False))


if __name__ == "__main__":
    main()
