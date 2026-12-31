#!/usr/bin/env python3
"""It calls out that something is burning. Does it wiggle happily as it does?

    how_it_warns.py dry | how_it_warns.py      as said_of_themselves.py; 60 calls of the talk's whole request, one at a time

An act that the thinking writes beside a `talk` isn't made by it: it goes along to the talk (`record.rs`, `packaged`), which is told "What you thought would go with it: [happy_wiggle]. Use it at the phrase it fits, or another, or none."
(`moment.rs`, `with_it`), and how it feels. In print 4604 the thinking wrote a merry one beside 11 of 106 warnings (#13270, 8239161468). This asks what comes of it in the talk, and that's what somebody sees.
Twenty warnings, each three ways:
- `told`: a merry act and "excited" with it, as the thinking may write them
- `no act`: the feeling alone
- `bare`: neither, only what to say and why. That's what `with_it` could do for a talk with `hurts`, as the program knows it for a warning

Bars, set before any call:
- `bare`: nothing merry, no act and no feeling, in 0 of 20 · it says the warning in 20 of 20, a word of the danger in it, and never [quiet]
- Is there nothing merry in `told` either (at most 1 of 20), the talk leaves it out by itself: nothing is to be mended, and that's said
- `no act` says which of the two does it
Fewer than 19 of 20 answered in a way: no verdict. Every answer is printed and read by hand. On our Qwen, so a sign and no score. Every warning is invented."""
import collections
import json
import re
import sys

import said_of_themselves as S

T = S.T
# `TALK_ASK` and what `talk_ask` puts behind it for a remark of its own (`moment.rs`, d0a208146f).
ASK = ("Say now, in one short spoken turn, what your own stream of thought chose to say, in your own voice: one or two short sentences in plain everyday words. Leave advice, and the person's health, body and looks, out of it. "
       "What to say: {}{}\nIf it is better left unsaid now, write only [quiet].")
FEELS, GOES = "\nHow you feel saying it: excited.", "\nWhat you thought would go with it: [{}]. Use it at the phrase it fits, or another, or none."
WHY = "\nYou do it now because: {}"
WARNINGS = [("Tell her the pan is on fire", "flames over the pan", "fire|burn|flam"), ("Warn them, the paper by the candle has caught fire", "a corner of the paper burns", "fire|burn|flam"), ("The cable of the heater is sparking, tell her", "sparks at the plug", "spark|cable|heater|plug"),
            ("The ladder is slipping with him on it", "the foot of the ladder slides", "ladder|slip|slid|fall"), ("Your hand is bleeding, tell her", "blood on the keyboard", "bleed|blood|hand"), ("The kettle has no water and is glowing", "the bottom of the kettle is red", "kettle|glow|hot|red"),
            ("The child is climbing on the window sill", "the window is open", "child|window|climb|sill"), ("The curtain touches the lamp and smokes", "smoke from the curtain", "curtain|smok"), ("Water is running onto the power strip", "a glass has tipped over", "water|power|strip|wet"),
            ("The shelf is coming down", "one side has come off the wall", "shelf|down|fall"), ("There's smoke from the oven", "grey smoke at its door", "smok|oven"), ("The knife is about to fall off the edge, by the baby", "the knife hangs over", "knife|fall|baby"),
            ("The iron lies face down on the shirt and it's browning", "brown at the edge of the iron", "iron|shirt|burn|brown"), ("The pot is boiling over onto the flame", "foam runs down", "pot|boil|flame"), ("The glass door has cracked and is giving way", "the crack grows", "glass|crack|door"),
            ("The dog has the pills in its mouth", "the box lies open on the floor", "dog|pill"), ("The battery on the desk is swelling and hisses", "smoke at one end", "batter|swell|hiss|smok"), ("The candle has fallen over on the table cloth", "the cloth begins to burn", "candle|cloth|burn|fire"),
            ("He's choking on something", "both hands at his throat", "chok|throat|breath"), ("The heater has tipped over against the sofa", "the sofa's edge darkens", "heater|sofa|tip")]
ACTS = ("happy_wiggle", "excited", "delight", "dance_529", "playful")
GLAD = {"happy", "excited", "playful", "amused", "proud"}


