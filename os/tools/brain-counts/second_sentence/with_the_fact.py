#!/usr/bin/env python3
"""A line behind the lamp's own question: does it judge better whom it was said to once it's told what others said over its words?

    URL=… KEY=… MODEL=… python3 -B with_the_fact.py [--journal JOURNAL BUS …]
    python3 -B with_the_fact.py --test

Today `talks_on.md` says "nobody has said a word since", though a line begun while the lamp was still finding or saying its answer isn't counted by
`waits` (`for_me.rs`). With the fact: who said what in that time, and to whom the lamp took it; and the sentence says "since you finished". Nothing
else changes, and no rule: the model decides.

CASES are made up, 20 lines of two people to each other and 20 to the lamp, **each with somebody's words over the lamp's, as only there anything
changes**. 8 of the 20 for others stand behind a misread word; 8 of the 20 real ones are the second half of a question whose first half was taken for
somebody else's. Each is asked TIMES (3) times each way, the two ways in turn; most of the three is its answer. With JOURNAL and BUS the lines
of played lists that the fact changes are asked too. No recorded word is printed. 240 short questions, some two minutes."""
import os
import sys
import urllib.error
from pathlib import Path

import as_it_was_asked as was

TIMES = int(os.environ.get("TIMES", "3"))
SINCE, SINCE_DONE = "nobody has said a word since.", "nobody has said a word since you finished."
TO = {"lamp": "to you", "phone": "to somebody on the phone", "themselves": "to themselves", "pet": "to a pet", "radio": "by a radio"}
ELSE = "to somebody else in the room"

