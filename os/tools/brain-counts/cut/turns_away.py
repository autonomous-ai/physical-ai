#!/usr/bin/env python3
"""The lamp asks somebody something in the middle of its story and tells on over it, then "Okay, go on." gets "Go on where? The story's done" (three evenings of 29 Dec, #13080). If the rest waits
for their next line, that line has to bring it back: `after_its_own_question.py` had 35 of 40 back with a bar of 37, and 4 of 24 unwanted with a bar of 1.

    turns_away.py dry | turns_away.py      as `tell_on.py`; 68 lines, twice: 136 calls of the model that thinks first, one at a time

That one asked `rest.md`, "should it go on?", as if nobody knew. But they had said so one line before: only behind a yes to that question is the talk told that the rest follows. So here that stands as known,
and it is asked the other way round, whether this line turns away (`turns_away.md`).

- `known`  the 32 lines of that count, which this wording was written in sight of: no bar
- `new`    20 lines that answer the lamp or listen on, 16 that turn away, on other stories and other questions, written before any call

Bars, set before any call, for `new` alone: the rest comes back in 38 of 40 or more, and unwanted in at most 1 of 32. Either missed: it isn't built, and I don't come back to it."""
import collections
import json
import re
import sys
import time

import after_its_own_question as A
import tell_on_to_the_end as E

S, HERE = A.S, A.Q.HERE
TURNS = (HERE / "turns_away.md").read_text(encoding="utf-8").rstrip()
BEES, KNIFE, SOCK, DESERT = E.STORIES
KEEPER = ("Tell me a story about a lighthouse.", "There was a lighthouse on a rock, and its keeper had a cat that was afraid of the sea. Every evening they", "climbed the stairs together and lit the lamp. One night the light went out, and the cat was the first to see the ship.")
NAME = ("Give the keeper a name.", "Good idea. What should we call him?")
WARM = ("Make your light warmer for this.", "There, like a candle. Is that the colour you meant?")
SLOW = ("Not so fast, please.", "Sorry! Is this better?")
NOTE = ("Can you write that down for me?", "I can keep it. Under what name?")
MINE = ("I've got a ceramic one.", "Then it's a bit different. Is it chipped, or only dull?")
SON = ("My son wants to choose the ending.", "Lovely! Does he like it funny or spooky?")
ALARM = ("Oh, and wake me tomorrow.", "Gladly. At what time?")
SURE = ("Is that really true about the bees?", "It is. Do you want to know who found it out?")
ANSWERS = [(KEEPER, NAME, "Thomas."), (KEEPER, NAME, "Call him Old Ben."), (KEEPER, NAME, "Hm, no idea."), (KEEPER, NAME, "You choose."), (KEEPER, WARM, "Yes, lovely."), (SOCK, WARM, "A bit more orange."), (SOCK, SLOW, "Yes."), (DESERT, SLOW, "Much."), (BEES, SLOW, "Even slower."),
           (KNIFE, NOTE, "Knives."), (KNIFE, NOTE, "Kitchen things, I guess."), (KNIFE, MINE, "Only dull."), (KNIFE, MINE, "It's got a tiny chip."), (SOCK, SON, "Spooky!"), (KEEPER, SON, "He says funny."), (SOCK, SON, "Both."), (DESERT, ALARM, "Half past six."), (BEES, ALARM, "The same as today."),
           (BEES, SURE, "No, no, go on."), (BEES, SURE, "Sure, who?")]
AWAY = [(KEEPER, NAME, "It doesn't matter, I have to go."), (KEEPER, NAME, "Thomas! Thomas, dinner's ready!"), (KEEPER, WARM, "Yes. I think I'll sleep now."), (SOCK, WARM, "It's fine. What's on my list for tomorrow?"), (SOCK, SLOW, "Yes, but let's stop here."), (DESERT, SLOW, "Shh, quiet now, the baby."),
        (KNIFE, NOTE, "Never mind, I found a video."), (KNIFE, MINE, "Oh, I'll just buy a new one, forget it."), (KNIFE, MINE, "Mum, is our knife chipped?"), (SOCK, SON, "He's run off. Play some music."), (KEEPER, SON, "He's asleep already. Good night."), (DESERT, ALARM, "At seven. That's all for today."),
        (BEES, ALARM, "Eight. And now tell me about whales instead."), (BEES, SURE, "No, that was enough about bees."), (BEES, SURE, "No. Hello, Anna? Can you hear me?"), (DESERT, SLOW, "I'd rather hear something else.")]


def asked(story, between, words):
    text, left = "", TURNS
    for place, said in zip(("{about}", "{heard}", "{unheard}", "{wanted}", "{asked}", "{words}"), (*story, *between, words)):
        before, left = left.split(place, 1)
        text += before + S.quoted(said)
    return text + left


def main():
    each = [(of, kind, *one) for of, answers, away in (("known", A.ANSWERS, A.LEAVES), ("new", ANSWERS, AWAY)) for kind, some in (("answers", answers), ("turns away", away)) for one in some]
    assert (len(ANSWERS), len(AWAY), len(each)) == (20, 16, 68) and len({one[3:] for one in each}) == 68
    if sys.argv[1:] == ["dry"]:
        return print(asked(*each[32][2:]))
    S.os.environ["THINKS"] = json.dumps({"reasoning_effort": "low"})
    count, wrong, took = collections.defaultdict(lambda: [0, 0]), collections.Counter(), []
    for _ in range(2):
        for of, kind, story, between, words in each:
            began = time.monotonic()
            try:
                said = S.ask(asked(story, between, words))
            except (OSError, ValueError, KeyError) as error:
                print("left out:", words, type(error).__name__, flush=True)
                continue
            took.append(time.monotonic() - began)
            # Only a plain no brings it back: whatever else is said, it is kept.
            back = next(iter(re.findall(r"[^\W_]+", said.lower())), "") == "no"
            row = count[of, kind]
            row[0], row[1] = row[0] + back, row[1] + 1
            if back != (kind == "answers"):
                wrong[of, kind, between[1], words] += 1
    print("| lines | they | the rest comes back |\n|---|---|---:|")
    for (of, kind), (back, played) in count.items():
        print(f"| {of} | {kind} | {back} of {played} |")
    took.sort()
    print(f"\n{took[len(took) // 2]:.2f} s in the middle, {took[len(took) * 9 // 10]:.2f} nine in ten", dict(S.USED), "\n")
    for (of, kind, question, words), times in sorted(wrong.items()):
        print(f"{of}, {kind}, wrong {times} of 2: {question} | {words}")


if __name__ == "__main__":
    main()
