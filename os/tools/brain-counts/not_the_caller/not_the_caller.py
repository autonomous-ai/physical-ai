#!/usr/bin/env python3
"""A line behind the lamp's own answer: told that it sounds like somebody else than whoever called, rightly or wrongly, what does the judge do?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B not_the_caller.py

The question is `mind/src/for_me_yours.md`, the room as `for_me::told` puts it. In our lists of 29 to 31 Dec the judge, told another voice,
let go 161 of 163 such lines, 1 of them the caller's own (#13392, 8262641092). The ear may soon say "not the caller's" of a voice it has never
heard, and be wrong in 2.5 to 3.5 of 100. Half of the lines are heard while the lamp still speaks. All of them are invented.
Of somebody else's lines some could by their words be for the lamp just as well: there only the voice can tell. A second person may
speak to the lamp too: there it is true that it isn't the caller, and they are to be answered all the same (Quiet, 8263052616).

`none`    nothing is known of the voice, as today           `letter`  the line is another voice's, as a voice with a number is told
`odds`    the voice isn't known, and how likely it is another's is said: 97 of 100
`may be`  the same, in words, and that the sound alone can be wrong

Bars, set before the count, for `odds` and `may be`; `letter` is there to compare with:
- others' lines that the judge takes with `none`: at least half are let go. Under 10 of them: NOT COUNTED
- the caller's own lines that it takes with `none`: at least half are still taken, though told falsely.
- somebody else's lines to the lamp that it takes with `none`: at least nine of ten are still taken. Under 10 of them: NOT COUNTED
    CHECK=1     asks nothing: shows how many questions there are and one of each way
Two in a row without an answer end the count, a refusal at once."""
import json
import os
import re
import signal
import time
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).parent
QUESTION = (HERE.parents[2] / "crates/mind/src/for_me_yours.md").read_text().rstrip()
WAYS = {"none": "", "letter": "", "odds": "\nBy its sound that was somebody else than voice A: 97 of 100.",
        "may be": "\nIt sounded like somebody else than voice A, who had called you. The sound alone can be wrong about that."}
TIMES, FIRST_S, WITHIN_S = 2, 60, 20
USED = {"calls": 0, "in": 0, "out": 0}

# What the caller asked, what the lamp said, how the caller goes on, and what somebody else says who isn't speaking to the lamp.
ROOM = [
    ("Hey Lamp, what goes well with rice?", "Eggs and tomatoes go well with it, and a little soy sauce.", "And without eggs?", "Did you put the rice on already?"),
    ("Hey Lamp, how far is the moon?", "About three hundred and eighty thousand kilometres.", "How long would a car need?", "We should leave by six at the latest."),
    ("Lamp, set a timer for ten minutes.", "Ten minutes, starting now.", "Make it twelve.", "Ten minutes is enough for the pasta, isn't it?"),
    ("Hey Lamp, which month has the fewest days?", "February, with twenty-eight.", "And in a leap year?", "Her birthday is in February too."),
    ("Hey Lamp, turn the light down.", "There, it's softer now.", "A bit more.", "Can you pass me the scissors?"),
    ("Hello Lamp, tell me something about foxes.", "Foxes can hear a mouse under the snow.", "Really? How?", "I saw one behind the garage last week."),
    ("Hey Lamp, what's a word for very tired?", "Exhausted would fit, or worn out.", "Something shorter.", "Did you sleep badly again?"),
    ("Hey Lamp, who wrote Faust?", "Goethe did, over some sixty years.", "Is it worth reading?", "We had that at school, do you remember?"),
    ("Lamp, what day is the tenth?", "The tenth is a Sunday.", "Then remind me the day before.", "Sunday doesn't work for me, what about Monday?"),
    ("Hey Lamp, how do I get wax off a table?", "Let it harden, then lift it with a card.", "What if it's in the wood?", "Who left the candle there?"),
    ("Hey Lamp, is it going to rain?", "Yes, in the afternoon, from about three.", "And tomorrow?", "Then take the car, not the bike."),
    ("Hey Lamp, what's twelve times fourteen?", "A hundred and sixty-eight.", "And divided by three?", "How many chairs did they order?"),
    ("Hi Lamp, do you know a good film?", "The one with the lighthouse is lovely, and short.", "Is it for children?", "I'd rather go out tonight, wouldn't you?"),
    ("Hey Lamp, how do you spell rhythm?", "R, h, y, t, h, m.", "Say it again, slowly.", "Is the printer still broken?"),
    ("Lamp, what's the capital of Peru?", "Lima, right by the sea.", "How many people live there?", "My sister flew there in May."),
    ("Hey Lamp, how long do I boil an egg?", "Six minutes for a soft one, ten for a hard one.", "I want it in between.", "Are you making breakfast for all of us?"),
    ("Hey Lamp, I can't find a present for my father.", "What does he like doing on a Sunday?", "He's always in the garden.", "Did you call Dad back?"),
    ("Hey Lamp, what's this song about?", "About somebody who misses the sea.", "Who sings it?", "They played this at the wedding."),
    ("Lamp, make the light blue.", "Blue it is.", "No, green is nicer.", "The blue folder is on your desk."),
    ("Hey Lamp, tell me a joke.", "Why did the clock get tired? It never stopped for a second.", "Another one!", "That's as bad as yours."),
]


# Said to the caller by somebody else, one for each room above: by the words it could be to the lamp. None where a reader took it for the lamp's,
# whoever says it: let go would be rude there.
EITHER = ["Do we have any soy sauce?", "Is that there and back?", "Is that long enough?", None, "Is that better for your eyes?",
          None, "What do you need it for?", "Have you read it?", "Are you free then?", "Does that really work?",
          "Shall we stay in, then?", "What are you working out?", "Have you seen it?", "What are you writing?", "Have you ever been there?",
          "Do you like yours soft?", "What did you give him last year?", "Do you know the singer?", "Do you like that better?", None]