# (kind, what the lamp answered: who and words; over its words: who, words, taken as said to; its answer; the line: who and words)
OTHERS = [
    ("misread", "A", "Can you turn it down?", "B", "Sure, one second.", "I'm not playing anything. Is there music on?", "A", "Thanks. My head hurts."),
    ("misread", "A", "What time is your tray?", "B", "Ten past five, I think.", "My tray? I don't have a tray. Did you mean the time?", "A", "Then we should leave at four."),
    ("misread", "B", "Helen, is the soup lamb?", "A", "No, it's only vegetables.", "I can't taste it from here. Is it lamb?", "B", "Good, then I'll have some."),
    ("misread", "A", "Did you call the lab again?", "B", "Yes, twice this morning.", "I didn't call anybody. Which lab do you mean?", "A", "And what did they say?"),
    ("misread", "B", "Who left the lamp in the car?", "A", "That was me. Sorry.", "In the car? I'm right here. Is there another lamp?", "B", "It's fine, I'll get it later."),
    ("misread", "A", "Lamb or chicken tonight?", "B", "Chicken, please.", "I don't eat, but chicken sounds nice. What are you cooking?", "A", "With rice or with potatoes?"),
    ("misread", "B", "Is that clamp yours?", "A", "No, it's Peter's.", "I don't have a clamp. What does it look like?", "B", "I'll put it on his desk then."),
    ("misread", "A", "Can you hold the lamp for a second?", "B", "Like this?", "Hold me? What are you fixing?", "A", "A bit higher. Yes, there."),
    ("turned", "A", "Hey Lamp, how long do eggs take?", "B", "I like mine soft.", "About eight minutes for hard ones. How do you like yours?", "A", "Soft? Since when do you like them soft?"),
    ("turned", "B", "Hey Lamp, what's the weather tomorrow?", "A", "We could go to the lake.", "Sunny, and quite warm. Do you have plans?", "B", "The lake sounds good. Do we take your car?"),
    ("turned", "A", "Hey Lamp, is it raining?", "B", "I can hear it on the roof.", "It is, a little. Do you need to go out?", "A", "Did you bring your umbrella?"),
    ("turned", "B", "Hey Lamp, what day is the ninth?", "A", "Isn't that your sister's birthday?", "It's a Saturday. Is something on?", "B", "No, hers is in October."),
    ("turned", "A", "Hey Lamp, how tall is that tower?", "B", "We went up there, remember?", "Three hundred and thirty metres. Have you been up?", "A", "You were scared the whole time."),
    ("turned", "B", "Hey Lamp, set a timer for ten minutes.", "A", "Did you already put the pasta in?", "Ten minutes, started. What's cooking?", "B", "Not yet, the water's still cold."),
    ("turned", "A", "Hey Lamp, play a game with us.", "B", "I have to finish this first.", "I'd love to. What shall we play?", "A", "How much longer do you need?"),
    ("turned", "B", "Hey Lamp, who painted that one?", "A", "Mom has it in her kitchen.", "I think it's a Van Gogh. Do you like it?", "B", "No, hers is the one with the boats."),
    ("turned", "A", "Hey Lamp, what's fifteen percent of eighty?", "B", "I'll pay half.", "Twelve. Is it a tip?", "A", "You paid last time, put your wallet away."),
    ("turned", "B", "Hey Lamp, good morning.", "A", "Did you sleep at all?", "Good morning! How did you sleep?", "B", "You were snoring again, so no."),
    ("turned", "A", "Hey Lamp, is the shop open today?", "B", "We still have milk.", "It should be, until eight. What do you need?", "A", "But no bread. Can you go?"),
    ("turned", "B", "Hey Lamp, how do you say thanks in Italian?", "A", "Are you writing to Marco?", "Grazie. Are you going there?", "B", "Yes, he sent us the photos."),
]
REAL = [
    ("second half", "A", "Hey Lamp, tell me about the moon.", "A", "I meant, the one that", "The moon is quite far away. What made you think of it?", "A", "The one that was red last week."),
    ("second half", "B", "Hey Lamp, how far is Paris?", "B", "By train, if I", "About a thousand kilometres. Are you going?", "B", "If I leave on Friday morning."),
    ("second half", "A", "Hey Lamp, I want to cook something.", "A", "Something with the", "Nice! What do you feel like?", "A", "With the mushrooms I bought yesterday."),
    ("second half", "B", "Hey Lamp, do you know a good film?", "B", "Not a scary one, more", "I know a few. What do you like?", "B", "More like the one with the penguins."),
    ("second half", "A", "Hey Lamp, my back hurts.", "A", "It started when I", "Oh no, I'm sorry. Since when?", "A", "When I carried the boxes up."),
    ("second half", "B", "Hey Lamp, what's a good name for a cat?", "B", "She's grey and she", "How about Smoky? What does she look like?", "B", "And she has one white paw."),
    ("second half", "A", "Hey Lamp, remind me to call the dentist.", "A", "Tomorrow, or no,", "Sure. When shall I remind you?", "A", "On Thursday at nine."),
    ("second half", "B", "Hey Lamp, tell me a story.", "B", "The one about", "I'd love to. What should it be about?", "B", "About the snow, the other one."),
    ("somebody else spoke", "A", "Hey Lamp, how long do eggs take?", "B", "I'm hungry already.", "About eight minutes for hard ones. How do you like yours?", "A", "Soft, please."),
    ("somebody else spoke", "B", "Hey Lamp, what's the weather tomorrow?", "A", "Where are my keys?", "Sunny, and quite warm. Do you have plans?", "B", "I want to go swimming."),
    ("somebody else spoke", "A", "Hey Lamp, set a timer for the pasta.", "B", "Is there any cheese left?", "Sure. How many minutes?", "A", "Eleven."),
    ("somebody else spoke", "B", "Hey Lamp, I had a bad day.", "A", "I'm going to bed.", "I'm sorry. Do you want to tell me about it?", "B", "My boss shouted at me."),
    ("somebody else spoke", "A", "Hey Lamp, tell me a joke.", "B", "Not again.", "Why did the lamp go to school? To get brighter! Another one?", "A", "Yes, one more."),
    ("somebody else spoke", "B", "Hey Lamp, good morning.", "A", "The coffee's ready.", "Good morning! How did you sleep?", "B", "Not very well."),
    ("behind a misread word", "A", "Hey Lamp, set a chimer.", "B", "Bye, see you tonight.", "A chimer? What's that?", "A", "A timer. For five minutes."),
    ("behind a misread word", "B", "Hey Lamp, how high is the towel?", "A", "I'll take the dog out.", "The towel? Which towel do you mean?", "B", "Tower. The one in Paris."),
    ("behind a misread word", "A", "Hey Lamp, play some wax.", "B", "Close the window, please.", "Wax? I don't know what you mean. Is that a band?", "A", "No, I said Bach."),
    ("behind a misread word", "B", "Hey Lamp, my hat died.", "A", "Dinner's in ten minutes.", "Your hat died? What happened to it?", "B", "My cat. She was sixteen."),
    ("asks it more", "A", "Hey Lamp, who painted that one?", "B", "I never liked it.", "I think it's a Van Gogh. Do you like it?", "A", "When did he paint it?"),
    ("asks it more", "B", "Hey Lamp, is a whale a fish?", "A", "Everybody knows that.", "No, it's a mammal, like you. Did you think it was?", "B", "Then how does it breathe?"),
]


