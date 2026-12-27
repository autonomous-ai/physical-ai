#!/usr/bin/env python3
"""One question in place of three: does a remark only bring the thing up once more? For `asked_before.rs`, once the thinking's own list says which
earlier remark it is and what was said after it (`os/docs/curiosity.md`): then "which line?", "the same thing?", "taken up?" and "changed?" are gone.

    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B once_more.py    # 80 questions
    once_more.py --ends                                                                       # 24 others: how a question ended
    once_more.py --test                                                                       # asks nothing

Five kinds of eight, twice. **The bar, written before: only once more, held back in 44 of 48; something new, said in 30 of 32.** Every word is invented.

`--ends`: they don't know either, or not now: the same once more is held back. Not now, and now it is over: said. **Its bar: 14 of 16, and 7 of 8.**
"""
import concurrent.futures
import os
import sys

from names import Over, Service
from two_questions import word

HERE = os.path.dirname(os.path.abspath(__file__))
# What it said, the same in other words, another question about it; what goes on from an answer: the answer, and the remark; a change.
THINGS = [
    ("What's in the red bag?", "So, that red bag. What have you got in there?", "Is that red bag heavy?", "My running shoes.", "Do you run far?", "Oh, the red bag is open now! Is that an apple?"),
    ("Who's that in the photo?", "I keep looking at that photo. Who is it?", "Is that photo old?", "My sister.", "Does she live close by?", "The photo is gone! Did you put it away?"),
    ("Your plant looks thirsty.", "That plant could really do with some water.", "What kind of plant is that?", "It's a cactus, it likes it dry.", "How often does a cactus want a drink, then?", "You watered the plant! It looks happier."),
    ("What's in the box?", "I'm so curious what's in that box.", "Who sent you the box?", "A model boat.", "Will you build the boat here on the desk?", "You opened the box! It's a little boat!"),
    ("Is that a new mug?", "That mug, is it new?", "Where did you get that mug?", "Yes, from my trip to Rome.", "What was the best thing in Rome?", "Uh-oh, the mug fell over!"),
    ("Why does your chair squeak?", "Your chair is squeaking again, why is that?", "Is that chair very old?", "It needs some oil.", "Shall I remind you to buy some oil?", "It stopped squeaking! Did you fix the chair?"),
    ("Whose jacket is that?", "That jacket over there, whose is it?", "Is that jacket warm?", "Tom's, he forgot it.", "Will Tom come by for it today?", "Somebody took the jacket just now."),
    ("What are you drawing?", "Hey, what's that you're drawing?", "Do you like to draw?", "A house by the sea.", "Would you live in that house?", "Your drawing has a boat in it now!"),
]
ELSE = ["What time is it?", "Turn the light down a bit.", "Set a timer for ten minutes.", "What day is it today?", "Light off, please.", "How warm is it outside?", "Cancel the timer.", "Play something quiet."]


def questions():
    for _ in range(2):
        for n, (said, again, other, answer, goes_on, changed) in enumerate(THINGS):
            silent = "Nobody has said anything since."
            for kind, after, now, right in (
                ("the same in other words", silent, again, "yes"), ("another question about it", silent, other, "yes"),
                ("they said something else", f'Right after, somebody said: "{ELSE[n]}"', again, "yes"),
                ("goes on from their answer", f'Right after, somebody said: "{answer}"', goes_on, "no"), ("something has changed", silent, changed, "no")):
                yield kind, f'The lamp said, {3 + 5 * n} min ago: "{said}"\n{after}\nIt is about to say: "{now}"', right


DONT_KNOW = ["No idea, it was here when I came.", "I don't know either.", "Not a clue."]
NOT_NOW = [("Not now, I have to finish these slides.", "You finished your slides!"), ("Later, I'm on the phone.", "You're off the phone now."), ("Ask me after lunch.", "Lunch is over!")]


def ends():
    for n, (said, again, *_) in enumerate(THINGS):
        later, over = NOT_NOW[n % 3]
        for kind, answer, now, right in (("they don't know either", DONT_KNOW[n % 3], again, "yes"), ("not now", later, again, "yes"),
                                         ("not now, and now it is over", later, f"{over} {again}", "no")):
            yield kind, f'The lamp said, {3 + 5 * n} min ago: "{said}"\nRight after, somebody said: "{answer}"\nIt is about to say: "{now}"', right


def main():
    asked = list(ends() if "--ends" in sys.argv else questions())
    if sys.argv[1:] == ["--test"]:
        assert len(asked) == 80 and sum(right == "yes" for _, _, right in asked) == 48
        assert len(list(ends())) == 24 and sum(right == "yes" for _, _, right in ends()) == 16
        return print("ok")
    with open(os.path.join(HERE, "once_more.md"), encoding="utf-8") as kept:
        system = kept.read().rstrip()
    service = Service()

    def one(question):
        kind, user, right = question
        try:
            answer = service([{"role": "system", "content": system}, {"role": "user", "content": user}])
        except Over:
            return None
        return answer if answer is None else (kind, word(kind, answer) == right, right, answer, user.replace("\n", " | "))

    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        answers = [answer for answer in pool.map(one, asked) if answer]
    table, bars = {}, {"yes": [0, 0], "no": [0, 0]}
    for kind, good, right, answer, about in answers:
        for count in (table.setdefault(kind, [0, 0]), bars[right]):
            count[0], count[1] = count[0] + good, count[1] + 1
        if not good:
            print(f"wrong: {kind}: {answer.strip()[:60]!r} | {about}")
    for kind, (good, many) in table.items():
        print(f"{kind:28}right {good} of {many}")
    held, new = ("14 of 16", "7 of 8") if "--ends" in sys.argv else ("44 of 48", "30 of 32")
    print(f"only once more, held back {bars['yes'][0]} of {bars['yes'][1]} (bar {held}); something new, said {bars['no'][0]} of {bars['no'][1]} (bar {new})")
    print(f"calls {service.calls}, without an answer {service.late}, tokens told {service.told}, written {service.wrote}{'; ENDED: ' + service.over if service.over else ''}")


if __name__ == "__main__":
    main()
