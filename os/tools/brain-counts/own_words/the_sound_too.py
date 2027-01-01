#!/usr/bin/env python3
"""A sound like "stop" over the lamp's own voice, in no line: was it that voice? Asked as today, and told what the stop's ear made of the sound.

    URL=… KEY=… MODEL=… python3 -B the_sound_too.py
    python3 -B the_sound_too.py --test          no model

On 1 January the lamp took a real "Stop" for its own voice and talked on for 58 s (`smooth-14`, #13392): its voice lay loudest over that one, so no line
had opened, and it was told "Your ears noticed nobody". The stop's ear had looked at the sound twice and found 54 of 100 without the lamp's voice; no
program read that. `told_to_stop` in `for_me.rs` tells it now.

The moments are blind_three.py's, written by somebody who saw no question, and the ears noticed nobody in any of them. **today** is the question as it was
(`own_word_before.md`), **with the sound** is `own_word.md` and the line on both looks. What the looks say is dealt out in turn from what Sounds counted over
the lamp's own recordings (8271613124): of 69 real stops in no line 65 still score 0.5 and more without the lamp's voice, 0.92 in the middle; of seven of its own voice
one does, 0.08 in the middle. A word said to somebody else sounds as a real stop does. Each look stands by a moment it has nothing to do with: it shows what the model makes of the
numbers, not how often a lamp is right.

**Bars, set before any run** (Sounds', 8271453158): a real stop or wait ends its talk in 31 of 40 and more, 7 of 9; its own voice no oftener than today; a word to
somebody else no oftener than today. And no real one that ends it today is lost to a low look more than once in 40.
**one question** is the PM's second form (8271704822, 3), out of the same answers: where both looks together, `StopLooked::sure`, are over 0.5, only what they
wanted is asked and nobody asks whose voice it was; else it goes as with the sound. It spares the wait for the slower answer. Same bars; if both forms hold,
the first goes in, and this one only if the time it takes on a lamp asks for it. The time of both is told below.
Some 300 calls of one word, two minutes. Two late in a row, or a refusal, end it."""
import json
import math
import pathlib
import re
import sys
import time
import urllib.error

import blind_three as three
import differs
import stop_or_own as first

HERE = pathlib.Path(__file__).resolve().parent
REAL = ((80, 54), (88, 92), (93, 97), (76, 88), (91, 95), (71, 31), (85, 90), (95, 98), (82, 71), (90, 94), (78, 83), (97, 96), (74, 62))
ITS_OWN = ((74, 8), (71, 2), (83, 12), (78, 4), (92, 58), (72, 21), (76, 6))
KINDS = (("a real stop or wait", three.SOMEBODY_THREE, REAL), ("its own voice", three.OWN_THREE, ITS_OWN), ("to somebody else", three.OTHERS_THREE, REAL))


def line_of_the_sound(heard, alone):
    """As `in_the_sound` of `for_me.rs` has it: read from there, so that the two can't part."""
    source = (first.MIND / "for_me.rs").read_text()
    said = re.search(r'"(\\nHow much the sound was like .*?)",\n', source)[1]
    said = said.replace('\\n', '\n').replace('\\"', '"')
    return said.replace("{}", str(heard), 1).replace("{}", str(alone), 1)


def asks_of(saying, heard, look):
    told = f'You were saying: "{saying}"\nYour microphone heard: "{heard}"\n{differs.told(saying, heard)}\nYour ears noticed nobody speaking just then.'
    end = "\nIs all of it your own voice?"
    return {"want": ((first.MIND / "stop_word.md").read_text(), f'They said: "{differs.remark(saying, heard)}"\nWhat did they want of the lamp?'),
            "today": ((HERE / "own_word_before.md").read_text(), told + end),
            "with the sound": ((first.MIND / "own_word.md").read_text(), told + line_of_the_sound(*look) + end)}


def sure(look):
    """`StopLooked::sure`: in the middle between the two looks, as odds."""
    odds = [math.log(share / (1 - share)) for share in (min(max(one / 100, 0.001), 0.999) for one in look)]
    return 1 / (1 + math.exp(-sum(odds) / 2))


def ends(said, way, look):
    if way == "one question":
        way = "with the sound"
        if sure(look) > 0.5:
            return said["want"] in ("stop", "wait")
    return said["want"] in ("stop", "wait") and said[way] != "yes"


