#!/usr/bin/env python3
"""As `after_its_question.py`, with the other question: `mind/src/rest.md`, that of an answer cut just now, and `rest_first.md` beside it.

    it_goes_on.py dry | it_goes_on.py      the same surroundings; 108 short calls, one at a time

`rest_later.md` was made for somebody who had turned to something else, and says "none" where it isn't sure: told that the lamp had stopped to ask, it brought the story
back in 11 of 24 replies (`2206-2352`). But here the lamp set the story aside, and nobody else did. So the reply is put to the two questions of an answer that was just cut:
does it go on, and what comes before that? With one line more, that the lamp has answered them since and asked something. Nothing else of either is changed, and without that
line both are as they are for every other line.

`seen` are the 36 lines of that count. `new` are 36 that nobody has asked a model yet, on stories and questions of their own.
Bars, Reviewer 1's, set before any call, and each of `seen` and `new` has to hold them by itself:
 - the reply and nothing more, 24: it goes on in 21
 - "that's enough" with it, or a new wish, 12: for an end it doesn't go on; a new wish may, where `rest_first.md` says "first". Together right in 11
`rest_first.md` is asked of `new` alone. For a reply and nothing more, "again" would lose the rest: in at most 2 of 24."""
import json
import sys
import time

import after_its_question as before
import since_then as old

MIND = old.HERE.parents[2] / "crates/mind/src"
WANTED, FIRST = ((MIND / name).read_text(encoding="utf-8").rstrip() for name in ("rest.md", "rest_first.md"))
SINCE = "\nSince then it has answered what they said, and asked them: "
OWL = ("Tell me something about owls.", "An owl can turn its head almost all the way round. Its eyes can't move at all,", "so the whole head has to do it. And its feathers make no sound when it flies.")
SOUP = ("How do I make onion soup?", "Slice the onions thin and let them go brown slowly. That takes half an hour,", "and it's where the taste comes from. Then pour stock on it, and let it simmer.")
BOAT = ("Tell me a bedtime story.", "A small boat lived at the end of the pier. It had never been out farther than the red buoy.", "One morning the rope was loose, and the boat thought: now or never. It went past the buoy, and nobody called it back.")
ROME = ("Why did Rome have so many roads?", "First of all for the soldiers, so they could get anywhere fast.", "Then the traders used them, and the letters. Some of them are still under the streets of today.")
TALKS = [
    (OWL, "Do they live around here?", "Some do, in old trees and barns. Have you ever heard one at night?", ["Once, at my gran's.", "Never.", "I think so, yes."], ("Never. Okay, that's all I wanted.", "end")),
    (SOUP, "A bit louder, please.", "Like this? Is that loud enough?", ["Yes, that's fine.", "Loud enough.", "Good."], ("Yes. How long is my timer?", "else")),
    (BOAT, "What's the boat called?", "It has no name yet. Do you want to give it one?", ["Let's call it Pip.", "No, it's fine without.", "Um, Seagull."], ("Pip. I'm so tired, let's stop here.", "end")),
    (ROME, "Were they straight?", "As straight as they could be. Have you walked on one?", ["In Italy, once.", "No, not yet.", "Maybe, I'm not sure."], ("No. Can you make the light warmer?", "else")),
    (BOAT, "Slower, please.", "Okay. Is this better?", ["Much better.", "Yes, thanks.", "Uh-huh."], ("Yes. I'll sleep now.", "end")),
    (SOUP, "I only have red onions.", "Those work as well, it gets a bit sweeter. Do you like it sweet?", ["I do.", "Not really.", "A little."], ("I do. Remind me to buy bread tomorrow.", "else")),
    (OWL, "My niece loves them.", "Then she has good taste. How old is she?", ["Seven.", "She's four.", "Nine next week."], ("Seven. Hang on, the doorbell.", "end")),
    (BOAT, "Is it a rowing boat or a sailing boat?", "You can decide. Which one do you like more?", ["Sailing.", "A rowing boat.", "I can't decide."], ("Sailing. What day is it today?", "else")),
]
MORE = [(0, "Once. Tell me about foxes instead.", "end"), (3, "In Italy. Set a timer for five minutes, will you?", "else"), (5, "Not really. Forget the soup, I'll order pizza.", "end"),
        (6, "Seven. How do you spell owl?", "else")]


def each(talks, more):
    lines = [(at, words, "goes on") for at, talk in enumerate(talks) for words in talk[3]] + [(at, *talk[4]) for at, talk in enumerate(talks)] + more
    for at, words, wants in lines:
        (about, heard, unheard), _, answered = talks[at][:3]
        yield {"about": about, "heard": heard, "unheard": unheard, "words": words, "wants": wants, "asks": answered[answered.rstrip("?").rfind(". ") + 1:].strip()}


def question(text, one):
    """As `rest.rs`, `ask`, fills it, with the one line more behind what they haven't heard."""
    for place in ("about", "heard", "unheard", "words"):
        told = old.quoted(one[place]) + (SINCE + old.quoted(one["asks"]) if place == "unheard" else "")
        assert text.count("{" + place + "}") == 1
        text = text.replace("{" + place + "}", told)
    return text


def main():
    sets = {"seen": list(each(before.TALKS, before.MORE)), "new": list(each(TALKS, MORE))}
    if sys.argv[1:] == ["dry"]:
        return print(question(WANTED, sets["new"][0]), "\n", {name: [sum(one["wants"] == wants for one in some) for wants in ("goes on", "end", "else")] for name, some in sets.items()}, len(set(old.quoted(one["words"]) for some in sets.values() for one in some)))
    count = {}
    for name, some in sets.items():
        for one in some:
            began = time.monotonic()
            try:
                on = old.ask(question(WANTED, one)).strip(" .*\"'\n").lower()[:3] == "yes"
                first = old.ask(question(FIRST, one)).strip(" .*\"'\n").lower() if name == "new" else ""
            except (OSError, ValueError, KeyError) as error:
                print(json.dumps({"set": name, "words": one["words"], "left out": repr(error)[:80]}), flush=True)
                continue
            right = {"goes on": on, "end": not on, "else": not on or not first or first.startswith("first")}[one["wants"]]
            row = count.setdefault((name, "goes on" if one["wants"] == "goes on" else "end or else"), [0, 0, 0])
            for at, add in enumerate((right, 1, first.startswith("again"))):
                row[at] += add
            print(json.dumps({"set": name, "wants": one["wants"], "words": one["words"], "goes on": on, "first": first[:12], "right": right, "took": round(time.monotonic() - began, 1)}, ensure_ascii=False), flush=True)
    print({f"{name}, {what}": f"{right} of {of}, again {again}" for (name, what), (right, of, again) in count.items()}, dict(old.USED))


if __name__ == "__main__":
    main()
