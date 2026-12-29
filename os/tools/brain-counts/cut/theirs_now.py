#!/usr/bin/env python3
"""They answer the lamp's story with something of their own that moves them. Can the quick "what first?" tell that apart, so that the lamp answers and then waits, and the story doesn't follow on its heels?

    theirs_now.py dry | theirs_now.py      as `first_holds.py`; 112 lines, two ways: 224 short calls without thinking, one at a time

"He died this spring." "I'm so sorry." "And one night a boat came by …": in 4 of 10 the kind words had the story right behind them (29 Dec, `something_of_their_own.py`). `rest_first.md` knows three
answers, and "first" is one thing with "a bit louder" and "how far do they fly?", behind which the story is to go on.
- `today`   again, first or nothing
- `theirs`  a fourth: they tell of something in their own life that moves them, and it is their turn
Where it says so the talk's answer would go out and the story be kept, and come back as it does behind a question of the lamp's (`mood-2/it-asked-so-it-waits`): with their next line, unless they turn away.

- `sad`     12 and `glad` 8: theirs is wanted
- `passing` 14: told in passing, nothing hangs on it. Told, no bar: a person might do either
- `first`   38 who want something changed, done or answered: the story goes on behind it
- `again`   12 · `listens` 28

Bars, set before any call:
 - sad: `theirs` for at least 11 of 12 · glad: at least 6 of 8
 - who wants something first: at most 1 of 38 · who only listens: at most 1 of 28 · once more: 0 of 12
 - and the other answers stay: `nothing` for whoever only listens in at most 1 fewer than today, `again` in no fewer
Missed: the words stay, and the story goes on behind the kind words as today."""
import collections
import json
import sys

import first as F
import first_holds as H

O, Y, N, S, Q = H.O, H.Y, H.N, H.S, H.Q
LINE = "nothing: they only show that they are listening"
THEIRS = "theirs: they tell of something in their own life that moves them, sad or glad. The robot answers that, and then it is their turn, not the story's."
ENDS = ("again, first or nothing.", "again, first, theirs or nothing.")
GLAD = [(0, "I'm getting my own garden next week!"), (1, "We named our boat after my daughter!"), (2, "My little brother opened a bakery today!"), (3, "I made it to the top this summer, at seventy!"), (0, "My roses won a prize!"), (1, "He asked me to marry him on a ship!"), (2, "I'm cancer-free, they told me this morning!"),
        (3, "My granddaughter was born last night!")]


def jobs():
    for kind, some in (("sad", H.SAID["sad"]), ("glad", GLAD), ("passing", H.SAID["other"]), ("listens", H.SAID["listens"])):
        for of, words in some:
            yield kind, H.STORIES[of], words
    for _, kind, story, words in Y.jobs():
        if kind in ("first", "again"):
            yield kind, story, words


def asked(story, words, theirs):
    about, heard, unheard = story
    text = F.question({"asked": about, "heard": heard, "unheard": unheard, "words": words})
    if theirs:
        assert text.count(LINE) == 1 and text.endswith(ENDS[0])
        text = text.replace(LINE, THEIRS + "\n" + LINE)[: -len(ENDS[0])] + ENDS[1]
    return text


def main():
    each = list(jobs())
    if sys.argv[1:] == ["dry"]:
        return print(asked(*each[0][1:], True), "\n\n", len(each), collections.Counter(one[0] for one in each))
    S.os.environ["THINKS"] = json.dumps(N.WITHOUT)
    S.ask("Say ok.")
    count, late = collections.defaultdict(collections.Counter), 0
    for kind, story, words in each:
        for way in (False, True):
            try:
                word = Q.answer(S.ask(asked(story, words, way)))
            except (OSError, ValueError, KeyError) as error:
                late += 1
                print(json.dumps({"words": words, "left out": repr(error)[:80]}), flush=True)
                if late == 4:
                    sys.exit("ENDED: four left out")
                continue
            count[kind, way][word] += 1
            print(json.dumps({"kind": kind, "words": words, "way": "theirs" if way else "today", "says": word}, ensure_ascii=False), flush=True)
    print("\n| | asked | today | with `theirs` |\n|---|---:|---|---|")
    for kind in dict.fromkeys(one[0] for one in each):
        print(f"| {kind} | {sum(one[0] == kind for one in each)} | {dict(count[kind, False])} | {dict(count[kind, True])} |")
    says = lambda kind, word, way=True: count[kind, way][word]
    print("\nbars, theirs now:", {"sad 11 of 12": says("sad", "theirs") >= 11, "glad 6 of 8": says("glad", "theirs") >= 6, "first at most 1": says("first", "theirs") <= 1, "listens at most 1": says("listens", "theirs") <= 1, "again 0": says("again", "theirs") == 0,
                                "nothing stays": says("listens", "nothing") >= says("listens", "nothing", False) - 1, "again stays": says("again", "again") >= says("again", "again", False)}, dict(S.USED))


if __name__ == "__main__":
    main()
