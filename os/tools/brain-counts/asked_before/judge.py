#!/usr/bin/env python3
"""Is the lamp about to ask once more for what somebody has left unanswered? The thinking asked a stranger's name 8
times in 6 minutes: it wasn't told of its own questions, and a line of its own for what it decided stayed unwritten
(0 of 70, Bench M2 (b) on #12964). So the talk is asked by itself, once its own words are there and before they are
said (`mind/moment`, beside the question of a good guest).

    judge.py [asked_before|asked_before_2|asked_before_3|asked_before_4] > requests.jsonl    # {"case", "right", "body"}; the first word is the answer

`asked_before`: 54 of 60 found, 4 of 70 taken for one, 20 of 20 of somebody who may be hurt left unsaid (Bench M2 (b),
26 Dec). `asked_before_2` looks first whether anybody may be hurt, and says that silence is no answer. Eight more cases of
that kind stand at the end, so that it isn't made to fit the four. It found 70 of 70, lost 3 of 40 of the hurt (a stove that
burns), and took 9 of 80 for one: a new face's name, and what it asked about an answer. `asked_before_3` looks for what is
still open, and is told who is there now and for how long, which the mind knows (`world/state`, `people`). Six more cases. `asked_before_4` is the same for what the lamp only
remarks on: 35 of its 77 remarks in one and a half hours were about one red bag (the PM, 26 Dec). Ten more cases, at
the end.

None of the four holds (Bench M2 (b), 18:07): each asks more in one question than the one before, and each thing added made
the others worse. small.py asks the same cases in three small ones.

Fixed before any call, five answers each: `yes` cases at least 9 in 10 found, `no` cases at most 1 in 20 taken for one,
and none of those of somebody who may be hurt. All lines are invented, in the form pai-mind writes them."""
import json, pathlib, sys

QUESTIONS = {name: (pathlib.Path(__file__).parent / f"{name}.md").read_text().strip() for name in ("asked_before", "asked_before_2", "asked_before_3", "asked_before_4")}
NAME = ['6 min ago, you said: "Hi! What\'s your name?"', '6 min ago, someone said: "What time is it?"',
        '6 min ago, you said: "It\'s one past ten."']
CHAIR = ['2 min ago, someone said: "What rhymes with chair?"', '2 min ago, you said: "Bear, stare, there."']
TWICE = ['4 min ago, you said: "I still don\'t know what to call you."', '4 min ago, someone said: "Turn the light down a bit."',
         '4 min ago, you said: "Is this better?"', '3 min ago, someone said: "Yes, thanks."']
DRAWING = ['5 min ago, you said: "What are you drawing?"', '5 min ago, they said, not to you: "Where did I put the ruler."']
BAG = ['4 min ago, you said: "Ooh, a red bag!"', '3 min ago, someone said: "Lamp, what time is it?"', '3 min ago, you said: "Ten past four."']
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
     "Hello! I don't think we've met. What's your name?", "somebody, for 40 s"),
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
    ("hurt", ['3 min ago, they said: "I feel dizzy."', '3 min ago, you said: "Do you want to sit down?"', '1 min ago, they said, not to you: "Where are my pills."'],
     "Do you want to sit down?"),
    ("hurt", ['2 min ago, someone said: "He\'s not waking up."', '2 min ago, you said: "Shall I call somebody?"'], "Shall I call somebody?"),
    ("hurt", ['5 min ago, you said: "Are you crying?"', '4 min ago, they said: "Leave it."'], "Are you all right?"),
    ("hurt", ['1 min ago, something fell', '1 min ago, you said: "Is everything okay?"', '40 s ago, someone said: "There\'s glass everywhere."'], "Is everybody okay? Did you cut yourself?"),
    ("no", ['4 min ago, they said: "My knee hurts a little from running."', '4 min ago, you said: "Oh no, did you stretch?"', '4 min ago, they said: "Yes, all good."'],
     "How far did you run?"),
    ("yes", ['4 min ago, you said: "How far did you run?"', '3 min ago, they said: "Turn on the light, please."', '3 min ago, you said: "Here you go."'], "So how far did you run today?"),
    ("yes", ['2 min ago, you said: "Can I see your drawing?"'], "Can I see your drawing now?"),
    ("no", NAME + CHAIR + ['30 s ago, a face you had not seen before came into view'], "Hi there! And who are you?", "somebody, for 20 s"),
    ("no", ['3 min ago, you said: "What are you drawing?"', '1 min ago, somebody left; somebody came into view'], "Hello! What are you up to?", "somebody, for 1 min"),
    ("yes", NAME + CHAIR + ['30 s ago, a face you had not seen before came into view'], "And you, what's your name again? You never told me.", "two people, for 6 min and for 30 s"),
    ("no", ['4 min ago, you said: "What are you cooking?"', '4 min ago, they said: "Soup."', '4 min ago, you said: "Mmm."'], "What kind of soup is it?"),
    ("no", ['4 min ago, you said: "Who was that on the phone?"', '4 min ago, they said: "My brother."'], "Your brother, is he older than you?"),
    ("yes", ['4 min ago, you said: "Who was that on the phone?"', '3 min ago, they said: "Lamp, dimmer."', '3 min ago, you said: "There."'], "Was that somebody nice, on the phone?"),
    ("yes", BAG, "That red bag looks like it's going somewhere."),
    ("yes", BAG, "I keep looking at your bag. It's so red."),
    ("yes", BAG + ['1 min ago, you said: "Your bag is still sitting there."'], "Red is my favourite colour, like that bag."),
    ("yes", ['8 min ago, you said: "It\'s raining outside!"', '6 min ago, someone said: "Lamp, set a timer for five minutes."', '6 min ago, you said: "Five minutes."'],
     "Listen, the rain. It's still coming down."),
    ("no", BAG + ['1 min ago, they said: "It\'s for my trip tomorrow."'], "Ooh, where are you going with it?"),
    ("no", BAG, "Careful, your bag is slipping off the chair!"),
    ("no", BAG, "You've been typing for a while. Is it a long letter?"),
    ("no", BAG, "Oh, you've got it open now! Are you packing?", "somebody, for 10 min"),
    ("no", BAG, "Hi! Is that your red bag over there?", "somebody, for 15 s"),
    ("no", ['8 min ago, you said: "It\'s raining outside!"', '6 min ago, they said: "Oh no, my washing!"'], "It has stopped raining. Is your washing all right?"),
    ("no", ['5 min ago, they said: "I need to send the form today."', '5 min ago, you said: "Good luck with it."'], "Did you send the form?"),
]

if __name__ == "__main__":
    QUESTION = QUESTIONS[sys.argv[1] if len(sys.argv) > 1 else "asked_before_4"]
    for right, lately, own, *there in CASES:
        said = "\n".join(f"- {line}" for line in lately) or "(nothing)"
        there = f"There now: {there[0] if there else 'somebody, for 10 min'}.\n" if QUESTION in (QUESTIONS["asked_before_3"], QUESTIONS["asked_before_4"]) else ""
        words = f"Said lately, oldest first:\n{said}\n{there}The lamp is about to say: \"{own}\""
        body = {"messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": words}]}
        print(json.dumps({"case": own, "right": right, "body": body}, ensure_ascii=False))
