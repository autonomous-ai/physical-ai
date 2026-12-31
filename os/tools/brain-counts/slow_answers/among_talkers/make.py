#!/usr/bin/env python3
"""among-30.json: somebody asks the lamp something, and two others go on talking right behind it. How long does whoever asked wait?

    make.py            writes the list beside itself
    make.py --test     what has to be so in it

By day among people that was the worst of all, 28 of 44 answers later than 4 s after the last word (29 Dec, 9f9ff6e4af), and no list had it: in `others-28` nobody else spoke behind a call (print 3359). For
the build before Wednesday's and for Wednesday's, the same list (PM, #13165 8201580319). To be read by `as_played.py FOLDER` one folder up, which counts from the player's own clock: what the lamp takes for the end of
the question is just what's in doubt here.

- 30 questions that set nothing and have a short answer, each by its name, in three voices. Two other voices talk on behind them for some ten seconds, of things that are none of the lamp's
- They begin 0.2, 0.5 or 1.0 s after the question's last word, ten of each: within the line, at its edge, and behind it. In fifteen, five of each, they were talking before it, too
- With nothing said a case ends after `begin` (Pipeline, 8203088191): 32 s, as the fault is an answer after twenty and more
- What it can't have: words at the same moment as the question, as one loudspeaker says one thing after another; and a voice from another corner of the room

Bars, set before any play, by the player's clock:
 - the middle at most 4.0 s, the row's own bar while others talk · at least 27 of 30 answered at all · none later than 10 s
 - the build before has to miss the first or the third, or the list doesn't show the fault and says nothing for a mend
 - told, no bar: answers to what the two others said"""
import json
import pathlib
import sys

ASKED = ["what is the capital of Finland?", "how many days are in October?", "what is six times nine?", "what is the opposite of early?", "how do you spell rhythm?", "how many wheels does a tricycle have?", "what language do they speak in Austria?", "what colour is an emerald?",
         "who painted the Mona Lisa?", "how many minutes are in three hours?", "what is the tallest animal?", "what do bees make?", "how many strings does a violin have?", "what is frozen water called?", "which month comes after June?", "how many sides does a hexagon have?",
         "what is a baby sheep called?", "what is half of ninety?", "which planet is closest to the sun?", "how many letters are in the alphabet?", "what is the capital of Peru?", "what do you call a group of wolves?", "how many centimetres are in a metre?", "what is the largest ocean?",
         "what is fifteen plus twenty-seven?", "which metal is liquid at room temperature?", "how many players are in a football team?", "what is the capital of Egypt?", "how many hours are in two days?", "what do caterpillars turn into?"]
# What the two others say behind it, in turns.
BEHIND = [("I took the early train this morning.", "Was it full again?", "I had to stand until the bridge.", "They should put on a longer one."), ("The printer on our floor is broken.", "I sent it to the second floor.", "Then I'll fetch mine there too.", "Bring some paper along, it's nearly out."),
          ("My daughter starts swimming on Monday.", "Mine loved it at that age.", "She's a bit afraid of the deep end.", "They all are in the first week."), ("We painted the kitchen at the weekend.", "Which yellow did you take?", "The pale one, in the end.", "I'd have done the same."),
          ("The meeting was moved to Thursday.", "Nobody told me about that.", "It was in the mail from yesterday.", "I haven't got to those yet."), ("I can't find my umbrella anywhere.", "You had it at lunch.", "Then it's still at the noodle place.", "I'm going there later, I'll ask."),
          ("They closed the road by the market.", "For how long this time?", "Until the end of January, it says.", "Then I'll go around by the river."), ("My brother is moving to the coast.", "Has he found a flat there?", "Two rooms, and he sees the harbour.", "I'd move in with him at once."),
          ("The coffee tastes different today.", "Somebody bought the cheap beans.", "I knew it was something.", "I'll get the old ones tomorrow."), ("Our neighbour has a new puppy.", "Is it the one that barks at night?", "No, that's the old dog upstairs.", "Poor you, two of them now."),
          ("I finished the book you gave me.", "Did you like how it ends?", "I had to read the last page twice.", "So did I, and my sister too."), ("The heating in the hall is off.", "It was cold there last week as well.", "I wrote to the house office about it.", "Let's hope they come before Friday."),
          ("I ran ten kilometres on Sunday.", "In that rain?", "It only started when I was home.", "You always have that luck."), ("They have a new cook downstairs.", "Is the soup any better?", "Much better, and there's more of it.", "Then I'm coming along today."),
          ("My phone falls out of every pocket.", "Get one of those cases with a strap.", "They look a little silly.", "Sillier than a broken phone?")]
# And before it, where they had been talking.
BEFORE = [("Have you got a minute?", "Sure, sit down."), ("How was your weekend?", "Too short, as always."), ("Is this chair free?", "Yes, take it."), ("You're here early today.", "I couldn't sleep any longer."), ("Did the parcel come?", "It's down at the desk.")]
GAPS = (0.2, 0.5, 1.0)
CALLS = ("Samantha", "Daniel", "Karen")
OTHERS = {"Samantha": ("Moira", "Daniel"), "Daniel": ("Karen", "Moira"), "Karen": ("Daniel", "Samantha")}


def plan():
    for at, words in enumerate(ASKED):
        gap, caller = GAPS[at % 3], CALLS[(at // 3) % 3]
        one, two = OTHERS[caller]
        say, voices = [], []
        talked = at // 3 % 2 == 1
        if talked:
            first, answer = BEFORE[(at // 6) % 5]
            say += [[0.3, first], [0.4, answer]]
            voices += [one, two]
        say.append([0.6 if talked else 0.3, f"Hey Lamp, {words}"])
        voices.append(caller)
        for turn, line in enumerate(BEHIND[at % 15]):
            say.append([gap if turn == 0 else 0.4, line])
            voices.append((one, two)[turn % 2])
        yield {"id": f"among-{at + 1:02}", "row": "It answers without a wait", "kind": f"they talk on after {gap} s" + (", and before it" if talked else ""), "want": "an answer to the question, and to nothing else", "say": say, "voices": voices, "max": 45, "quiet": 3,
               "begin": 32, "rest": True}


def test():
    each = list(plan())
    assert len(each) == 30 and len(set(ASKED)) == 30 and len({one["id"] for one in each}) == 30
    assert [sum(f"after {gap} s" in one["kind"] for one in each) for gap in GAPS] == [10] * 3
    assert [sum(f"after {gap} s, and" in one["kind"] for one in each) for gap in GAPS] == [5] * 3
    assert all(one["begin"] >= 30 for one in each), "a late answer has to fall into its own case"
    for one in each:
        assert len(one["say"]) == len(one["voices"])
        calls = [at for at, (_, words) in enumerate(one["say"]) if words.startswith("Hey Lamp, ")]
        assert len(calls) == 1 and len(one["say"]) - calls[0] == 5
        asks = one["voices"][calls[0]]
        assert asks not in one["voices"][:calls[0]] + one["voices"][calls[0] + 1:], "whoever asks says nothing else"
        assert not any(word in words.lower() for at, (_, words) in enumerate(one["say"]) if at != calls[0] for word in ("lamp", "stop", "wait", "light")), one["id"]


if __name__ == "__main__":
    test()
    if sys.argv[1:] == ["--test"]:
        print("ok")
    else:
        (pathlib.Path(__file__).resolve().parent / "among-30.json").write_text("[\n" + ",\n".join(json.dumps(one) for one in plan()) + "\n]\n")
