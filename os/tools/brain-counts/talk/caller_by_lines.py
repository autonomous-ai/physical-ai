#!/usr/bin/env python3
"""Does the mind find the caller's words in a noisy room, line by line? As the lamp does it: asked again as each sentence comes, until it
gives the caller's words or everybody is quiet. (#13006, 8119416492, 2: the count before took each asking by itself.)

    caller_by_lines.py dry     sends nothing
    LOOK_READ_URL=... LOOK_READ_KEY=... python3 -I caller_by_lines.py     at most 92 calls, one at a time, at most 500 tokens an answer
    ... caller_by_lines.py named     the second count, at most 89 calls (below)

Twelve calls with others' talk around them, none of them seen before this count; in four the reader wrote the name wrong. Each two ways:
  unknown    nothing is known of the voices
  different  the hearing knows that the newest voice isn't the caller's (`voices/whose`)
Right: the caller's words, no more and no less, at whichever sentence. Wrong: other words. Never: not cut when all have finished.
`alone`: six people who go on by themselves. Anything cut is wrong.
Bar, before any run: 10 of 12 right without the voices, nothing wrong; alone 6 of 6.
The first count (27 Dec, 18:50): the name read right 8 of 8 lines, read wrong 0 of 4, and once "Hey, Lynn." was cut out alone.
`named`: twelve other lines, in eight the name is read wrong, two ways:
  today     as the words were read
  named     the word where the sound was the name stands in the question as "Lamp" (for_me.rs `its_name`); the cut counts in the words as read
and the six alone with a misread name, asked `named`. Bar, before any run: named 10 of 12 right, none wrong; alone 6 of 6.
The question is the product's (mind/src/caller_words.md) and its answer is read as `caller_words` reads it: what can't be read is no
answer, and the lamp asks again with the next sentence."""

import importlib.util
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SPEC = importlib.util.spec_from_file_location("caller_in_noise", os.path.join(HERE, "caller_in_noise.py"))
ONE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(ONE)
# Before the call, the caller's words, what others say after, a sentence each.
CALLS = [
    ("Is the dog out?", "Hey, Lamp. How far is it to the moon?", ["Yes, since ten.", "Then let him in.", "He's at the back door."]),
    ("", "Hey, Lamp. What's the French word for bread?", ["Mind the step.", "I saw it, thanks."]),
    ("We need more plates. There are four in the cupboard.", "Hey, Lamp. Set a timer for eight minutes.", ["Four won't do.", "Then wash the others."]),
    ("I told her to be here at six.", "Hey, Lamp. Is it going to rain tonight?", ["She's never on time.", "No, she isn't."]),
    ("", "Hey, Lamp. How do you spell necessary?", ["Where are the scissors?", "In the drawer.", "Which one?"]),
    ("Did he call? No, he wrote.", "Hey, Lamp. Turn the light down a bit.", ["What did he write?", "That he's late."]),
    ("The oven is hot.", "Hey, Lamp. What's fifteen percent of eighty?", ["Shall I put it in?", "Yes, please."]),
    ("", "Hey, Lamp. Who painted the Mona Lisa?", ["Pass me the towel.", "Here, catch."]),
    ("Are you coming with us?", "Hey, Lynn. What day is the fourteenth?", ["I have to work.", "What a pity."]),
    ("", "Hey, man. How long do I cook rice?", ["The bus leaves at five.", "Then hurry up."]),
    ("My shoes are wet.", "Halen. Wake me at seven tomorrow.", ["Put them by the heater.", "Good idea."]),
    ("Somebody parked in front of the gate.", "Hey, ma'am. What's the tallest mountain in Europe?", ["Is it the blue car?", "No, the van."]),
]
ALONE = [
    ("Right, what else.", "Hey, Lamp. Remind me to call the bank.", ["Tomorrow at nine.", "No, better at ten."]),
    ("", "Hey, Lamp. What can I cook with leeks?", ["I have eggs, too.", "And some cheese."]),
    ("Oh, this heat.", "Hey, Lamp. How warm is it outside?", ["I want to go for a run.", "Or is it too hot?"]),
    ("", "Hey, Lamp. Tell me about owls.", ["Do they really turn their heads all the way round?"]),
    ("Now where was I?", "Hey, Lamp. Write this down.", ["Milk, butter, flour.", "And yeast."]),
    ("", "Hey, Lynn. What's seven times eight?", ["And seven times nine?"]),
]