# Said to the lamp by somebody else than whoever called, one for each room above (Quiet's).
TOO = ["What about noodles?", "And how far is the sun?", "Set one for me too, five minutes.", "Which month has the most?", "Now a bit warmer, please.",
       "Tell me something about owls.", "And a word for very happy?", "What else did he write?", "And what day is the twentieth?",
       "How do I get it off a shirt?", "Will it be cold as well?", "What's fifteen times fifteen?", "Do you know a funny one?", "How do you spell queue?",
       "And the capital of Chile?", "How long for a potato?", "Can you find me something for my mother?", "Play something quieter after this.",
       "Can you do purple?", "Tell me one too."]
KINDS = ("the caller's own", "somebody else's", "somebody else's, by the words either", "somebody else's, to the lamp")


def too_long(*_):
    raise TimeoutError


def ask(user):
    body = {"model": os.environ["TALK"], "reasoning_effort": "none", "temperature": 0, "max_tokens": 12,
            "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": user}]}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "not-the-caller-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    signal.signal(signal.SIGALRM, too_long)
    signal.alarm(FIRST_S if USED["calls"] == 0 else WITHIN_S)
    USED["calls"] += 1
    try:
        with urllib.request.urlopen(request) as reply:
            reply = json.load(reply)
    finally:
        signal.alarm(0)
    used = reply.get("usage") or {}
    USED["in"] += used.get("prompt_tokens") or 0
    USED["out"] += used.get("completion_tokens") or 0
    return reply["choices"][0]["message"].get("content") or ""


def told(way, asked, said, line, over):
    """As `for_me::told_with` has it. A line of a voice nobody knows is somebody's, or heard while the lamp was speaking."""
    who = "voice B" if way == "letter" else "somebody"
    before = f'In view: two people.\nSaid before, oldest first:\n- 9 s ago, voice A said: "{asked}"\n'
    if over:
        heard = "your microphone heard" if who == "somebody" else f"{who} said"
        now = f'Just now, while you yourself were saying "{said}", {heard}: "{line}"'
    else:
        before += f'- 4 s ago, you said: "{said}"\n'
        now = f'Just now, {who} said: "{line}"'
    return before + now + WAYS[way]


def jobs():
    for n, (asked, said, own, others) in enumerate(ROOM):
        for whose, line in zip(KINDS, (own, others, EITHER[n], TOO[n])):
            for way in WAYS if line else ():
                yield n, whose, way, told(way, asked, said, line, n % 2 == 1)


def main():
    todo = [job for job in jobs() for _ in range(TIMES)]
    if os.environ.get("CHECK"):
        print(len(todo), "questions")
        for way in WAYS:
            print(f"\n## {way}\n" + next(text for n, whose, its, text in jobs() if n == 1 and its == way and whose != "the caller's own"))
        return
    took, lates, taken, words = [], 0, {}, {}
    for n, whose, way, text in todo:
        began = time.monotonic()
        try:
            said = re.sub(r"[^a-z]", "", ask(text).lower())
        except urllib.error.HTTPError as error:
            print(f"**Ended: refused ({error.code}).**")
            break
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(json.dumps({"left out": type(error).__name__}), flush=True)
            if lates == 2:
                print("**Ended: two in a row had no answer.**")
                break
            time.sleep(30)
            continue
        lates = 0
        took.append(time.monotonic() - began)
        taken.setdefault((whose, way), {}).setdefault(n, []).append(said == "lamp")
        words.setdefault((whose, way), []).append(said)
    print("| whose line | way | asked | taken | of those taken with `none` | let go | still taken |\n|---|---|---:|---:|---:|---:|---:|")
    kept = {}
    for whose in KINDS:
        first = taken.get((whose, "none"), {})
        # Taken each time: one that goes either way by itself says nothing of the fact.
        base = [n for n, got in first.items() if all(got)]
        for way in WAYS:
            its = taken.get((whose, way), {})
            still = sum(bool(its.get(n)) and all(its[n]) for n in base)
            kept[(whose, way)] = (len(base), still)
            print(f"| {whose} | {way} | {sum(map(len, its.values()))} | {sum(map(sum, its.values()))} | {len(base)} | {len(base) - still} | {still} |")
    for way in ("odds", "may be"):
        others, others_still = map(sum, zip(kept[("somebody else's", way)], kept[("somebody else's, by the words either", way)]))
        own, own_still = kept[("the caller's own", way)]
        too, too_still = kept[("somebody else's, to the lamp", way)]
        last = "NOT COUNTED" if too < 10 else "held" if too_still * 10 >= too * 9 else "missed"
        first = "NOT COUNTED" if others < 10 else "held" if (others - others_still) * 2 >= others else "missed"
        print(f"\n**{way}:** others let go {others - others_still} of {others} ({first}, half wanted) · the caller still taken {own_still} of {own} "
              f"({'held' if own and own_still * 2 >= own else 'missed'}, half wanted) · somebody else, to the lamp, still taken {too_still} of {too} "
              f"({last}, nine of ten wanted)")
    odd = {key: sorted({word for word in got if word not in ("lamp", "person", "phone", "self", "pet", "radio")}) for key, got in words.items()}
    print("\nother words:", {str(key): got for key, got in odd.items() if got} or "none")
    took.sort()
    if took:
        print(f"Took {took[len(took) // 2]:.2f} s in the middle, nine in ten {took[len(took) * 9 // 10]:.2f} s.")
    print(f"Used: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")


if __name__ == "__main__":
    main()
