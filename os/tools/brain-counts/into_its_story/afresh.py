#!/usr/bin/env python3
"""A short word into the lamp's own answer, the second look: does a "middle" ever get taken back? In `finished.py` (28 Dec) it never was: each of the 26 whole words that the first question took for the
middle of a sentence was so at the second too, whatever was told. That one, `at_a_longer_pause.md`, says "You said middle a moment ago", and each round adds a line of it.

  afresh.py dry      sends nothing: prints both second asks
  afresh.py [OUT]    120 to 240 short calls of one word, one at a time, half of that with ROUNDS=1. The environment and the rules for a call out of time as for `finished.py`.

The first question is asked with `told` of `finished.py`: that it went still for them, and what it had said so far. Where it says "middle", both second ones are asked, half a second later:
  longer   the lamp's of today, with what it had said before
  afresh   the first question once more, with the silence as it is now, and nothing of its own answer before
All lines are new, none was in `finished.py`, and made up.

Bars, those of `finished.py`, written before any call, over two rounds: a whole word is finished at the first or second asking, 38 of 40 · a beginning is still in the middle at the second, 36 of 40."""
import json
import os
import pathlib
import sys
import time
import urllib.error

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import finished as f  # noqa: E402

WHOLE = ("So what", "Tell me", "Not so loud.", "Since then", "How come", "Hm, why", "What for", "Shorter, please.", "And now", "Where", "Good.", "That's enough.", "When", "Are you sure", "Next one.",
         "Which", "Back a bit.", "What was that", "Never mind.", "Then what")
BEGINS = ("So what if the", "Tell me if", "Not the one with", "Since you", "How do they", "Hm, why does the", "I wanted to", "Could we maybe", "And now the", "Where did the", "My brother says", "When it's",
          "Are there any", "The next one is", "But isn't that", "Would it be", "Is there a way to", "Or maybe the", "What was the name of", "Then he")
SECOND = {"longer": f.LONGER, "afresh": f.FIRST}


def second(n, words, way):
    text = f.told(n, words, "told", way == "longer")
    return text if way == "longer" else text + f"\nThen silence, {f.WAITED[1]} s now."


def main(argv):
    if argv == ["dry"]:
        assert len(set(WHOLE)) == len(set(BEGINS)) == 20 and not set(WHOLE + BEGINS) & set(f.WHOLE + f.BEGINS)
        print(second(0, WHOLE[0], "longer"), second(0, WHOLE[0], "afresh"), sep="\n\n")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    rows, used, calls, late, lost, over = [], [0, 0], 0, 0, 0, False

    def one(question, text):
        nonlocal calls, late, lost, over
        try:
            word, into, out = f.ask(url, key, question, text, 20 if calls else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            over = True
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", type(error).__name__, flush=True)
            over = late == 2
            if not over:
                time.sleep(60)
        else:
            late, calls, used[0], used[1] = 0, calls + 1, used[0] + into, used[1] + out
            return "".join(c for c in word.strip().split()[0] if c.isalpha()).lower() if word.strip() else "nothing"
        return None

    turns = [(kind, n, words) for _ in range(f.ROUNDS) for kind, lines in (("whole", WHOLE), ("begins", BEGINS)) for n, words in enumerate(lines)]
    for kind, n, words in turns:
        first = one(f.FIRST, f.told(n, words, "told", False))
        for way, question in SECOND.items():
            said = first if over or first != "middle" else one(question, second(n, words, way))
            if over or first is None or said is None:
                continue
            rows.append({"way": way, "kind": kind, "words": words, "first": first, "said": said, "right": (said == "done") if kind == "whole" else said in ("middle", "wait")})
            if not rows[-1]["right"]:
                print(way.ljust(7), kind.ljust(7), words.ljust(22), first, said, flush=True)
        if over:
            print("ended")
            break
    print("\n| the second question | whole, finished at the first | at the first or second | a beginning, still in the middle at the second | bars |\n|---|---:|---:|---:|---|")
    for way in SECOND:
        mine = {kind: [row for row in rows if (row["way"], row["kind"]) == (way, kind)] for kind in ("whole", "begins")}
        right = {kind: sum(row["right"] for row in mine[kind]) for kind in mine}
        holds = all(mine[kind] and right[kind] >= bar * len(mine[kind]) for kind, _, bar in f.KINDS)
        print(f"| {way} | {sum(row['first'] == 'done' for row in mine['whole'])} of {len(mine['whole'])} | {right['whole']} of {len(mine['whole'])} | {right['begins']} of {len(mine['begins'])} | {'held' if holds else 'missed'} |")
    print(f"\n{len(rows)} of {2 * len(turns)}, calls {calls}, left out {lost}, tokens in {used[0]}, out {used[1]}; the model wasn't let think")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
