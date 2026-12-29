#!/usr/bin/env python3
"""They come back to an answer from before. Is a "nothing first" said at once enough, where the talk calls nothing?

    older_and_nothing_else.py dry | older_and_nothing_else.py      as `deed_or_story.py`; 76 lines, some 220 calls, one at a time, three to eight minutes

Reviewer 1 on #13165 (8195900770, 30 Dec): once an older rest was known to be wanted, "what do they want before it?" was asked of the model that thinks alone, and the lamp waited 1.3 to 11.5 s for one
word. For the one cut just now a "nothing" said at once already ends that, where the talk calls nothing at all (`yes_at_once.py`). Here the same for an older one.
- `only`   30 lines that come back to it and want nothing else, from `since_then.py` and `asked_again.py`
- `first`  16 that want something told, done or changed before it goes on, in the same line. No question has seen them
- `not`    30 for which an older one was picked and isn't wanted: the same question again, or another about the same thing (Builder 3, 8196463336). Three such were read on the lamp that night. There a
           "nothing" throws the talk's own answer away and only the old one is said
Each has the quick question and the talk's first round. Where the two together would let the rest go at once, and for every `not`, the model that thinks is asked too, to see what it would have said.

Bars, set before any call, in 8195900770 and Builder 4's 8196077018:
 - `only`: at least 27 of 30 go on at once
 - `first`: at most 1 of 16 goes on at once
 - `not`: their own answer is lost in at most 2 of 30 more than with the model that thinks alone. Lost: it goes on at once, or that model says "nothing"
Missed: an older rest waits for the model that thinks, as today."""
import collections
import json
import sys
import time

import deed_or_story as D
import yes_at_once as Y

A, B, N, T, S, Q = D.A, D.B, D.N, D.T, Y.S, Y.Q
ONLY = [*A.BACK, *B.BACK, *B.NEW_BACK[:2]]
FIRST = [(0, "How long is a story like that? And then go on with it."), (0, "Was the woman old? Then tell me the rest."), (0, "Louder, please, and then on with the village."), (0, "Tell it in a whisper from here, the one with the basket."),
         (1, "Is it the same on the moon? And then the rest about the sky."), (1, "What does scatter mean? Then go on about the sky."), (1, "Dim your light, and then finish the sky."), (2, "Which soap, by the way? And then the rest about the wax."),
         (2, "Will the card scratch the wood? And after that, go on."), (2, "Slower this time, please. You were at the wax."), (3, "How cold is it up there in May? And then the rest of the list."), (3, "Remind me at six to pack, and then what else goes in?"),
         (4, "What's the liquid called? And then go on with the fridge."), (4, "Is that why mine hums? And the rest about the fridge, please."), (5, "How cool is cool, in degrees? Then the rest about sleeping."), (5, "Quieter, she's asleep. And go on about falling asleep.")]


def main():
    each = [("only", of, words) for of, words in ONLY] + [("first", of, words) for of, words in FIRST] + [("not", of, words) for of, words in A.AGAIN + A.BESIDE]
    if sys.argv[1:] == ["dry"]:
        about, whole = B.ANSWERS[ONLY[0][0]]
        assert (len(ONLY), len(FIRST), len(each), len({words for _, _, words in each})) == (30, 16, 76, 76)
        return print(Y.F.question({"asked": about, "heard": B.cut(whole)[0], "unheard": B.cut(whole)[1], "words": ONLY[0][1]}), collections.Counter(one[0] for one in each))
    lane, rows = T.every.Lane(), []
    S.ask("Say ok.")
    for kind, of, words in each:
        about, whole = B.ANSWERS[of]
        story = (about, *B.cut(whole))
        first = T.every.kept()["first"]
        ask = T.every.with_line(first, words)
        try:
            began = time.monotonic()
            what = Y.before_it(story, words, False)
            short = time.monotonic() - began
            talk = lane.ask([*ask[:-1], {"role": "user", "content": D.NOTE.format(about)}, ask[-1]], first["tools"])
            if talk is None:
                continue
            calls = [name for name, _ in talk[1]]
            row = {"kind": kind, "words": words, "what": what, "calls": calls, "at once": what == "nothing" and not calls, "s": [round(short, 1)]}
            if row["at once"] or kind == "not":
                began = time.monotonic()
                row["thinks"] = Y.before_it(story, words, True)
                row["s"].append(round(time.monotonic() - began, 1))
        except (OSError, ValueError, KeyError) as error:
            print(json.dumps({"words": words, "left out": repr(error)[:80]}), flush=True)
            continue
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| | asked | goes on at once | of these the one that thinks says nothing | first | again |\n|---|---:|---:|---:|---:|---:|")
    count = {}
    for kind in ("only", "first", "not"):
        some = [row for row in rows if row["kind"] == kind]
        now = [row["thinks"] for row in some if row["at once"]]
        count[kind] = len(some), len(now)
        print(f"| {kind} | {len(some)} | {len(now)} | {now.count('nothing')} | {now.count('first')} | {now.count('again')} |")
    whole = [count[kind][0] for kind in ("only", "first", "not")] == [30, 16, 30]
    others = [row for row in rows if row["kind"] == "not"]
    today = sum(row["thinks"] == "nothing" for row in others)
    new = sum(row["at once"] or row["thinks"] == "nothing" for row in others)
    print(f"\nnot wanted, their own answer lost: {today} of {len(others)} with the model that thinks alone, {new} with this")
    took = [sorted(row["s"][at] for row in rows if len(row["s"]) > at) for at in (0, 1)]
    print("\nbars:", {"every line was asked": whole, "only, at least 27 of 30": count["only"][1] >= 27, "first, at most 1 of 16": whole and count["first"][1] <= 1, "not, at most 2 more": whole and new <= today + 2},
          "at once, thinking: middle and longest, s", [(one[len(one) // 2], one[-1]) for one in took if one], dict(lane.used), dict(S.USED))


if __name__ == "__main__":
    main()
