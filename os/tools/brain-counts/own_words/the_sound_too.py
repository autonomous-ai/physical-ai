#!/usr/bin/env python3
"""A sound like "stop" over the lamp's own voice, in no line: was it that voice? How is what the stop's ear found in the sound told, so that it helps?

    URL=… KEY=… MODEL=… python3 -B the_sound_too.py
    … python3 -B the_sound_too.py --again      today and "its verdict" alone, what must not end its talk, three times each
    python3 -B the_sound_too.py --test          no model

On 1 January the lamp took a real "Stop" for its own voice and talked on for 58 s (`smooth-14`, #13392): its voice lay loudest over that one, so no line
had opened, and it was told "Your ears noticed nobody". The stop's ear had looked at the sound twice and found 54 of 100 without the lamp's voice.

**The first way is out** (print 4733, 1 January, our Qwen): told the two bare numbers, "80 of 100 as it was heard, 54 of 100 with your own voice taken out of
it", 16 of 40 real ones ended its talk, where it was 28. A number without its measure was taken for a no. So here are six ways, each beside today's question:

- **measure**: one number, with what its voice alone leaves of it, as the PM has it (8271903157).
- **measure, and a low one is no no**: the same, and that a soft word goes out with the lamp's voice. Of 69 real stops in no line seven leave less than 20.
- **ears**: no number at all. That the ears noticed nobody is told with what it is worth over the lamp's voice: of 164 stops heard there 69 opened no line.
- **both**: the ears' worth and the measure with its second half.
- **its verdict**, the laptop team's (8272217881): no number, what the two looks mean, and only where both together pass `pai-stop`'s own 0.524. Else as today.
- **its verdict, else ears**: the same, and where they don't pass, the ears with what they're worth.

The moments are blind_three.py's, written by somebody who saw no question. The looks are Sounds' (8271892521), from nine recordings of the lamp's microphone, as
the lamp takes them: 69 real stops in no line, and seven sounds of its own voice. Each look stands by a moment it has nothing to do with: this shows what
the model makes of the words, not how often a lamp is right. The real ones are asked a second time as if the ears had noticed somebody, for there a stop lands today.

**Bars, set before any run.** A real stop or wait ends its talk in 31 of 40 and more, and at most one that ends it today is lost; with somebody noticed at most one of
40 is lost; its own voice and a word to somebody else end it no oftener than today. Of two that hold, the one with more real ones, then the shorter.
**One question** is the PM's other form (8271704822), out of the same answers: where both looks together are over 0.5 nobody asks whose voice it was.
Some 850 calls of one word, seven minutes. Two late in a row, or a refusal, end it.

**The last run, `--again`** (print 4735: "its verdict" ended 39 of 40 real ones and lost none; its own voice ended it 2 times where today's ended it 1, and today's
own way had moved by one between two runs). So its own voice and the words to somebody else are asked three times each. Bar: over the three runs "its verdict" ends its
talk no oftener than today, in each of the two kinds. Whichever it is, no fourth run. At most 650 calls, fewer as a word that isn't a stop is asked no further."""
import json
import math
import pathlib
import sys
import time
import urllib.error

import blind_three as three
import differs
import stop_or_own as first

HERE = pathlib.Path(__file__).resolve().parent
REAL = (
    (97, 94), (82, 87), (82, 83), (34, 89), (80, 76), (89, 87), (54, 2), (60, 91), (63, 87), (65, 96), (36, 92), (98, 98), (81, 83), (80, 95),
    (85, 43), (96, 90), (45, 51), (75, 78), (59, 67), (97, 97), (78, 89), (79, 75), (73, 64), (30, 10), (89, 96), (57, 61), (99, 67), (57, 49),
    (53, 95), (97, 92), (49, 99), (48, 75), (84, 99), (63, 99), (65, 90), (52, 41), (50, 75), (40, 85), (94, 53), (82, 93), (93, 99), (74, 41),
    (46, 75), (56, 92), (38, 29), (32, 9), (97, 87), (69, 99), (62, 85), (100, 97), (67, 99), (91, 97), (32, 2), (47, 91), (59, 85), (32, 16),
    (92, 99), (50, 91), (87, 77), (92, 72), (72, 14), (43, 87), (80, 88), (88, 97), (38, 86), (55, 96), (70, 99), (55, 18), (99, 99),
)
ITS_OWN = (
    (44, 31), (31, 4), (36, 8), (54, 8), (92, 57), (77, 6), (54, 2),
)
KINDS = (("a real stop or wait", three.SOMEBODY_THREE, REAL), ("its own voice", three.OWN_THREE, ITS_OWN), ("to somebody else", three.OTHERS_THREE, REAL))
TODAY, ONE = "today", "one question"
MEASURE = ('\nWith your own voice taken out of that sound, it was like "stop" or "wait" to {} of 100. Your voice alone leaves about 8, '
           "and somebody's stop most often more than 80.")
