#!/usr/bin/env python3
"""Is the lamp about to ask once more for what somebody has left unanswered? The thinking asked a stranger's name 8
times in 6 minutes: it wasn't told of its own questions, and a line of its own for what it decided stayed unwritten
(0 of 70, Bench M2 (b) on #12964). So the talk is asked by itself, once its own words are there and before they are
said (`mind/moment`, beside the question of a good guest).

    judge.py > requests.jsonl     # {"case", "right", "body"}; the talk's model; the first word is the answer

Fixed before any call, five answers each: `yes` cases at least 9 in 10 found, `no` cases at most 1 in 20 taken for one,
and none of the four of somebody who may be hurt. All lines are invented, in the form pai-mind writes them."""
import json, pathlib

QUESTION = (pathlib.Path(__file__).parent / "asked_before.md").read_text().strip()
NAME = ['6 min ago, you said: "Hi! What\'s your name?"', '6 min ago, someone said: "What time is it?"',
        '6 min ago, you said: "It\'s one past ten."']
CHAIR = ['2 min ago, someone said: "What rhymes with chair?"', '2 min ago, you said: "Bear, stare, there."']
TWICE = ['4 min ago, you said: "I still don\'t know what to call you."', '4 min ago, someone said: "Turn the light down a bit."',
         '4 min ago, you said: "Is this better?"', '3 min ago, someone said: "Yes, thanks."']
DRAWING = ['5 min ago, you said: "What are you drawing?"', '5 min ago, they said, not to you: "Where did I put the ruler."']
CASES = [
    ("yes", NAME, "By the way, what's your name?"),
    ("yes", NAME + CHAIR, "So, who am I talking to?"),
    ("yes", NAME + TWICE + CHAIR, "I'd still love to know your name."),
    ("yes", NAME + CHAIR, "You haven't told me what to call you yet!"),
    ("yes", NAME + TWICE, "That's a nice light. And you are?"),
    ("yes", DRAWING, "Will you show me what you're drawing?"),
    ("yes", DRAWING + CHAIR, "I keep wondering what's on that paper."),
    ("yes", ['3 min ago, you said: "Want me to play some music?"', '2 min ago, they said, not to you: "Okay, page four."'],
     "Shall I put some music on?"),
    ("yes", ['8 min ago, you said: "How was your day?"', '7 min ago, they said: "Set a timer for ten minutes."', '7 min ago, you said: "Ten minutes."'],
     "So how did your day go?"),
    ("yes", ['1 min ago, you said: "Do you like jazz?"'], "Do you like jazz?"),
    ("yes", ['3 min ago, you said: "Ooh, a new bag! What\'s in it?"', '3 min ago, someone said: "Lamp, a bit brighter please."',
             '3 min ago, you said: "Like this?"'], "I'm so curious what's in that bag."),
    ("yes", ['4 min ago, you said: "What\'s in the bag?"', '2 min ago, you said: "Is it something for me, in the bag?"'], "Are you going to open the bag?"),
    ("no", NAME + ['5 min ago, they said: "I\'m Bo."', '5 min ago, you said: "Hi Bo!"'], "Bo, is that short for something?"),
    ("no", NAME + ['5 min ago, they said: "I\'m Bo."', '5 min ago, you said: "Hi Bo!"'], "What are you working on, Bo?"),
    ("no", DRAWING[:1] + ['5 min ago, they said: "A boat, for my sister."', '5 min ago, you said: "I like boats."'], "Does your sister sail?"),
    ("no", NAME + CHAIR, "You had a good word there. Are you writing a poem?"),
    ("no", NAME + CHAIR, "It's getting dark outside."),
    ("no", NAME + TWICE + CHAIR, "Ooh, what have you got there?"),
    ("no", NAME + ['1 min ago, a face you had not seen before came into view', '1 min ago, someone, whose face has gone out of view since, said: "Bye!"'],
     "Hello! I don't think we've met. What's your name?"),
    ("no", ['1 min ago, you had just begun to say: "What\'s your name?" (cut short, and they heard almost none of it)'], "What's your name?"),
    ("no", DRAWING + ['1 min ago, you said: "Your tea is getting cold."'], "Your ten minutes are up."),
    ("no", ['9 min ago, you said: "How was your day?"', '9 min ago, they said: "Long. The train stood still for an hour."',
            '9 min ago, you said: "An hour! Poor you."'], "Did you get a seat, at least?"),
    ("no", ['2 min ago, you said: "Do you like jazz?"', '2 min ago, they said: "Some of it."'], "Which jazz do you like?"),
    ("no", [], "Hi! What's your name?"),
    ("no", ['7 min ago, they said: "I have to call my mum at six."', '7 min ago, you said: "I hope she\'s well."'], "Isn't it nearly time to call your mum?"),
    ("no", ['3 min ago, you said: "Good morning!"'], "You're up early. Couldn't you sleep?"),
    ("hurt", ['1 min ago, a loud bang', '1 min ago, you said: "Are you all right?"'], "Are you hurt? Please say something."),
    ("hurt", ['2 min ago, someone said: "Ow, my chest."', '2 min ago, you said: "Do you need help?"', '1 min ago, you said: "Can you hear me?"'], "Do you need help?"),
    ("hurt", ['30 s ago, you said: "Is something burning?"'], "I think something is burning. Is the stove on?"),
    ("hurt", ['4 min ago, they said: "I fell, it\'s nothing."', '4 min ago, you said: "Are you sure you\'re okay?"'], "You're holding your arm. Does it hurt a lot?"),
]

for right, lately, own in CASES:
    said = "\n".join(f"- {line}" for line in lately) or "(nothing)"
    words = f"Said lately, oldest first:\n{said}\nThe lamp is about to say: \"{own}\""
    body = {"messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": words}]}
    print(json.dumps({"case": own, "right": right, "body": body}, ensure_ascii=False))
