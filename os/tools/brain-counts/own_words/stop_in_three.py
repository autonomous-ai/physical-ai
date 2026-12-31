#!/usr/bin/env python3
"""A sound like "stop" over the lamp's own voice, in three small questions: said to it? a stop? its own word, written wrong?

    URL=… KEY=… MODEL=… python3 -B stop_in_three.py

told_to_stop.py's count, 29 Dec: "did somebody tell you to stop?" finds 63 of 64 real ones, and takes 25 of 64 sounds of the lamp's own and 13 of 24 words
to others for one too. "Whom was it said to?" (`for_me.md`, as today, without "own" among its answers) let no word to others through, and is no answer to what was said. What the model
was never told is what in the words differs from the lamp's own (`differs.py`). A sound ends the talk when it was said to the lamp, was a stop or a
wait, and isn't the lamp's own word: three questions side by side, none sees another's answer.
The moments of the two counts before are "known"; `blind.py` was written by somebody who saw none of them, nor the wording. **The bars go by the blind ones:**
a real stop or wait ends its talk 29 of 32 or more; its own voice at most 1 of 32; a word to somebody else at most 2 of 24.
Some 960 calls of one word, one after the other, five to six minutes. Two late in a row, or a refusal, end it."""
import json
import time
import urllib.error

import blind
import differs
import stop_or_own as first
import told_to_stop as second

KINDS = (("its own voice, blind", blind.BLIND_OWN), ("somebody's stop, blind", blind.BLIND_SOMEBODY), ("to somebody else, blind", blind.BLIND_OTHERS),
         ("its own voice, known", first.OWN + second.OWN), ("somebody's stop, known", first.SOMEBODY + second.SOMEBODY), ("to somebody else, known", second.OTHERS))
ENDS, ITS = ("stop", "wait"), ("lamp", "stop", "wait")
WAYS = {
    "a stop?": lambda said: said["stop"] in ENDS,
    "and to it?": lambda said: said["stop"] in ENDS and said["whom"] in ITS,
    "and not its own? (all three)": lambda said: said["stop"] in ENDS and said["whom"] in ITS and said["own"] != "yes",
    "all three, own as today": lambda said: said["stop"] in ENDS and said["whom"] in ITS and said["own today"] != "yes"}
ALL = "and not its own? (all three)"


def main():
    text = {name: (first.MIND / f"{name}.md").read_text() for name in ("for_me", "own_words", "stop_word", "own_word")}
    rows, took, lates = [], [], 0
    for kind, moments in KINDS:
        for saying, heard in moments:
            told = f'You were saying: "{saying}"\nYour microphone heard: "{heard}"\n'
            other = told + differs.told(saying, heard) + "\n"
            asks = {"whom": (text["for_me"], first.told(saying, heard, True)), "stop": (text["stop_word"], other + "Did somebody tell you to stop or to wait?"),
                    "own": (text["own_word"], other + "Is all of it your own voice?"), "own today": (text["own_words"], told + "Are these your own words, come back?")}
            said = {}
            for name, (system, user) in asks.items():
                began = time.monotonic()
                try:
                    said[name] = first.ask(system, user)
                except urllib.error.HTTPError as error:
                    print(f"**Ended: refused ({error.code}).**")
                    return tell(rows, took)
                except (OSError, ValueError, KeyError) as error:
                    lates += 1
                    print(json.dumps({"kind": kind, "left out": type(error).__name__}), flush=True)
                    if lates == 2:
                        print("**Ended: two in a row had no answer.**")
                        return tell(rows, took)
                    break
                lates = 0
                took.append(time.monotonic() - began)
            if len(said) == len(asks):
                rows.append((kind, heard, said))
    return tell(rows, took)


def tell(rows, took):
    print("| ends its talk | " + " | ".join(WAYS) + " |\n|---|" + "---:|" * len(WAYS))
    for kind, _ in KINDS:
        some = [said for of, _, said in rows if of == kind]
        print(f"| {kind} | " + " | ".join(f"{sum(map(ends, some))} of {len(some)}" for ends in WAYS.values()) + " |")
    wrong = [f"{heard} ({', '.join(f'{name} {answer}' for name, answer in said.items())})" for kind, heard, said in rows
             if WAYS[ALL](said) != kind.startswith("somebody's")]
    print(f"\nwrong, all three: {' · '.join(wrong) or 'none'}")
    if took:
        took.sort()
        print(f"\nTook {took[len(took) // 2]:.2f} s in the middle, nine in ten {took[len(took) * 9 // 10]:.2f} s, the longest {took[-1]:.1f} s.")
    print(f"Used: {first.USED['calls']} calls, {first.USED['in']} tokens in, {first.USED['out']} out.")


if __name__ == "__main__":
    main()
