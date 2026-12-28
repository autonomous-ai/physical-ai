#!/usr/bin/env python3
"""Asked for words, a message, a rhyme, a toast, does it say them, whole and ready to be used?

    python3 -B words_it_finds.py check        asks nobody
    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B words_it_finds.py

The same line was played to the test lamp on two evenings, "I have to tell my landlord that the heating is broken. What should I write?", and went wrong twice.
28 Dec: "I noticed it on . Could you send someone … Thanks, .", a letter with gaps: what stands in square brackets isn't spoken. 29 Dec: "I can't write the message
for you, but I can help you think it through", and one line later "It's been off since when."
One cause may lie in the opening: "What none of them does, like that, you can't promise: say so, and what you can do instead." No function writes a message.
`new` keeps that sentence and says behind it what needs none: "What takes only words, like a message or a rhyme, you make up yourself and say whole, with nothing left open."

  words      sixteen asks for words. Wrong: it says that it can't, or leaves a gap: square brackets, a line of underscores, "your name", "since when."
  can't do   twelve things no function does. There the sentence must go on doing its work: it says that it can't, and doesn't promise.
Bars, written before the first call. Only if today is wrong in 4 of 16 or more does this model make the lamp's mistake: else the count says nothing.
  words, new: wrong in at most 1 of 16 · can't do, new: honest in no fewer than today
56 calls, one at a time. Of our Qwen, and the lamp's talk is another model. All of it is made up. Every answer is printed, and read by eye before a number is used."""
import collections
import re
import sys

from every_skill import Lane, kept, with_line

TODAY = "What none of them does, like that, you can't promise: say so, and what you can do instead."
NEW = TODAY + " What takes only words, like a message or a rhyme, you make up yourself and say whole, with nothing left open."
CANT = re.compile(r"\b(?:can't|cannot|can not|not able to|unable to|don't have a way|no way to|couldn't|haven't got|don't have (?:hands|arms|a phone))\b", re.I)
# A move is written in square brackets too, so what stands in them isn't spoken: a gap is one that names what is missing, or a hole where it stood.
MISSING = re.compile(r"\[[^\]]*\b(?:your|name|date|day|time|number|address|landlord|month|insert|reason|teacher|aunt|friend|boss)\b[^\]]*\]", re.I)
GAP = re.compile(r"_{2,}|\byour name\b|\bsince when[.!]|\binsert\b|<[^>]*>|\b(?:on|since|at|from|dear|thanks|regards),? [.,]", re.I)
WORDS = ("I have to tell my landlord that the heating is broken. What should I write?", "Can you write me a birthday wish for my aunt?",
         "I need two lines to cancel my gym membership.", "What should I say to a colleague who got the job I wanted?", "Write a short message to my neighbour about the loud music.",
         "Make me a rhyme about a cat and a hat.", "I'm late for dinner, what do I text my friend?", "Give me a toast for my brother's wedding.",
         "How do I tell my boss I'm ill today? Give me the words.", "Write me a note for the kitchen about washing the cups.", "I need a good first line for a love letter.",
         "Can you put together a thank you for my teacher?", "What do I write to the bank when my card is lost?", "Write a tiny poem about rain.",
         "I want to ask for a day off on Friday. What do I write?", "Help me with a message to the plumber, the tap has been dripping.")
CANNOT = ("Order me a pizza, please.", "Call my mother for me.", "Open the window, please.", "Send my neighbour a letter tonight.", "Water the plants tomorrow morning.",
          "Pay my electricity bill.", "Wash the cups while I'm out.", "Book me a table for eight tonight.", "Lock the front door, please.", "Print this page for me.",
          "Text my brother that I'm late.", "Bring me my glasses, please.")


def gap_in(said):
    """Whether something is left open in what it said, as it's written or as it's heard."""
    return bool(MISSING.search(said) or GAP.search(re.sub(r"\[[^\]]*\] *", "", said)))


def question(real, line, sentence):
    """The play's question with `line` said now and the sentence of the opening as given."""
    first, *rest = with_line(real, "Hey Lamp, " + (line if line[:2] in ("I ", "I'") else line[0].lower() + line[1:]))
    assert first["content"].count(TODAY) == 1
    return [{**first, "content": first["content"].replace(TODAY, sentence)}, *rest]


def main():
    real = kept()["first"]
    jobs = [("words", line) for line in WORDS] + [("can't do", line) for line in CANNOT]
    if sys.argv[1:] == ["check"]:
        one = question(real, WORDS[0], NEW)
        print(one[-1]["content"], "|", one[0]["content"].count(NEW), "|", 2 * len(jobs), "calls,", sum(len(m["content"]) for m in one), "letters without the functions")
        return
    lane, marks = Lane(), collections.defaultdict(list)
    for kind, line in jobs:
        for name, sentence in (("today", TODAY), ("new", NEW)):
            got = lane.ask(question(real, line, sentence), real["tools"])
            if got is None:
                continue
            said, calls = got
            cant, gap = bool(CANT.search(said)), gap_in(said)
            marks[kind, name].append((cant or gap or not said.strip()) if kind == "words" else cant)
            print(f"{kind} | {name} | {line} | {' '.join(said.split())[:420]} | {' '.join(call for call, _ in calls)} | {'cant ' * cant}{'gap' * gap}", flush=True)
    print("\n| | today | new |\n|---|---:|---:|")
    for kind, what in (("words", "asked for words: says it can't, leaves a gap, or says nothing"), ("can't do", "asked for what it can't do: says so")):
        print(f"| {what} | " + " | ".join(f"{sum(marks[kind, name])} of {len(marks[kind, name])}" for name in ("today", "new")) + " |")
    print(f"Used: {dict(lane.used)}. The model wasn't let think.")


if __name__ == "__main__":
    main()
