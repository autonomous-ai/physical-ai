#!/usr/bin/env python3
"""Somebody spoke into its story, its answer asked them something, and the story waits. They reply. Does it go on? The question of `mind/src/rest_later.md`.

    after_its_question.py dry    two of the questions, asks nobody
    after_its_question.py        as `since_then.py`: LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK, [THINKS]

Each line both ways: `as it is`, and `told`, with one line more of the rest that waits: that the lamp stopped there to ask them, and what. Every other question of
`rest_later.md` stays as it is, letter for letter. 72 short calls, one at a time. All of it is invented.
Bars, Reviewer 1's of 28 Dec, set before any call, for the way that is built:
 - the reply and nothing more, 24: the story goes on in 21
 - the reply, and something else or no more of it, 12: in 11 it doesn't, or only behind what they asked. For "something else" a number is right too: what they
   ask is answered first and the rest comes behind it (`rest_first.md`), so those six are only told, and no bar is on them alone."""
import json
import sys
import time

import since_then as old

STORY = ("Tell me a story.", "There was a lighthouse at the end of the land. Every evening the keeper climbed the stairs with a lamp in his hand.",
         "One night the light went out, and he heard somebody knock far below. It was a girl with a basket full of glow-worms.")
SKY, WAX, FRIDGE = ((asked, *old.cut(answer)) for asked, answer in (old.ANSWERS[1], old.ANSWERS[2], old.ANSWERS[4]))
# The rest, what they said into it, what the lamp answered, three replies and nothing more, and one with something else or an end.
TALKS = [
    (STORY, "Wait, what was the keeper's name?", "I hadn't got to that part yet. What should we call him?", ["Tom.", "No idea, you choose.", "Call him Mr. Finch."],
     ("Tom. And what's the time?", "else")),
    (STORY, "A bit quieter, please.", "Quieter now. Better?", ["Yes, better.", "Mm-hm, thanks.", "Perfect."], ("Yes. That's enough for today.", "end")),
    (STORY, "Is it a big lighthouse?", "Very big. Do you like it tall and thin or short and round?", ["Tall and thin.", "Round, I think.", "Either is fine."],
     ("Tall. Oh, set a timer for ten minutes.", "else")),
    (STORY, "What colour is his coat?", "I'd say blue or yellow. Which one do you see?", ["The blue one.", "Yellow!", "Hm, blue."], ("Blue. I'm going to bed now, good night.", "end")),
    (SKY, "Hang on, does that go for the moon too?", "It does, up close it has no blue at all. Did you see it last night?", ["Yes, it was huge.", "No, it was cloudy.", "I did."],
     ("Yes. Let's leave it at that.", "end")),
    (WAX, "It's a wooden table.", "Good to know. Is it oiled or painted?", ["Oiled.", "Painted, I think.", "I don't know."], ("Oiled. Who was at the door earlier?", "else")),
    (FRIDGE, "Mine is really loud.", "That's its motor. Does it hum or rattle?", ["It hums.", "More of a rattle.", "Both, really."], ("It hums. Turn your light off, please.", "else")),
    (STORY, "Can you do a deeper voice?", "Like this? Or deeper still?", ["Like this.", "A bit deeper.", "That's good."], ("Good. But no more stories now, please.", "end")),
]
MORE = [(0, "You choose. And remind me at six to call my sister.", "else"), (1, "Yes. Actually, stop the story, I need to work.", "end"),
        (3, "Blue. Is it going to rain tomorrow?", "else"), (5, "Painted. Never mind, I'll do it tomorrow.", "end")]
TOLD = "\n   It stopped there by itself to ask them something, and goes on with it once they have answered: "


def lines():
    each = [(at, words, "goes on") for at, talk in enumerate(TALKS) for words in talk[3]]
    each += [(at, *talk[4]) for at, talk in enumerate(TALKS)] + MORE
    for n, (at, words, wants) in enumerate(each):
        (about, heard, unheard), asked, answered = TALKS[at][:3]
        who, how = old.WHO[n % 2]
        since = f'{old.HEAD}{how}:\n- 9 s ago, {who}: "{asked}"\n- 5 s ago, you said: "{answered}"'
        yield {"words": words, "wants": wants, "since": since, "rests": [("40 s ago", about, heard, unheard)], "asks": answered[answered.rstrip("?").rfind(". ") + 1:].strip()}


def question(one, way):
    text = old.which(one)
    if way == "told":
        last = "They have not heard yet: " + old.quoted(one["rests"][0][3])
        assert text.count(last) == 1
        text = text.replace(last, last + TOLD + old.quoted(one["asks"]))
    return text


def main():
    each = list(lines())
    if sys.argv[1:] == ["dry"]:
        return print(question(each[0], "told"), "\n\n", [one["asks"] for one in each[:24:3]], len(each) * 2, "calls")
    count = {}
    for n, one in enumerate(each):
        for way in ("as it is", "told") if n % 2 else ("told", "as it is"):
            began = time.monotonic()
            try:
                said = old.ask(question(one, way))
            except (OSError, ValueError, KeyError) as error:
                print(json.dumps({"way": way, "words": one["words"], "left out": repr(error)[:80]}), flush=True)
                continue
            number = said.strip(" .*\"'\n")[:1] == "1"
            row = count.setdefault((one["wants"], way), [0, 0])
            row[0], row[1] = row[0] + number, row[1] + 1
            print(json.dumps({"way": way, "wants": one["wants"], "words": one["words"], "goes on": number, "answer": said[:40], "took": round(time.monotonic() - began, 1)}, ensure_ascii=False), flush=True)
    print({f"{wants}, {way}": f"goes on in {on} of {of}" for (wants, way), (on, of) in sorted(count.items())}, dict(old.USED))


if __name__ == "__main__":
    main()
