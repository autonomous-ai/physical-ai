#!/usr/bin/env python3
"""A sound like "stop" over the lamp's own voice, in three small questions, each with only what it needs.

    URL=… KEY=… MODEL=… python3 -B stop_and_whose.py

stop_in_two.py's count, 29 Dec, blind, the ears right: 31 of 32 real ones and 1 of 32 of the lamp's own voice, both within their bars, and 9 of 32 said to
others, bar 2. "What did they want of the lamp?" takes for granted that they wanted something of it. So whose stop it is stands by itself now
(`whose_stop.md`, beside this script), by their words alone; and one shared "the" no longer cuts their sentence in two (`differs.py`).
It ends the talk when they wanted a stop or a wait, it is the lamp's, and it wasn't the lamp's own voice.
`blind_three.py` was written by somebody who saw no line and no question; **the bars go by it alone,** the ears right: a real stop or wait ends it 36 of 40
or more, its own voice at most 1 of 32, a word to somebody else at most 3 of 40.
Some 1,000 calls of one word, one after the other, six minutes. Two late in a row, or a refusal, end it.

**It came to** (29 Dec, 01:06, blind, the ears right): with whose it is 32 of 40, 0 of 32, 0 of 40; **without it 39 of 40, 0 of 32, 0 of 40.** So the lamp asks two
questions, over their sentence whole, and not the third: "Hold on a second." was "other", as if they themselves held on."""
import json
import pathlib
import time
import urllib.error

import blind
import blind_three as three
import blind_two as two
import differs
import stop_or_own as first
import told_to_stop as second

KINDS = (("its own voice, blind", three.OWN_THREE), ("somebody's stop, blind", three.SOMEBODY_THREE), ("to somebody else, blind", three.OTHERS_THREE),
         ("its own voice, known", blind.BLIND_OWN + two.OWN_TWO), ("somebody's stop, known", blind.BLIND_SOMEBODY + two.SOMEBODY_TWO),
         ("to somebody else, known", second.OTHERS + blind.BLIND_OTHERS + two.OTHERS_TWO))
NOTICED = {True: "Your ears noticed somebody speaking just then.", False: "Your ears noticed nobody speaking just then."}


def ends(said, noticed):
    return said["want"] in ("stop", "wait") and said["whose"] == "lamp" and said[noticed] != "yes"


def main():
    own, want = ((first.MIND / f"{name}.md").read_text() for name in ("own_word", "stop_word"))
    whose = pathlib.Path(__file__).with_name("whose_stop.md").read_text()
    rows, took, lates = [], [], 0
    for kind, moments in KINDS:
        for saying, heard in moments:
            remark = differs.remark(saying, heard)
            if not remark:
                rows.append((kind, heard, remark, {"want": "nothing", "whose": "nobody", True: "yes", False: "yes"}))
                continue
            right = not kind.startswith("its own")
            told = f'You were saying: "{saying}"\nYour microphone heard: "{heard}"\n{differs.told(saying, heard)}\n'
            asks = {"want": (want, f'They said: "{remark}"\nWhat did they want of the lamp?'),
                    "whose": (whose, f'They said: "{remark}"\nWho or what is it that stops, waits or holds?')}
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
    print("| ends its talk | the ears right | the ears wrong | without whose it is |\n|---|---:|---:|---:|")
    wrong = []
    for kind, _ in KINDS:
        some, right = [row for row in rows if row[0] == kind], not kind.startswith("its own")
        cells = [f"{sum(ends(said, noticed) for *_, said in some)} of {len(some)}" if all(noticed in said for *_, said in some) else "–" for noticed in (right, not right)]
        print(f"| {kind} | {' | '.join(cells)} | {sum(said['want'] in ('stop', 'wait') and said[right] != 'yes' for *_, said in some)} of {len(some)} |")
        wrong += [f"{heard} (they said: {remark or 'nothing'}; want {said['want']}, whose {said['whose']}, own {said[right]})" for _, heard, remark, said in some
                  if ends(said, right) != kind.startswith("somebody's")]
    print(f"\nwrong, the ears right: {' · '.join(wrong) or 'none'}")
    if took:
        took.sort()
        print(f"\nTook {took[len(took) // 2]:.2f} s in the middle, nine in ten {took[len(took) * 9 // 10]:.2f} s, the longest {took[-1]:.1f} s.")
    print(f"Used: {first.USED['calls']} calls, {first.USED['in']} tokens in, {first.USED['out']} out.")


if __name__ == "__main__":
    main()
