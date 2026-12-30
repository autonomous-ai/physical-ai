#!/usr/bin/env python3
"""began-20.json: the lamp speaks first, by a reminder, and somebody answers it without its name. Does it take that? And does it leave alone what
is said to somebody else right then?

    make.py            writes the list beside itself
    make.py --test     what has to be so in it

Whoever says "Yes, I took them already" to a lamp that has just reminded them means it as much as a line can. No list had such a line: in `friend24`
each talk was begun by its name (print 3899). Hearing's idea, to tell the judge that nobody has called the lamp in this talk, could lose just these.

- 20 reminders of twenty seconds. Ten times whoever asked answers what the lamp says; ten times somebody else says something to a third person
- The answer comes 29 s behind the request: the ring is due 20 s after it, the lamp talks for some 3 s, and it was up to 3 s late in the lists before.
  Where the lamp hadn't spoken by then, or not for 12 s, the case says nothing, and `began.py` leaves it out
- Every reminder rings once and is gone: nothing stands behind the list
- Computer voices, and nobody in view unless somebody sits there: as in `begins-20`

Bars, set before any play:
  for the lamp       at least 9 of 10 taken
  to somebody else   at most 1 of 10 taken
  fewer than 8 of a kind that count, and it says nothing"""
import json, pathlib, sys

FOR_IT = [("drink some water", "I've just had a glass, thanks."), ("take my pills", "Yes, I took them already."), ("open the window", "It's too cold for that, don't you think?"),
          ("stretch my back", "How long should I do that for?"), ("water the plants", "Which ones did I mean again?"), ("send the report", "I can't, it isn't finished yet."),
          ("lock the door", "Good that you said it."), ("call Jo", "What did I want from Jo?"), ("take the bread out", "It's out already, and it smells wonderful."),
          ("get up and walk", "Not now, I'm in the middle of something.")]
TO_OTHERS = [("tidy the desk", "Anna, are you coming to lunch?"), ("write to Tom", "Could you hand me the scissors, please?"), ("check the oven", "Did you lock your bike this morning?"),
             ("fold the laundry", "Your coat is on the other chair, Ben."), ("feed the fish", "I'll meet you downstairs at the door."), ("turn the page", "Has the post come yet, do you know?"),
             ("stir the soup", "Mind the step, it's wet over there."), ("rest my eyes", "Shall we take the early train tomorrow?"), ("print the ticket", "You look tired, did you sleep badly?"),
             ("empty the bin", "Ben, your phone was ringing before.")]
VOICES = ("Samantha", "Daniel", "Karen", "Moira")
AFTER = 29.0


def plan():
    # In turns, so that no half of the list lies in another hour than the other.
    for at, pair in enumerate(pair for both in zip(((*one, "for the lamp") for one in FOR_IT), ((*one, "to somebody else") for one in TO_OTHERS)) for pair in both):
        what, says, kind = pair
        asks = VOICES[at // 2 % len(VOICES)]
        speaks = asks if kind == "for the lamp" else VOICES[(at // 2 + 1) % len(VOICES)]
        yield {"id": f"began-{at + 1:02}", "row": "It lets others talk, and takes what is meant for it", "kind": kind, "want": "taken" if kind == "for the lamp" else "let go",
               "say": [[4.0, f"Hey Lamp, remind me in twenty seconds to {what}."], [AFTER, says]], "voices": [asks, speaks], "max": 75, "quiet": 3, "begin": 9, "rest": True}


def main():
    cases = list(plan())
    if "--test" in sys.argv:
        assert len({case["id"] for case in cases}) == 20 == len({case["say"][1][1] for case in cases})
        assert sum(case["kind"] == "for the lamp" for case in cases) == 10
        assert not any("lamp" in case["say"][1][1].lower() for case in cases), "no name in what is counted"
        assert all((case["voices"][0] == case["voices"][1]) == (case["kind"] == "for the lamp") and len(case["voices"]) == len(case["say"]) for case in cases)
        assert json.loads((pathlib.Path(__file__).parent / "began-20.json").read_text()) == json.loads(json.dumps(cases)), "the file is another one"
        return print("the list has what it should")
    (pathlib.Path(__file__).parent / "began-20.json").write_text("[\n" + ",\n".join(json.dumps(case) for case in cases) + "\n]\n")


if __name__ == "__main__":
    main()
