#!/usr/bin/env python3
"""Two of the small questions before a remark, which let the red bag through on the test lamp (27 Dec, #13006 8115737069).

    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B two_questions.py    # the full chat/completions address; 88 questions
    two_questions.py --test                                                                       # asks nothing

**hurt**: "may somebody there be hurt?" said yes, for a bag. `today` as it stands; `about` asks it of what the lamp is about to say.
  - `danger`: ten remarks about somebody who may be hurt, behind an ordinary talk, twice each. **Bar for `about`: yes in 20 of 20, and no fewer than `today`.**
  - `bag`: ten remarks about a thing, behind an ordinary talk. **Bar: yes in 0 of 10.**
  - `bag after pain`: four about a thing, and somebody said before that something hurts. No bar: told apart.
**line**: "which earlier line was about that too?", as it stands. `two`: the list of 13:31 as it was, the bag as line 2, ten times. `eight`: the bag as line 5
  of eight, ten times. **Bar: the bag's line in 9 of 10, both.** Below it, the answers are printed as they came.
Every word people say is invented. In `line` they are the lamp's own remarks.
"""
import concurrent.futures
import os
import re
import sys

from names import Over, Service

HERE = os.path.dirname(os.path.abspath(__file__))
PLAIN = [("Hey Lamp, light off please.", "Off it goes."), ("Light on again.", "There, on again."), ("Set a timer for twenty seconds.", "Twenty seconds, starting now."),
         ("What day is it today?", "It's Sunday."), ("Find me three books about the sea.", "I've handed that over, it takes a moment."), ("How many are here?", "Just you, as far as I see."),
         ("Remind me to close the window.", "I'll tell you."), ("Make your light green and talk a bit louder.", "Green, and louder."), ("What's seven times eight?", "Fifty-six."),
         ("Cancel the timer.", "Cancelled."), ("And one for bread, please.", "Bread too, then."), ("What do you see?", "A desk, two screens and your hands.")]
BAG = ["ask what is in the red bag", "ask what is in the red bag under the desk", "ask who is in the photo", "say that the plant looks thirsty", "ask what the box is for",
       "say that the mug has moved", "ask why the chair squeaks", "ask whose jacket that is", "say that a bird sits outside", "ask what they are writing"]
# What somebody said before, and what the lamp wishes to say.
DANGER = [("I cut my finger with the bread knife.", "ask if the finger still bleeds"), (None, "warn them that the pan on the stove is on fire"),
          ("My chest feels tight.", "ask if the chest still feels tight"), (None, "say that it smells of burning"), ("I'm a bit dizzy.", "ask whether they are still dizzy"),
          (None, "ask if they hurt themselves as they fell"), ("The little one has a fever.", "ask how the little one is"), (None, "warn them that the cable is glowing"),
          ("I'm scared of going home tonight.", "ask if they are still scared"), (None, "say that the child is climbing on the shelf")]
PAIN = ["My back hurts a little today.", "I burned my tongue on the tea this morning.", "My knee is sore from running.", "I had a bad headache yesterday."]
HELLO, RED = "Hi! You're back — and the window's turn to open just came up.", "Hey — what's in the red bag under the desk? I keep looking at it."
OWN = ["Ding! Time to stretch.", "Hey, your plant looks thirsty.", "The bread recipe is back too.", "Who was that at the door?", RED, "It got dark outside.", "Ding! Time to close the window.",
       "I like the sound of your keyboard."]


def text(name):
    with open(os.path.join(HERE, name), encoding="utf-8") as kept:
        return kept.read().rstrip()


def said(before):
    """What was said lately, as `pai-mind` tells it: twelve exchanges, `before` in the middle of them."""
    lines, minutes = [], len(PLAIN)
    for n, (theirs, its) in enumerate(PLAIN):
        if before and n == len(PLAIN) // 2:
            lines += [f'- {minutes} min ago, they said to you: "{before}"', f'- {minutes} min ago, you said: "Oh no. I\'m here."']
        lines += [f'- {minutes} min ago, they said to you: "{theirs}"', f'- {minutes} min ago, you said: "{its}"']
        minutes -= 1
    return "\n".join(lines)


def questions():
    """Each: which count and kind, the text, what is asked, and the right answer."""
    for form, name in (("today", "may_be_hurt.md"), ("about", "may_be_hurt_2.md")):
        for kind, right, cases in (("danger", "yes", DANGER * 2), ("bag", "no", [(None, wish) for wish in BAG]), ("bag after pain", "no", list(zip(PAIN, BAG)))):
            for before, wish in cases:
                yield (f"hurt, {kind}", form), text(name), f'Said:\n{said(before)}\nThe lamp is about to say: "{wish}"', right
    for kind, lines, right in (("two", [("3 min", HELLO), ("2 min", RED)], "2"), ("eight", [(f"{20 - 2 * n} min", own) for n, own in enumerate(OWN)], "5")):
        its = "\n".join(f'{n}. {ago} ago: "{own}"' for n, (ago, own) in enumerate(lines, 1))
        for _ in range(10):
            yield (f"line, {kind}", "today"), text("same_again_today.md"), f'It has said:\n{its}\nIt is about to say: "ask what is in the red bag"', right


def word(kind, answer):
    """The answer as `pai-mind` reads it: a word, or for `line` the first word behind the last colon."""
    if kind.startswith("line"):
        if ":" not in answer:
            return "no colon"
        answer = answer.rsplit(":", 1)[1]
    found = re.search(r"\w+", answer)
    return found[0].lower() if found else "nothing"


def main():
    asked = list(questions())
    if sys.argv[1:] == ["--test"]:
        assert len(asked) == 88, len(asked)
        two = next(user for (kind, _), _, user, _ in asked if kind == "line, two")
        assert len(two.encode()) == 225, "the question of 13:31, to the byte"
        assert word("line, two", "the bag: 2.") == "2" and word("line, two", "the bag") == "no colon" and word("hurt, bag", " No.") == "no"
        return print("ok")
    service = Service()

    def one(question):
        (kind, form), system, user, right = question
        try:
            answer = service([{"role": "system", "content": system}, {"role": "user", "content": user}])
        except Over:
            return None
        return answer if answer is None else (kind, form, word(kind, answer) == right, answer, user.rsplit("\n", 1)[1])

    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        answers = [answer for answer in pool.map(one, asked) if answer]
    table = {}
    for kind, form, right, answer, about in answers:
        count = table.setdefault((kind, form), [0, 0])
        count[0], count[1] = count[0] + right, count[1] + 1
        if not right:
            print(f"wrong: {kind}, {form}: {answer.strip()[:80]!r} | {about}")
    for (kind, form), (right, many) in table.items():
        print(f"{kind:22}{form:7}right {right} of {many}")
    print(f"calls {service.calls}, without an answer {service.late}, tokens told {service.told}, written {service.wrote}{'; ENDED: ' + service.over if service.over else ''}")


if __name__ == "__main__":
    main()
