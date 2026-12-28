#!/usr/bin/env python3
"""The lamp answers one small thing in the middle of its story and asks them something. If the rest waits for their next line: does that line bring it back?

    after_its_own_question.py dry | after_its_own_question.py      as `tell_on.py`; 32 lines, three ways, twice: 192 calls, one at a time

`asks_and_goes_on.py` (29 Dec): 18 of 80 such answers end in a question, 17 of them one that only they can answer, "What should the bear do next?", and today the rest of the story runs over it. The rest
could wait, as it does behind a question for their yes. But then their next line has to bring it: "Yes.", "He meets a fox.", "At nine."
- `later`   as it would be today: that rest is one from before what was said last (`rest_later.md`, with what was said since)
- `just`    it still counts as just cut (`rest.md`), and nobody tells of the question
- `asked`   the same, with one line more: what they wanted first, and what the lamp asked them then
The first of the model that answers at once and writes a few words before its one, the other two of the one that thinks, as the program asks them.

- `answers`  20 lines that answer that question, or let it be and listen on. The rest is wanted
- `leaves`   12 that turn away, want quiet, or talk with somebody else

**Set before any call, for one way by itself, of 40 and of 24:** the rest comes back in 37 or more · it comes back unwanted in at most 1. **None of the three: it isn't built,** and today's way stays, with
a question that is talked over, as that loses no story. If two hold, the one with less that is new. What no way can mend: they say nothing at all, and the story stands still until they do."""
import collections
import json
import re
import sys
import time

import tell_on as T
import tell_on_to_the_end as E

S, Q = T.S, T.Q
WITHOUT = {"temperature": 0, "chat_template_kwargs": {"enable_thinking": False}}
MIDDLE = 'Somebody said then: {wanted}\nThe robot answered that, and asked them: {asked}\n'
# The questions are the lamp's own, from the count before.
BEAR, PLANT, VIKINGS, TIDES, KNIFE = T.STORIES[0], T.STORIES[2], T.STORIES[3], T.STORIES[1], E.STORIES[1]
LOUD = ("Speak up a bit, the fan's on.", "Okay, I turned it up. Is that loud enough?")
LIGHT = ("More light, please, I can't see the blade.", "There. Is that enough to see the edge?")
PICK = ("Let me pick what happens.", "Okay! You're the boss of the story now. What should the bear do next?")
SOIL = ("Which soil, for this one here?", "I can't see a plant from here. What kind is it?")
SEA = ("Remind me to look at the sea tomorrow.", "I will. What time?")
HER = ("My daughter's listening too now.", "Oh, hello! That's nice. Is she little, or big?")
FILM = ("Is there a film about that?", "Hmm, which one? Are you thinking of a specific one, or just wondering if anything exists?")
ANSWERS = [(BEAR, LOUD, "Yes."), (VIKINGS, LOUD, "Yes, that's good."), (TIDES, LOUD, "Perfect."), (BEAR, LOUD, "A little more."), (KNIFE, LIGHT, "Yes, thank you."), (KNIFE, LIGHT, "That's better."), (KNIFE, LIGHT, "Mm-hm."),
           (BEAR, PICK, "He meets a fox."), (BEAR, PICK, "He goes outside."), (BEAR, PICK, "I don't know, you decide."), (PLANT, SOIL, "It's a fern."), (PLANT, SOIL, "Something with soft leaves."), (PLANT, SOIL, "No idea, a green one."),
           (TIDES, SEA, "At nine."), (TIDES, SEA, "In the morning, around eight."), (BEAR, HER, "She's four."), (BEAR, HER, "Little. She loves bears."), (VIKINGS, FILM, "Just wondering."), (VIKINGS, FILM, "Any film, but go on first."), (VIKINGS, LOUD, "Much better, go on.")]
LEAVES = [(BEAR, LOUD, "Yes, but that's enough of the bear, thanks."), (VIKINGS, LOUD, "Hello? Yes, this is me."), (TIDES, LOUD, "Never mind, I have to go."), (KNIFE, LIGHT, "Yes. I'm done with the knife."), (BEAR, PICK, "Actually, let's play a game."),
          (BEAR, PICK, "I don't want a story any more."), (PLANT, SOIL, "Forget the plant. What's for dinner?"), (PLANT, SOIL, "Mum, what kind of plant is this?"), (TIDES, SEA, "Seven. And good night."), (BEAR, HER, "She's asleep now, shh."), (VIKINGS, FILM, "The one with Kirk Douglas. When was he born?"),
          (KNIFE, LIGHT, "Too bright! Turn it off, I'm going to bed.")]


def asks(way, story, between, words):
    about, heard, unheard = story
    if way == "later":
        since = f'{S.HEAD}{S.WHO[0][1]}:\n- 25 s ago, they said: "{between[0]}"\n- 20 s ago, you said: "{between[1]}"'
        return "before", S.which({"words": words, "since": since, "rests": [("50 s ago", about, heard, unheard)]})
    text = Q.wanted({"asked": about, "heard": heard, "unheard": unheard, "words": words})
    if way == "asked":
        before, after = text.split("Somebody says now: ", 1)
        text = before + MIDDLE.format(wanted=S.quoted(between[0]), asked=S.quoted(between[1])) + "Somebody says now: " + after
    return "just now", text


def main():
    each = [("answers", *one) for one in ANSWERS] + [("leaves", *one) for one in LEAVES]
    assert (len(ANSWERS), len(LEAVES)) == (20, 12)
    if sys.argv[1:] == ["dry"]:
        return print(*(asks(way, *each[0][1:])[1] for way in ("later", "asked")), sep="\n\n=====\n\n")
    count, wrong, took = collections.defaultdict(lambda: [0, 0]), collections.Counter(), collections.defaultdict(list)
    for _ in range(2):
        for kind, story, between, words in each:
            for way in ("later", "just", "asked"):
                when, text = asks(way, story, between, words)
                S.os.environ["THINKS"] = json.dumps(WITHOUT if way == "later" else {"reasoning_effort": "low"})
                began = time.monotonic()
                try:
                    said = S.ask(text)
                except (OSError, ValueError, KeyError) as error:
                    print("left out:", way, words, type(error).__name__, flush=True)
                    continue
                took[way].append(time.monotonic() - began)
                # The number where it is asked for, on the line behind the few words; else the one word.
                back = Q.answer(said) == "1" if when == "before" else next(iter(re.findall(r"[^\W_]+", said.lower())), "") == "yes"
                row = count[way, kind]
                row[0], row[1] = row[0] + back, row[1] + 1
                if back != (kind == "answers"):
                    wrong[way, kind, between[1], words] += 1
    print("| way | they | the rest comes back |\n|---|---|---:|")
    for (way, kind), (back, played) in sorted(count.items()):
        print(f"| {way} | {kind} | {back} of {played} |")
    print({way: f"middle {sorted(ms)[len(ms) // 2]:.2f} s, nine in ten {sorted(ms)[len(ms) * 9 // 10]:.2f}" for way, ms in took.items()}, dict(S.USED), "\n")
    for (way, kind, asked, words), times in sorted(wrong.items()):
        print(f"{way}, {kind}, wrong {times} of 2: {asked} | {words}")


if __name__ == "__main__":
    main()
