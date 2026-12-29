#!/usr/bin/env python3
"""A sound like "stop" over the lamp's own voice, in two small questions, each with only what it needs.

    URL=… KEY=… MODEL=… python3 -B stop_in_two.py

stop_in_three.py's count, 29 Dec: 28 of 32 real ones, 4 of 32 of the lamp's own, 10 of 24 said to others; no wording was tried again on those lines.
1. "Is it my own voice?" (`own_word.md`) is told one fact more: whether the ears had noticed somebody speaking (`hearing/turn`). At 30 sounds like it
   of the lamp's own voice in 39 minutes on the lamp, they had at 1.
2. "What did they want?" (`stop_word.md`) sees the other's words alone, cut out of the lamp's by comparing the two texts (`differs.remark`).
Where nothing differs from its own words nobody else said a thing, and nothing is asked. It ends the talk when 1 says no and 2 says stop or wait.
`blind_two.py` was written by somebody who saw no line and no question; **the bars go by it alone,** its own voice with nobody noticed, people with somebody:
a real stop or wait ends it 29 of 32 or more, its own voice at most 1 of 32, a word to somebody else at most 2 of 32.
Beside it, no bar: the ears wrong (they notice somebody at its own voice, or nobody at a person). How often that is, only the lamp shows.
Some 700 calls of one word, one after the other, four minutes. Two late in a row, or a refusal, end it."""
import json
import time
import urllib.error

import blind
import blind_two as two
import differs
import stop_or_own as first
import told_to_stop as second

KINDS = (("its own voice, blind", two.OWN_TWO), ("somebody's stop, blind", two.SOMEBODY_TWO), ("to somebody else, blind", two.OTHERS_TWO),
         ("its own voice, known", first.OWN + second.OWN + blind.BLIND_OWN), ("somebody's stop, known", first.SOMEBODY + second.SOMEBODY + blind.BLIND_SOMEBODY),
         ("to somebody else, known", second.OTHERS + blind.BLIND_OTHERS))
NOTICED = {True: "Your ears noticed somebody speaking just then.", False: "Your ears noticed nobody speaking just then."}


def ends(said, noticed):
    return said["want"] in ("stop", "wait") and said[noticed] != "yes"


def main():
    own, want = ((first.MIND / f"{name}.md").read_text() for name in ("own_word", "stop_word"))
    rows, took, lates = [], [], 0
    for kind, moments in KINDS:
        for saying, heard in moments:
            remark = differs.remark(saying, heard)
            if not remark:
                rows.append((kind, heard, remark, {"want": "nothing", True: "yes", False: "yes"}))
                continue
            right = not kind.startswith("its own")
            told = f'You were saying: "{saying}"\nYour microphone heard: "{heard}"\n{differs.told(saying, heard)}\n'
            asks = {"want": (want, f'They said: "{remark}"\nWhat did they want of the lamp?')}
            for noticed in (True, False) if "blind" in kind else (right,):
                asks[noticed] = (own, f"{told}{NOTICED[noticed]}\nIs all of it your own voice?")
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
                rows.append((kind, heard, remark, said))
    return tell(rows, took)


def tell(rows, took):
    print("| ends its talk | the ears right | the ears wrong | asked only what they wanted |\n|---|---:|---:|---:|")
    wrong = []
    for kind, _ in KINDS:
        some, right = [row for row in rows if row[0] == kind], not kind.startswith("its own")
        cells = [f"{sum(ends(said, noticed) for *_, said in some)} of {len(some)}" if all(noticed in said for *_, said in some) else "–" for noticed in (right, not right)]
        print(f"| {kind} | {' | '.join(cells)} | {sum(said['want'] in ('stop', 'wait') for *_, said in some)} of {len(some)} |")
        wrong += [f"{heard} (they said: {remark or 'nothing'}; want {said['want']}, own {said[right]})" for _, heard, remark, said in some
                  if ends(said, right) != kind.startswith("somebody's")]
    print(f"\nwrong, the ears right: {' · '.join(wrong) or 'none'}")
    if took:
        took.sort()
        print(f"\nTook {took[len(took) // 2]:.2f} s in the middle, nine in ten {took[len(took) * 9 // 10]:.2f} s, the longest {took[-1]:.1f} s.")
    print(f"Used: {first.USED['calls']} calls, {first.USED['in']} tokens in, {first.USED['out']} out.")


if __name__ == "__main__":
    main()
