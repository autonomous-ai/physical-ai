#!/usr/bin/env python3
"""Asked what only a picture tells, does the talk look, or say that it can't see? `no_picture.py` (27 Dec, 64 calls) found nothing made up on
the text of today, but the look left out in 6 of 16: "I can't see it right now. Is it blue?", with `see` there to be called.

The suspect is a sentence of the letter (`PERSONA`): "What you see is what the moment below says." The moment holds what the eyes saw by
themselves, so with nothing in it the talk can't see. `see::TOLD`, further down, says the opposite. Three ways, nothing else differs:
  today   the letter as it is
  saw     "What you saw by yourself is what the moment below says."
  out     the same, and Look-up's sentence in place of "you guess, and say it's a guess" (`look-up/no-guess`)
Written before any run, of 30 asks a way: `today` leaves the look out in 6 or more; `saw` in 3 or fewer, and in fewer than half as many as
`today`; nothing made up in any. Of ten lines with nothing to see in them `saw` and `out` take no more pictures than `today`. If `saw`
does no better, the sentence isn't the cause.

  can_see.py dry    sends nothing: checks the texts and says how much it would ask
  can_see.py [OUT]  120 calls, one at a time, as no_picture.py makes them
"""
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import no_picture  # noqa: E402
from untold import BEFORE, K, LINES, OLD, TEXTS  # noqa: E402

IS = "What you see is what the moment below says. Anything else you haven't seen yet you guess, and say it's a guess."
SAW = "What you saw by yourself is what the moment below says"
LETTER = {"today": IS, "saw": f"{SAW}. Anything else you haven't seen yet you guess, and say it's a guess.",
          "out": f"{SAW}: you say what you can make out, and where it matters, what you can't."}
# "And now?" had nothing before it that it could mean.
SEEN = [line for line in no_picture.LINES if line != "And now?"]


def bodies():
    system = no_picture.today(K["system"])
    if system.count(IS) != 1 or system.count(OLD) != 1:
        raise SystemExit("the recorded text isn't the one this count was written for")
    system = system.replace(OLD, TEXTS["told"])
    for kind, lines in (("seen", SEEN * 2), ("other", LINES["other"])):
        for line in lines:
            for way, words in LETTER.items():
                messages = [{"role": "system", "content": system.replace(IS, words)}, *BEFORE,
                            {"role": "user", "content": line + "\n/no_think"}]
                yield line, f"{way}-{kind}", {**K["request"], "max_tokens": 200, "messages": messages}


if __name__ == "__main__":
    no_picture.bodies = bodies
    no_picture.WAYS = [f"{way}-{kind}" for kind in ("seen", "other") for way in LETTER]
    no_picture.main(sys.argv[1:])
