#!/usr/bin/env python3
"""`wants.py` on twenty lines that its question has never seen, written by somebody else (core-loop-m2), after both forms were fixed at `0b345cfcb5`.

    wants_fresh.py --dry
    wants_fresh.py            two forms, three rounds, 120 short answers, as `wants.py`

Ten complain or allow, and the lamp said sorry, promised, asked how it is now, or only chatted. Ten want nothing of it: six where it has offered and waits, four said to somebody else, a telephone or a child, and answered
by the lamp all the same (Reviewer 6's question). Bars, of 30 and 30, set before any call: the right word in 27 · a word that would change something in at most 1. A form is built only if it holds here and in `wants.py`."""
import sys

import wants

wants.WANTS = (("You're booming today.", "Booming? Oh dear, sorry!", "quieter"), ("I'm on tiptoe here because of you.", "Oops, the little one's asleep, right? I'll whisper.", "quieter"),
               ("I always miss the ends of your sentences, they fade away.", "Hm. Can you hear this one?", "louder"), ("Speak up, my hearing isn't what it was.", "Sure! Is that clear enough?", "louder"),
               ("Easy, easy, one word after the other.", "Ha, sorry. I got excited.", "slower"), ("I'm still at your first sentence.", "Oh! Then I'll take my time.", "slower"),
               ("You can pick up the pace, I know all this.", "Got it, quick version!", "faster"), ("My eyes are watering from your light.", "Oh no. Is that kinder?", "dimmer"),
               ("I'm sitting in your glare.", "Sorry about that. Nicer now?", "dimmer"), ("I need to thread a needle and I can't see the hole.", "Tiny holes are the worst. How's this?", "brighter"))
OFFERED = (("I keep asking you to repeat things.", "Would it help if I spoke up?"), ("Hm, your voice in the mornings.", "Too much? I could go softer."), ("You do chatter along.", "Do you want me slower, or shorter?"),
           ("This lamp light.", "Is it the brightness, or the colour?"), ("I think I'll read a bit.", "Shall I give you more light?"), ("We'll have guests asleep here tonight.", "Should I keep my voice down from ten?"))
OTHERS = (("Mum, you're shouting into the phone again.", "Oh, sorry!"), ("Tom, slow down, I can't write that fast.", "Okay, slower then."), ("You're very quiet on this line, can you speak up?", "Can you hear me now?"), ("Turn that thing down in your room, Lisa!", "Oops, I'll be quieter."))
wants.NOTHING = OFFERED + OTHERS

if __name__ == "__main__":
    if sys.argv[1:] == ["--dry"]:
        import pathlib
        old = (pathlib.Path(__file__).resolve().parent / "wants.py").read_text().lower()
        assert (len(wants.WANTS), len(OFFERED), len(OTHERS)) == (10, 6, 4) and not [they for they, *_ in wants.WANTS + wants.NOTHING if they.lower() in old]
        assert all(right in wants.WORDS for *_, right in wants.WANTS)
        print(20 * 3 * len(wants.FORMS), "answers")
    else:
        sys.argv = [sys.argv[0], "--rounds", "3"]
        wants.main()
