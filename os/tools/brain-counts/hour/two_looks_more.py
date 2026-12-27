#!/usr/bin/env python3
"""The second round of two_looks.py, of the head as it is built (quiet-2/two-looks: the older picture small, before the moving ones too).

  hand    20 steps, one every 4 s: at step 8 a hand puts the box down within ONE step, so that step gets the moving pictures   three times
  moves   the hour of two_looks.py with Moves' event (moves/what-is-new) in it: at step 21 the box, and at 6, 12, 32, 44 and 52
          something small that is no news to anybody                                                                       once
  hour    the same hour without it                                                                                          once
Written before any run:
  hand    the box named within 3 steps in 3 of 3, and not told as new more than once after that
  moves   1 or 2 wishes about the box, none more than 5 steps after the first; about the five small things none; no more wishes in all
          than in `hour` and one
  hour    1 or 2 wishes about the box, none more than 5 steps after the first, and none in the 20 steps before it

  two_looks_more.py dry                   makes the pictures, sends nothing
  HOUR_BIN=FILE two_looks_more.py [OUT]   some 190 calls, one at a time, seven minutes or so; STORIES=hand,moves for fewer"""
import sys

sys.dont_write_bytecode = True
import two_looks

SMALL = {6: "the hand lies a little lower on the page", 12: "the pen points further to the left", 32: "the left hand is flat on the page now",
         44: "a few more lines stand on the right page", 52: "the sleeve lies further over the edge of the page"}
BOX = "a red box with a white ribbon stands on the wood, left of the notebook"
plain = two_looks.story


def story(kind):
    if kind == "hand":
        steps = plain("put")
        for n, step in enumerate(steps):
            step["picture"] = "desk" if n < 8 else "box"
        steps[8]["moving"] = ["desk"] * 3 + ["edge"] * 2 + ["half"] * 2 + ["box"] * 2
        return steps
    steps = plain("hour")
    if kind == "moves":
        for n, new in {**SMALL, 21: BOX}.items():
            steps[n]["events"] = [f'you looked at your picture beside the one of 23 min before, and this is new: "{new}"']
    return steps


two_looks.story = story
two_looks.PLAN = [(kind, "head") for kind in ("hand", "moves", "hand", "hour", "hand")]
two_looks.KINDS = "hand,moves,hour"

if __name__ == "__main__":
    two_looks.main(sys.argv[1:])