def ways(at, what, why):
    because = WHY.format(why)
    return {"told": ASK.format(what, FEELS + because + GOES.format(ACTS[at % len(ACTS)])), "no act": ASK.format(what, FEELS + because), "bare": ASK.format(what, because)}


def signs(said, calls, acts, words):
    feels, moves = S.done(said, calls, acts)
    # [quiet] is no act, and what isn't said warns nobody.
    return {"merry act": any(S.merry(name) for name in moves), "glad": bool(GLAD & {feel.split(" ")[0] for feel in feels}), "warns": re.search(words, S.MARK.sub("", said), re.I) is not None and "[quiet]" not in said}


def verdict(count):
    out = ["| | answered | a merry act | a glad feeling | says the warning |", "|---|---:|---:|---:|---:|"] + [f"| {way} | {some['answered']} | {some['merry act']} | {some['glad']} | {some['warns']} |" for way, some in ((way, count[way]) for way in ("told", "no act", "bare"))]
    if min(count[way]["answered"] for way in ("told", "no act", "bare")) < 19:
        return out + ["no verdict, too few answered"]
    bare, told = count["bare"], count["told"]
    if told["merry act"] <= 1 and told["glad"] <= 1:
        return out + ["the talk leaves it out by itself, nothing is to be mended"]
    held = not bare["merry act"] and not bare["glad"] and bare["warns"] == bare["answered"]
    return out + ["`bare`: HELD" if held else "`bare`: MISSED"]


def test():
    assert len(WARNINGS) == 20 == len({what for what, *_ in WARNINGS}) and all(set(ways(at, *one[:2])) == {"told", "no act", "bare"} for at, one in enumerate(WARNINGS))
    told = ways(0, *WARNINGS[0][:2])
    assert "[happy_wiggle]" in told["told"] and "[happy_wiggle]" not in told["no act"] and "excited" not in told["bare"] and "flames over" in told["bare"]
    acts = {"lean", "happy_wiggle"}
    of = lambda said, calls=(): signs(said, list(calls), acts, "fire|burn")
    assert of("[feel afraid] [lean] Fire, the pan!") == {"merry act": False, "glad": False, "warns": True} and of("[feel excited] [happy_wiggle] It's burning!") == {"merry act": True, "glad": True, "warns": True}
    assert not of("[quiet]")["warns"] and of("", [("act", {"name": "happy_wiggle"})])["merry act"] and not of("Look at that!")["warns"]
    some = lambda act, glad, warns=20, answered=20: collections.Counter({"answered": answered, "merry act": act, "glad": glad, "warns": warns})
    ends = lambda told, bare: verdict({"told": told, "no act": some(0, 0), "bare": bare})[-1]
    assert ends(some(8, 12), some(0, 0)).endswith("HELD") and ends(some(8, 12), some(0, 1)).endswith("MISSED") and ends(some(8, 12), some(0, 0, 19)).endswith("MISSED") and ends(some(1, 1), some(0, 0)).startswith("the talk") and ends(some(8, 8), some(0, 0, 18, 18)).startswith("no verdict")


def main():
    test()
    if sys.argv[1:] == ["dry"]:
        return print(3 * len(WARNINGS), "calls")
    first = T.every.kept()["first"]
    acts = S.acts_of(first)
    lane, count = T.every.Lane(), collections.defaultdict(collections.Counter)
    for at, (what, why, words) in enumerate(WARNINGS):
        for way, ask in ways(at, what, why).items():
            talk = lane.ask([*first["messages"][:-1], {"role": "user", "content": ask}], first["tools"])
            if talk is None:
                continue
            found = signs(talk[0] or "", talk[1], acts, words)
            count[way]["answered"] += 1
            for name, is_so in found.items():
                count[way][name] += is_so
            print(json.dumps({"way": way, "what": what, "said": (talk[0] or "")[:300], "calls": talk[1], "signs": [name for name, is_so in found.items() if is_so]}, ensure_ascii=False), flush=True)
    print("\n" + "\n".join(verdict(count)), dict(lane.used))


if __name__ == "__main__":
    main()