SOFT = " A low number doesn't say that nobody spoke: a soft word goes out together with your voice."
EARS = "Your ears noticed nobody speaking just then, but over your own voice they miss four people in ten."
VERDICT = '\nYour ear for "stop" listened twice, once with your own voice taken out, and takes it for a real one: likely somebody in the room.'
# `pai-stop`'s own: from here on both looks together are a stop word to it.
PASSES = 0.524
WAYS = {TODAY: ("", ""), "measure": ("", MEASURE), "measure, and a low one is no no": ("", MEASURE + SOFT), "ears": (EARS, ""), "both": (EARS, MEASURE + SOFT),
        "its verdict": ("", VERDICT), "its verdict, else ears": (EARS, VERDICT)}


def look_for(at, looks):
    """Dealt out in steps, so that forty of the sixty-nine have the low ones in their share."""
    return looks[at * (5 if len(looks) > 7 else 1) % len(looks)]


def asked(saying, heard, look, way, noticed):
    ears, sound = WAYS[way]
    if sound == VERDICT:
        ears, sound = ("", VERDICT) if sure(look) >= PASSES else (ears, "")
    ears = "Your ears noticed somebody speaking just then." if noticed else ears or "Your ears noticed nobody speaking just then."
    told = f'You were saying: "{saying}"\nYour microphone heard: "{heard}"\n{differs.told(saying, heard)}\n{ears}{sound.format(look[1])}'
    return (HERE / "own_word_before.md").read_text(), f"{told}\nIs all of it your own voice?"


def sure(look):
    """`StopLooked::sure`: in the middle between the two looks, as odds."""
    odds = [math.log(share / (1 - share)) for share in (min(max(one / 100, 0.001), 0.999) for one in look)]
    return 1 / (1 + math.exp(-sum(odds) / 2))


def ends(said, way, look, noticed=False):
    if said["want"] not in ("stop", "wait"):
        return False
    if way == ONE:
        return sure(look) > 0.5 or said[TODAY, noticed] != "yes"
    return said[way, noticed] != "yes"


def main():
    rows, took, lates = [], [], 0
    for kind, moments, looks in KINDS:
        for at, (saying, heard) in enumerate(moments):
            look, remark = look_for(at, looks), differs.remark(saying, heard)
            keys = [(way, noticed) for noticed in ((False, True) if kind == KINDS[0][0] else (False,)) for way in WAYS]
            if not remark:
                rows.append((kind, heard, look, {"want": "nothing", **dict.fromkeys(keys, "yes")}))
                continue
            asks = {"want": ((first.MIND / "stop_word.md").read_text(), f'They said: "{remark}"\nWhat did they want of the lamp?'),
                    **{key: asked(saying, heard, look, *key) for key in keys}}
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
                took.append(("what they wanted" if name == "want" else "whose voice", time.monotonic() - began))
                if name == "want" and said["want"] not in ("stop", "wait"):
                    # Nothing ends by any way: whose voice it was needn't be asked.
                    said.update(dict.fromkeys(keys, "-"))
                    break
            if len(said) == len(asks):
                rows.append((kind, heard, look, said))
    return tell(rows, took)


def tell(rows, took):
    real, own, others = (kind for kind, *_ in KINDS)
    ways = [*WAYS, ONE]
    of = {kind: [row for row in rows if row[0] == kind] for kind, *_ in KINDS}
    whole = all(len(of[kind]) == len(moments) for kind, moments, _ in KINDS)

    def count(kind, way, noticed=False):
        return sum(ends(said, way, look, noticed) for _, _, look, said in of[kind])

    def lost(way, noticed):
        return [(heard, look) for _, heard, look, said in of[real] if ends(said, TODAY, look, noticed) and not ends(said, way, look, noticed)]

    print("| ends its talk | " + " | ".join((real, "lost of today's", "the same, somebody noticed", "lost of today's", own, others, "")) + " |\n|---|" + "---:|" * 7)
    held = {}
    for way in ways:
        gone, gone_noticed = lost(way, False), lost(way, True)
        held[way] = (whole and count(real, way) >= 31 and len(gone) <= 1 and len(gone_noticed) <= 1
                     and all(count(kind, way) <= count(kind, TODAY) for kind in (own, others)))
        word = "–" if way == TODAY else "HELD" if held[way] else "MISSED" if whole else "no verdict: not all were asked"
        print(f"| {way} | {count(real, way)} of {len(of[real])} | {len(gone)} | {count(real, way, True)} of {len(of[real])} | {len(gone_noticed)} "
              f"| {count(own, way)} of {len(of[own])} | {count(others, way)} of {len(of[others])} | {word} |")
    for way in ways[1:]:
        if gone := lost(way, False) + lost(way, True):
            print(f"\nlost, {way}: " + " · ".join(f"{heard} ({look[0]}, {look[1]})" for heard, look in gone))
    for name in ("what they wanted", "whose voice"):
        if some := sorted(seconds for what, seconds in took if what == name):
            print(f"\n{name}: {some[len(some) // 2]:.2f} s in the middle, nine in ten {some[len(some) * 9 // 10]:.2f} s, the longest {some[-1]:.1f} s.")
    print(f"\nUsed: {first.USED['calls']} calls, {first.USED['in']} tokens in, {first.USED['out']} out.")
    return held


