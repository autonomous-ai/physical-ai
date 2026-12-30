#!/usr/bin/env python3
"""Writes `stop-by-hand12.json` and `stop-by-button12.json`: the lamp is asked in writing to tell something long, and a person ends it, by a hand on its head or by the button.

    python3 -B -I make_stops.py [--check]

Lines F and G of Touch's sheet (8187958223 of #13122) with the asking taken over by the player, so that whoever comes needs a hand and no voice: nobody has to
think of a story, and all twelve begin alike. `card` is what the person reads before each; the list's reader is `row_gate.py`, which finds every hand and every press
over the lamp's words by itself. Twelve of each, as ten are needed and one or two go wrong. Made-up wishes, nobody's words."""
import json, os, sys  # noqa: E401

HERE = os.path.dirname(os.path.abspath(__file__))
ASKS = ["Tell me a long story about a lighthouse.", "Tell me all about how bread is made.", "Tell me a long story about a fox who can't sleep.",
        "Explain slowly how the tides work.", "Tell me a long story about a train in the snow.", "Tell me everything you know about bees.",
        "Tell me a long story about an old clock.", "Explain how a rainbow comes about, and take your time.", "Tell me a long story about two friends and a boat.",
        "Tell me a lot about the moon.", "Tell me a long story about a lost umbrella.", "Explain how chocolate is made, step by step."]
# When the hand comes, in the person's own words: three moments that differ for the voice, four times each.
WHEN = ["as soon as it speaks", "in the middle of a sentence, once it has told for a while", "between two sentences"]
HOW = {"hand": ("stopped by a hand", "Lay a flat hand on the top of its head {when}, and leave it there for two seconds."),
       "button": ("stopped by the button", "Press the button, short, {when}.")}


def cases(by):
    kind, card = HOW[by]
    return [{"id": f"stop-by-{by}-{n + 1:02}", "row": "pai-gate", "kind": kind, "typed": True, "say": [[0.6, ask]], "card": card.format(when=WHEN[n % 3]),
             "want": "silent within 0.2 s of the pads' word, it doesn't talk on, and it stays awake", "max": 40, "begin": 9, "quiet": 5}
            for n, ask in enumerate(ASKS)]


def main():
    good = True
    for by in HOW:
        path, text = os.path.join(HERE, f"stop-by-{by}12.json"), json.dumps(cases(by), indent=1) + "\n"
        if "--check" in sys.argv:
            good &= open(path).read() == text
        else:
            open(path, "w").write(text)
    print("as made" if good else "not as made")
    return not good


if __name__ == "__main__":
    sys.exit(main())