MISREAD = [
    ("The kettle's on.", "Hey, Liam. What's nine times fourteen?", ["Do you want sugar?", "Just milk."]),
    ("", "Painland. What's the capital of Norway?", ["Close the fridge.", "Sorry."]),
    ("I can't find my keys.", "Game lane. How many grams are in a pound?", ["Look in your coat.", "They aren't there."]),
    ("Did you feed the cat?", "Hey, Len. Set an alarm for half past six.", ["Twice already.", "Poor thing."]),
    ("", "Finland. How long does pasta take?", ["The door is open.", "I'll get it.", "Thanks."]),
    ("They moved to the coast.", "Hey, mum. What's a good name for a parrot?", ["Lucky them.", "They hate it."]),
    ("", "Hello, land. Make the light green.", ["Who left this here?", "Not me."]),
    ("Turn left at the church. No, right.", "Hey, Lem. Who wrote Moby Dick?", ["Are you sure?", "Quite sure."]),
    ("My back hurts.", "Hey, Lamp. What time is it in Tokyo?", ["Then sit down.", "In a minute."]),
    ("", "Hey, Lamp. How do you say thank you in Greek?", ["Is that my cup?", "No, mine."]),
    ("She said Tuesday. Or Wednesday?", "Hey, Lamp. Cancel the timer.", ["Ask her again.", "I did."]),
    ("", "Hey, Lamp. What's the longest river in Asia?", ["You're standing on my foot.", "Oh, sorry."]),
]
MISREAD_ALONE = [
    ("", "Hey, Liam. Play something quiet.", ["Piano, maybe.", "Not too long."]),
    ("Let me think.", "Hey, man. What do I need for pancakes?", ["I've got flour.", "And two eggs."]),
    ("", "Painland. Wake me at six.", ["No, make that seven."]),
    ("What a day.", "Hey, Lynn. Tell me something nice.", ["Something about the sea."]),
    ("", "Halen. How far is Rome from here?", ["By car, I mean."]),
    ("One more thing.", "Hey, Len. Write down the number.", ["Four four one.", "Two nine."]),
]


def its_name(words, at):
    """As for_me.rs `its_name`: where the name sounded, and the words as they are asked about."""
    bare = lambda n: re.sub(r"^\W+|\W+$", "", words[n]).lower() if 0 <= n < len(words) else ""
    for near in (at, at + 1, at - 1):
        if bare(near) == "lamp":
            return near, words
    if bare(at) in ("hey", "hi", "hello") and at + 1 < len(words):
        at += 1
    marks = re.sub(r"^\W*[\w'’]*", "", words[at])
    return at, words[:at] + ["Lamp" + marks] + words[at + 1:]


def askings(before, theirs, after):
    """As the line grows: the words, and at which of them the name sounded."""
    begins = len(before.split())
    for more in range(len(after) + 1):
        words = f"{before} {theirs} {' '.join(after[:more])}".split()
        yield more, words, begins + words[begins].startswith("Hey"), (begins, begins + len(theirs.split()))


def told_voices(text, way):
    return text if way != "different" else text.replace("the latest voice is unknown", "the latest voice is different")


def follow(before, theirs, after, way):
    """(how it came out, after how many sentences of others, the words cut)."""
    for more, words, at, want in askings(before, theirs, after):
        ONE.voices = (lambda text: text) if more == 0 else (lambda text: told_voices(text, way))
        place, asked = its_name(words, at) if way == "named" else (at, words)
        try:
            answer = ONE.ask(asked, place)
            got = ONE.cut(answer, asked, place)
            if got == "not its words":
                got = ONE.cut(answer, words, place)
        except (ValueError, KeyError, TypeError, AttributeError):
            print(f"      can't be read: {answer!r}")
            continue
        if isinstance(got, tuple):
            return ("right" if got == want and after and more else "wrong"), more, " ".join(words[got[0]:got[1]])
    return "never", len(after), ""


def main(argv):
    second = "named" in argv
    calls, alone, ways = (MISREAD, MISREAD_ALONE, ("today", "named")) if second else (CALLS, ALONE, ("unknown", "different"))
    if "dry" in argv:
        most = 2 * sum(len(after) + 1 for *_, after in calls) + sum(len(after) + 1 for *_, after in alone)
        print(f"at most {most} calls, {len(calls)} lines two ways and {len(alone)} alone")
        return
    total = {}
    for way in ways:
        for before, theirs, after in calls:
            how, more, cut = follow(before, theirs, after, way)
            total.setdefault(way, []).append((how, more))
            print(f"{way:10}{how:6} after {more} | {theirs} | {cut if how != 'right' else ''}", flush=True)
    for before, theirs, after in alone:
        how, more, cut = follow(before, theirs, after, "named" if second else "unknown")
        total.setdefault("alone", []).append(("right" if how == "never" else "wrong", more))
        print(f"{'alone':10}{'right' if how == 'never' else 'wrong':6} | {theirs} {' '.join(after)} | {cut}", flush=True)
    print("\n| | right | wrong | never | cut after one sentence of others |\n|---|---:|---:|---:|---:|")
    for way, all_of in total.items():
        n = [sum(how == one for how, _ in all_of) for one in ("right", "wrong", "never")]
        soon = sum(how == "right" and more == 1 for how, more in all_of) if way != "alone" else "–"
        print(f"| {way} | {n[0]} of {len(all_of)} | {n[1]} | {n[2]} | {soon} |")
    print(f"calls {ONE.used[0]}, tokens in {ONE.used[1]}, out {ONE.used[2]}")


if __name__ == "__main__":
    main(sys.argv[1:])