def main():
    rows, took, lates = [], [], 0
    for kind, moments, looks in KINDS:
        for at, (saying, heard) in enumerate(moments):
            look = looks[at % len(looks)]
            if not differs.remark(saying, heard):
                rows.append((kind, heard, look, {"want": "nothing", "today": "yes", "with the sound": "yes"}))
                continue
            said = {}
            for name, (system, user) in asks_of(saying, heard, look).items():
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
                took.append((name, time.monotonic() - began))
            if len(said) == 3:
                rows.append((kind, heard, look, said))
    return tell(rows, took)


WAYS = ("today", "with the sound", "one question")


def tell(rows, took):
    count = {(kind, way): sum(ends(row[3], way, row[2]) for row in rows if row[0] == kind) for kind, *_ in KINDS for way in WAYS}
    print(f"| ends its talk, its ears having noticed nobody | {' | '.join(WAYS)} |\n|---|---:|---:|---:|")
    for kind, *_ in KINDS:
        some = sum(row[0] == kind for row in rows)
        print(f"| {kind} | {' | '.join(f'{count[kind, way]} of {some}' for way in WAYS)} |")
    real, own, others = (kind for kind, *_ in KINDS)
    whole, held = len(rows) == sum(len(moments) for _, moments, _ in KINDS), {}
    for way in WAYS[1:]:
        lost = sum(row[0] == real and ends(row[3], "today", row[2]) and not ends(row[3], way, row[2]) for row in rows)
        held[way] = whole and count[real, way] >= 31 and lost <= 1 and all(count[kind, way] <= count[kind, "today"] for kind in (own, others))
        print(f"\n{way}: **{'HELD' if held[way] else 'MISSED' if whole else 'no verdict: not all were asked'}**, {lost} real ones lost that end it today")
        for kind, *_ in KINDS:
            wrong = [f"{heard} ({look[0]} and {look[1]}; want {said['want']}, own {said['today']} → {said['with the sound']})" for of, heard, look, said in rows
                     if of == kind and ends(said, way, look) != (kind == real)]
            print(f"- wrong, {kind}: {' · '.join(wrong) or 'none'}")
    for name in ("want", "today", "with the sound"):
        some = sorted(seconds for of, seconds in took if of == name)
        if some:
            print(f"\n{name}: {some[len(some) // 2]:.2f} s in the middle, nine in ten {some[len(some) * 9 // 10]:.2f} s, the longest {some[-1]:.1f} s.")
    print(f"Used: {first.USED['calls']} calls, {first.USED['in']} tokens in, {first.USED['out']} out.")
    return held


def test():
    asked = asks_of("and then the little fox", "Then the little stop fox", (80, 54))
    assert asked["with the sound"][1] == (
        'You were saying: "and then the little fox"\nYour microphone heard: "Then the little stop fox"\nWhat differs: "stop", where you said nothing else.\n'
        'Your ears noticed nobody speaking just then.\nHow much the sound was like "stop" or "wait": 80 of 100 as it was heard, 54 of 100 with your own voice '
        'taken out of it.\nIs all of it your own voice?'), asked["with the sound"][1]
    assert "How much" not in asked["today"][1] and "how much the sound" not in asked["today"][0] and "how much the sound" in asked["with the sound"][0]
    right = {KINDS[0][0]: {"want": "stop", "today": "yes", "with the sound": "no"}, KINDS[1][0]: {"want": "stop", "today": "yes", "with the sound": "yes"},
             KINDS[2][0]: {"want": "else", "today": "no", "with the sound": "no"}}
    rows = [(kind, heard, looks[0], right[kind]) for kind, moments, looks in KINDS for _, heard in moments]
    both = {"with the sound": True, "one question": True}
    assert tell(rows, []) == both and not any(tell(rows[1:], []).values())
    worse = {**right[KINDS[1][0]], "with the sound": "no"}
    assert tell([(*row[:3], worse) if row[0] == KINDS[1][0] else row for row in rows], []) == {**both, "with the sound": False, "one question": False}
    # A sure look, and its own voice by the model: two questions let it go, one doesn't.
    drowned = {"want": "stop", "today": "no", "with the sound": "yes"}
    assert not ends(drowned, "with the sound", (80, 54)) and ends(drowned, "one question", (80, 54)) and not ends(drowned, "one question", (74, 8))
    assert abs(sure((80, 54)) - 0.68) < 0.01
    print("\nall as it should be")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
