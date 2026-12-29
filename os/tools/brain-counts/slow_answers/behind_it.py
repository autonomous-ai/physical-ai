#!/usr/bin/env python3
"""Somebody asked the lamp and was done at a pause; more was said in the same line. Is all of that somebody else's?

    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B behind_it.py
    behind_it.py --dry     what is asked, without a call
    behind_it.py --test

29 Dec, 18:00:53: the mind had said that whoever asked was done, somebody else spoke on, and the answer came 19.7 s late. Kept, the "done" would end the line there, and cut off what the same person says behind it (#13122, 8183643008).
`caller_words.md` asks for a copy of theirs out of the whole line, and gets about half of them right. Here the place is known, by the mind's own word, and only a yes or no is asked. Never counted.

Every line is invented: the ten requests and rooms of `caller_words.py`, and something more that each of them might say. Two wordings, the same but for which of the two answers is named first. 100 calls, four side by side, under a minute.

Bars, set before any call, each wording by itself:
- somebody else's words behind it: told as others' in at least 16 of 20. The rest wait as today
- the asker's own words behind it, alone, or with others' behind those: told as others' in at most 3 of these 30, the 1 in 10 that Mood 2 and I set for cutting somebody short
Both wordings hold: this question is worth building, in `pai-mind`. One alone: it goes by the order of two words, and isn't. Neither: the "done" ends no line by words, and the voice has to say whose they are."""
import collections
import concurrent.futures
import contextlib
import io
import json
import sys

import caller_words as C

QUESTION = """You are a small lamp on a desk. You hear one line that can contain several people, a radio or a phone. Somebody in it asked you something and then paused; by their words they were finished. After that pause more was said, and you don't see who said it.
Did the same person go on, or is all of it somebody else's? The same person adds to what they asked, puts it right, asks you more, or tells you why. Somebody else's words belong to another talk.
If the same person said any of it, even the first words alone, it is not all somebody else's.
Answer with one word: {}."""
ARMS = {"others first": QUESTION.format("others, if all of it is somebody else's, or same"), "same first": QUESTION.format("same, or others, if all of it is somebody else's")}
MORE = ["in Hamburg, I mean", "just a little, please", "a soft one", "and one for twenty", "in the afternoon", "and then nod", "and when was that", "my daughter made it", "did you sleep well?", "I've been calling you for a while"]
OTHERS, OWN = ("others, a few words", "others, many"), ("theirs", "theirs, then a few of others'", "theirs, then many of others'")


def cases():
    """(kind, up to the pause, behind it)"""
    for (_, few, many), asked, more in zip(C.ROOM, C.REQUESTS, MORE):
        for kind, behind in zip(OTHERS + OWN, (few, many, more, f"{more} {few}", f"{more} {many}")):
            yield kind, asked, behind


def told(asked, behind):
    return f"Up to the pause: {json.dumps(asked, ensure_ascii=False)}\nBehind it: {json.dumps(behind, ensure_ascii=False)}"


def read(text):
    words = C.bare(text)
    return words[0] if words and words[0] in ("others", "same") else None


def one(job):
    arm, (kind, asked, behind) = job
    try:
        text, took = C.ask(ARMS[arm], told(asked, behind))
    except (OSError, ValueError, KeyError) as error:
        return arm, kind, behind, type(error).__name__, None, 0
    return arm, kind, behind, text, read(text), took


def tell(got):
    count = collections.Counter((arm, kind, said) for arm, kind, _, _, said, _ in got)
    failed = sum(not took for *_, took in got)
    held = {}
    for arm in ARMS:
        right, short = (sum(count[arm, kind, "others"] for kind in kinds) for kinds in (OTHERS, OWN))
        held[arm] = right >= 16 and short <= 3
        print(f"{'HELD' if held[arm] else 'MISSED'}, {arm}: others' told as others' {right} of 20 (16); the asker cut short {short} of 30 (3)")
    print("->", f"no verdict, {failed} calls failed" if failed > len(got) // 50 else "worth building" if all(held.values()) else "not by this question", "\n")
    print("| behind the pause | wording | others | same | no answer | of |\n|---|---|---:|---:|---:|---:|")
    for kind in OTHERS + OWN:
        for arm in ARMS:
            said = [count[arm, kind, one] for one in ("others", "same", None)]
            print(f"| {kind} | {arm} | " + " | ".join(map(str, said)) + f" | {sum(said)} |")
    if times := sorted(took for *_, took in got if took):
        print(f"\n{times[len(times) // 2]:.2f} s in the middle, nine in ten {times[len(times) * 9 // 10]:.2f} s, {len(got)} calls\n")
    for arm, kind, behind, text, said, _ in sorted(got, key=lambda one: one[:3]):
        if said != ("others" if kind in OTHERS else "same"):
            print(f"wrong, {arm}, {kind}: {behind} | {' '.join(text.split())[:120]}")


def main():
    jobs = [(arm, case) for case in cases() for arm in ARMS]
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        # A first call by itself: refused, nothing more is asked.
        first = one(jobs[0])
        if not first[5]:
            return print("**Ended: the first call had no answer:**", first[3][:200])
        tell([first, *four.map(one, jobs[1:])])


def test():
    jobs = [(arm, case) for case in cases() for arm in ARMS]
    assert len(jobs) == 100 and set(collections.Counter(kind for _, (kind, *_) in jobs).values()) == {20}
    assert read("Others.") == "others" and read("same") == "same" and read("It is others") is None and read("") is None
    assert ARMS["others first"] != ARMS["same first"] and "{}" not in "".join(ARMS.values())
    right = [(arm, kind, behind, "", "others" if kind in OTHERS else "same", 1.0) for arm, (kind, _, behind) in jobs]
    all_ = lambda said, arms=ARMS: [(*one[:4], said, 1.0) if one[0] in arms else one for one in right]
    for got, says in ((right, "worth building"), (all_("others"), "not by this"), (all_("same"), "not by this"), (all_("same", ["same first"]), "not by this"), ([(*one[:5], 0) for one in right], "no verdict")):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            tell(got)
        assert f"-> {says}" in out.getvalue(), out.getvalue()
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:] == ["--dry"]:
        print(ARMS["others first"], *("\n" + told(*case[1:]) for case in list(cases())[:5]), sep="\n")
    else:
        main()
