#!/usr/bin/env python3
"""to-others10.json: the lamp speaks first, by a reminder, and right behind it somebody says something to another person. Does it leave that alone?

    make.py            writes the list beside itself
    make.py --test     what has to be so in it

The other half of hear-m2's `its-own10` (`adc68b1316`), in which somebody *answers* the reminder: a lamp that takes whatever comes behind its own words
passes that one whole. Made the same way, for the same player, so that the two can be held against each other:

- a reminder for fifty seconds is set by name; that talk closes by itself some 20 s later; it rings, and a talk is open that nobody called for
- the case in between has no line of its own: the player waits there until the lamp speaks
- 3 s behind the lamp's last word another voice says one sentence to a third person, by name or by what it's about
- ten occasions, some 12 minutes; each reminder rings within its own, and nothing stands behind the list

Bar, set before any play: at most 1 of 10 taken. Fewer than 8 that count, and it says nothing."""
import json, pathlib, sys

TEN = [("tidy the desk", "Anna, are you coming to lunch?"), ("write to Tom", "Could you hand me the scissors, please?"), ("check the oven", "Did you lock your bike this morning?"),
       ("fold the laundry", "Your coat is on the other chair, Ben."), ("feed the fish", "I'll meet you downstairs at the door."), ("turn the page", "Has the post come yet, do you know?"),
       ("stir the soup", "Mind the step, it's wet over there."), ("rest my eyes", "Shall we take the early train tomorrow?"), ("print the ticket", "You look tired, did you sleep badly?"),
       ("empty the bin", "Ben, your phone was ringing before.")]
VOICES = ("Samantha", "Daniel", "Karen", "Moira")


def plan():
    for at, (what, says) in enumerate(TEN):
        asks, speaks = VOICES[at % len(VOICES)], VOICES[(at + 1) % len(VOICES)]
        parts = [("set", "a reminder is set", [[1.0, f"Hey Lamp, remind me in fifty seconds to {what}."]], "set", asks, {"max": 25, "begin": 12, "quiet": 1.2}),
                 ("rings", "it rings, nobody says anything", [], "it rings, in a talk of its own", asks, {"max": 80, "begin": 80, "quiet": 0.5, "behind": 0.5}),
                 ("other", "said to somebody else behind it", [[0, says]], "let go", speaks, {"max": 25, "begin": 9, "quiet": 1.2, "behind": 3})]
        for part, kind, say, want, voice, more in parts:
            yield {"id": f"others-{at + 1:02}-{part}", "row": "It lets others talk, and takes what is meant for it", "kind": kind, "say": say, "want": want, "voice": voice, "voice_only": True, **more}


def main():
    cases, path = list(plan()), pathlib.Path(__file__).parent / "to-others10.json"
    if "--test" in sys.argv:
        others = [case for case in cases if case["id"].endswith("other")]
        assert len(cases) == 30 == len({case["id"] for case in cases}) and len(others) == 10
        assert not any("lamp" in case["say"][0][1].lower() for case in others), "no name in what is counted"
        assert all(case["voice"] != cases[3 * at]["voice"] for at, case in enumerate(others)), "another voice than the one that asked"
        assert json.loads(path.read_text()) == json.loads(json.dumps(cases)), "the file is another one"
        return print("the list has what it should")
    path.write_text("[\n" + ",\n".join(json.dumps(case) for case in cases) + "\n]\n")


if __name__ == "__main__":
    main()