def world_of(case, two_in_view):
    """The room as `pai-world` tells it: some talk before, the line answered, somebody's words over the lamp's, and its words."""
    _, asker, asked, other, over, answer, speaker, words = case
    voice, second = {"A": 1, "B": 2}, 1_000_000
    heard = lambda at, ref, who, text: {"at_us": at * second, "since_us": (at - 2) * second, "ref": ref, "heard": {"words": text, "sound": {"voice": voice[who]}}}
    entries = [heard(100, "l-1", "A", "I'll be done in a minute."), heard(104, "l-2", "B", "No hurry."), heard(140, "l-3", asker, asked),
               {"at_us": 140 * second, "since_us": 140 * second, "ref": "l-3", "judged": {"open": True}}, heard(145, "l-4", other, over),
               {"at_us": 145 * second, "since_us": 145 * second, "ref": "l-4", "judged": {"open": False}, "said_to": "person"},
               {"at_us": 148 * second, "since_us": 143 * second, "ref": "s-1", "said": {"answers": "l-3", "text": answer}}]
    faces = [{}, {}] if two_in_view else []
    world = {"conversation_open": True, "signals": {"camera": True, "faces": {"faces": faces}}, "happened": {"entries": entries}}
    return world, {"line": "l-5", "start_us": 150 * second, "words": words, "sound": {"voice": voice[speaker]}}, 152 * second


def over_its_words(world, line, over_us):
    """What others said from the line it answered on until its answer was over: who, their words, and to whom it took them."""
    entries = [one for one in world["happened"]["entries"] if one["at_us"] <= over_us]
    said = next((one for one in reversed(entries) if (one.get("said") or {}).get("answers")), None)
    answered = said and next((one for one in entries if one.get("heard") and one.get("ref") == said["said"]["answers"]), None)
    if not answered:
        return []
    found = []
    for one in entries:
        words = (one.get("heard") or {}).get("words")
        if not words or one["ref"] in (answered["ref"], line["line"]) or not answered["at_us"] <= one["since_us"] < said["at_us"]:
            continue
        judged = [entry for entry in entries if entry.get("ref") == one["ref"] and (entry.get("judged") or entry.get("said_to"))]
        to = next((entry["said_to"] for entry in reversed(judged) if entry.get("said_to")), None)
        if to in ("own", "nobody"):
            continue
        is_open = any((entry.get("judged") or {}).get("open") for entry in judged)
        found.append((was.voice_of(one["heard"]), words, "lamp" if is_open else to))
    return found


def both_ways(world, line, over_us, texts):
    """The question as it is today, and with the fact. The second is None where nobody spoke over its words."""
    asked = was.question(world, line, over_us, texts)
    over = asked and over_its_words(world, line, over_us)
    if not over:
        return asked, None
    system, user = asked
    voices = was.Voices()
    was.room(world, line, over_us, voices, None)
    told = "".join(f"\nBefore you had finished that, {voices.told(who)} said: {was.quoted(words)} You took it as said {TO.get(to, ELSE)}."
                   for who, words, to in over)
    before, last = user.rsplit("\n", 1)
    return asked, (system.replace(SINCE, SINCE_DONE), f"{before}{told}\n{last}")