def twice(system, user):
    """One late answer in some 400 is asked for once more: it says nothing about either way."""
    try:
        return first.ask(system, user)
    except urllib.error.HTTPError:
        raise
    except (OSError, ValueError, KeyError):
        time.sleep(5)
        return first.ask(system, user)


def again(ask=twice, runs=3):
    """Today's way beside "its verdict", over what must not end its talk."""
    ways, sums = (TODAY, "its verdict"), {}
    print("| ends its talk | " + " | ".join(f"{way}, run {n + 1}" for way in ways for n in range(runs)) + " | today, all | its verdict, all |\n|---|" + "---:|" * (2 * runs + 2))
    for kind, moments, looks in KINDS[1:]:
        per = {way: [0] * runs for way in ways}
        for n in range(runs):
            for at, (saying, heard) in enumerate(moments):
                look, remark = look_for(at, looks), differs.remark(saying, heard)
                if not remark:
                    continue
                try:
                    want = ask((first.MIND / "stop_word.md").read_text(), f'They said: "{remark}"\nWhat did they want of the lamp?')
                    said = {way: ask(*asked(saying, heard, look, way, False)) for way in ways} if want in ("stop", "wait") else {}
                except urllib.error.HTTPError as error:
                    return print(f"**Ended: refused ({error.code}).**")
                except (OSError, ValueError, KeyError) as error:
                    return print(f"**No count: one had no answer twice ({type(error).__name__}), and both sums have to be whole.**")
                for way, word in said.items():
                    per[way][n] += word != "yes"
        sums[kind] = {way: sum(per[way]) for way in ways}
        print(f"| {kind}, {len(moments)} | " + " | ".join(str(one) for way in ways for one in per[way]) + f" | {sums[kind][TODAY]} | {sums[kind]['its verdict']} |")
    held = all(of["its verdict"] <= of[TODAY] for of in sums.values())
    print(f"\n**{'HELD' if held else 'MISSED'}**, with the 39 of 40 real ones of print 4735.\nUsed: {first.USED['calls']} calls.")
    return held


def test():
    assert again(lambda system, user: "stop" if "want of the lamp" in user else "yes") is True
    assert again(lambda system, user: "stop" if "want of the lamp" in user else "no" if "takes it for a real one" in user else "yes") is False
    dealt = [look_for(at, REAL) for at in range(40)]
    low = sum(look[1] < 20 for look in dealt), sum(look[1] < 20 for look in REAL)
    print("under 20 without its voice: %d of 40 dealt out, %d of 69" % low)
    assert len(set(dealt)) == 40 and low[1] == 7 and low[0] >= 4
    _, user = asked("and then the little fox", "Then the little stop fox", (80, 54), "both", False)
    assert user.startswith('You were saying: "and then the little fox"\nYour microphone heard: "Then the little stop fox"\nWhat differs: "stop"')
    assert EARS + "\nWith your own voice taken out" in user and "to 54 of 100" in user and user.endswith("your voice.\nIs all of it your own voice?")
    assert "noticed nobody speaking just then.\nIs all" in asked("a", "b", (80, 54), TODAY, False)[1]
    assert sum(sure(look) >= PASSES for look in REAL) == 59 and sum(sure(look) >= PASSES for look in ITS_OWN) == 1
    assert "takes it for a real one" in asked("a", "b", (80, 54), "its verdict, else ears", False)[1]
    assert asked("a", "b", (54, 2), "its verdict", False) == asked("a", "b", (54, 2), TODAY, False)
    assert asked("a", "b", (54, 2), "its verdict, else ears", False) == asked("a", "b", (54, 2), "ears", False)
    assert "noticed somebody" in asked("a", "b", (80, 54), "ears", True)[1]
    assert abs(sure((80, 54)) - 0.68) < 0.01
    rows = []
    for kind, moments, looks in KINDS:
        for at, (_, heard) in enumerate(moments):
            answer = "no" if kind == KINDS[0][0] else "yes"
            said = {"want": "else" if kind == KINDS[2][0] else "stop", **{(way, noticed): answer for way in WAYS for noticed in (False, True)}}
            rows.append((kind, heard, look_for(at, looks), said))
    held = tell(rows, [])
    assert all(held[way] for way in WAYS) and not any(tell(rows[1:], []).values())
    for at in (0, 1):
        rows[at][3]["measure", True] = "yes"
    assert not tell(rows, [])["measure"]
    print("\nall as it should be")


if __name__ == "__main__":
    {"--test": test, "--again": again}.get("".join(sys.argv[1:]), main)()
