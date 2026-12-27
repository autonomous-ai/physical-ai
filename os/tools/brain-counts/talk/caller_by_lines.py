#!/usr/bin/env python3
"""Does the mind find the caller's words in a noisy room, line by line? As the lamp does it: asked again as each sentence comes, until it
gives the caller's words or everybody is quiet. (#13006, 8119416492, 2: the count before took each asking by itself.)

    caller_by_lines.py dry     sends nothing
    LOOK_READ_URL=... LOOK_READ_KEY=... python3 -I caller_by_lines.py     at most 92 calls, one at a time, at most 120 tokens an answer

Twelve calls with others' talk around them, none of them seen before this count; in four the reader wrote the name wrong. Each two ways:
  unknown    nothing is known of the voices
  different  the hearing knows that the newest voice isn't the caller's (`voices/whose`)
Right: the caller's words, no more and no less, at whichever sentence. Wrong: other words. Never: not cut when all have finished.
`alone`: six people who go on by themselves. Anything cut is wrong.
Bar, before any run: 10 of 12 right without the voices, nothing wrong; alone 6 of 6.
The question is the product's (mind/src/caller_words.md) and its answer is read as `caller_words` reads it: what can't be read is no
answer, and the lamp asks again with the next sentence."""

import importlib.util
import os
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


def askings(before, theirs, after):
    """As the line grows: the words, and at which of them the name sounded."""
    begins = len(before.split())
    for more in range(len(after) + 1):
        words = f"{before} {theirs} {' '.join(after[:more])}".split()
        yield more, words, begins + words[begins].startswith("Hey"), (begins, begins + len(theirs.split()))


def told_voices(text, way):
    return text if way == "unknown" else text.replace("the latest voice is unknown", "the latest voice is different")


def follow(before, theirs, after, way):
    """(how it came out, after how many sentences of others, the words cut)."""
    for more, words, at, want in askings(before, theirs, after):
        ONE.voices = (lambda text: text) if more == 0 else (lambda text: told_voices(text, way))
        try:
            answer = ONE.ask(words, at)
            got = ONE.cut(answer, words, at)
        except (ValueError, KeyError, TypeError, AttributeError):
            print(f"      can't be read: {answer!r}")
            continue
        if isinstance(got, tuple):
            return ("right" if got == want and after and more else "wrong"), more, " ".join(words[got[0]:got[1]])
    return "never", len(after), ""


def main(argv):
    if argv == ["dry"]:
        calls = 2 * sum(len(after) + 1 for *_, after in CALLS) + sum(len(after) + 1 for *_, after in ALONE)
        print(f"at most {calls} calls, {len(CALLS)} lines two ways and {len(ALONE)} alone")
        return
    total = {}
    for way in ("unknown", "different"):
        for before, theirs, after in CALLS:
            how, more, cut = follow(before, theirs, after, way)
            total.setdefault(way, []).append((how, more))
            print(f"{way:10}{how:6} after {more} | {theirs} | {cut if how != 'right' else ''}", flush=True)
    for before, theirs, after in ALONE:
        how, more, cut = follow(before, theirs, after, "unknown")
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