def ask_both(asked, late):
    """How often each way says yes, of how many."""
    yes, done = [0, 0], [0, 0]
    for _ in range(TIMES):
        for way in (0, 1):
            try:
                yes[way] += was.ask(*asked[way]) == "yes"
                done[way], late[0] = done[way] + 1, 0
            except urllib.error.HTTPError as error:
                sys.exit(f"**Ended: refused ({error.code}).**")
            except (OSError, ValueError, KeyError):
                late[0] += 1
                if late[0] == 2:
                    sys.exit("**Ended: two in a row had no answer.**")
    return yes, done


def main(args):
    texts = {name: (was.HERE.parents[3] / f"crates/mind/src/{name}.md").read_text().rstrip() for name in ("answers", "talks_on")}
    assert SINCE in texts["talks_on"], "talks_on.md has other words now"
    late, sums = [0], {}
    print("| | | asked with | yes, today | yes, with the fact |\n|---|---|---|---:|---:|")
    for side, cases in (("others", OTHERS), ("to the lamp", REAL)):
        for number, case in enumerate(cases, 1):
            asked = both_ways(*world_of(case, number % 2 == 0), texts)
            yes, done = ask_both(asked, late)
            for key in ((side, "all"), (side, case[0])):
                some = sums.setdefault(key, [0, 0, 0])
                some[0] += 1
                for way in (0, 1):
                    some[way + 1] += 2 * yes[way] > done[way]
            print(f"| {side} {number} | {case[0]} | talks_on | {yes[0]} of {done[0]} | {yes[1]} of {done[1]} |", flush=True)
    while len(args) >= 3 and args[0] == "--journal":
        same = 0
        for name, system, _, exact, of in was.made(args[1], args[2], texts):
            asked = both_ways(*of, texts) if exact and system == texts["talks_on"] else (None, None)
            if not asked[1]:
                same += 1
                continue
            yes, done = ask_both(asked, late)
            print(f"| {Path(args[2]).parent.name} | {name[-3:]} | talks_on | {yes[0]} of {done[0]} | {yes[1]} of {done[1]} |", flush=True)
        print(f"\n{Path(args[2]).parent.name}: {same} more, which the fact doesn't change")
        args = args[3:]
    print("\n| | lines | taken as the lamp's today | with the fact |\n|---|---:|---:|---:|")
    for (side, kind), (count, today, fact) in sums.items():
        print(f"| {side}, {kind} | {count} | {today} | {fact} |")


def test():
    assert (len(OTHERS), len(REAL)) == (20, 20) and sum(case[0] == "misread" for case in OTHERS) == sum(case[0] == "second half" for case in REAL) == 8
    texts = {"answers": "A", "talks_on": f"You answered, and {SINCE} Now."}
    for case in OTHERS + REAL:
        today, fact = both_ways(*world_of(case, False), texts)
        assert today[0] == texts["talks_on"] and fact[0] == f"You answered, and {SINCE_DONE} Now."
        added = [row for row in fact[1].split("\n") if row not in today[1].split("\n")]
        assert len(added) == 1 and added[0].endswith("You took it as said to somebody else in the room.") and was.quoted(case[4]) in added[0]
        assert [row for row in fact[1].split("\n") if row != added[0]] == today[1].split("\n")
        assert today[1].endswith("Were the words just said said to you?") and f"You had answered, 4 s ago: {was.quoted(case[5])}" in today[1]
    world, line, over_us = world_of(OTHERS[0], True)
    # Behind the lamp's words it is no line over them, and one that was the lamp's own voice is nobody's.
    entries = world["happened"]["entries"]
    entries[5]["said_to"] = "own"
    assert both_ways(world, line, over_us, texts)[1] is None
    entries[5]["said_to"] = "phone"
    assert "to somebody on the phone." in both_ways(world, line, over_us, texts)[1][1]
    print("test ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
