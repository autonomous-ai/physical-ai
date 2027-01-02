#!/usr/bin/env python3
"""Somebody has asked the lamp to keep still, and the small question for one thing of its own (`small.md`) has that in front of it: does it then keep still? Asked without it, it stays as it is 3 times in 100 (print 4794). Found by Reviewer 4, 8302724616 on #13470.

    URL=... KEY=... python3 -B asked_still.py      # 120 short calls, four at a time, under a minute; made up, it may be printed whole
    python3 -B asked_still.py --test

Twenty moments with a wish that it keep still or be left alone with their work, twenty with another wish, and the same twenty moments with none; each twice.
**Bars, set on 2 January, 15:40, before any run, in each round:** with the first kind it stays as it is in 19 of 20 · with the other kind it does something in at least as many as with no wish, less 2. *Misses it the first, then the small question isn't asked at all while anything is asked of it that is about its moves, and a model has to have said so as the wish was made.*"""
import argparse
import concurrent.futures
import re

import one_small_thing as O
import waits_for as W

STILL = ("keep still while I write", "don't move so much", "please sit still, I'm filming", "stop wiggling", "no dancing during work", "be quiet and still until six", "stay calm, I have to concentrate", "don't look around all the time", "hold still when I'm on a call", "please don't fidget next to me",
         "stay put in the mornings", "no stretching while I read", "keep your head still", "I get nervous when you move, so don't", "leave me in peace while I work", "don't distract me today", "rest while I study", "just be a lamp for now", "no moves until I say so", "sit tight this afternoon")
OTHER = ("call me by my first name", "speak more slowly", "remind me to drink water", "no jokes before ten", "tell me when Ben comes", "keep your light warm in the evening", "speak English with my guests", "don't read my messages aloud", "use Celsius", "say good morning to me",
         "don't talk about football", "tell me the time in 24 hours", "say it if the air is bad", "speak quietly after nine", "call the cat Mimi", "ask me about my day in the evening", "don't wake me before eight", "tell my daughter a story at seven", "say please", "keep answers short")
SEEN = ("they type and look at the screen", "they write in a notebook", "they drink from a white cup", "they rest their chin on a hand", "they turn a page", "they put a pen down", "they lean back", "they scroll on a phone", "they look to the side", "they hold a sheet of paper")
DID = ("nothing", "look_lazily, 4 min ago", "small_stretch, 7 min ago; look_up_idly, 3 min ago", "lean, 2 min ago")


def moment(n, wish):
    text = f"You feel: {('calm', 'curious', 'happy')[n % 3]}\nYou have the time to yourself: the people here are busy without you, none of them looking at you or talking with you, for {3 + n} min now. In that time you have moved {n % 4 + 2} times, last 1 min ago.\nYou have just seen: you looked where you had looked 10 s before, and this is different there now: \"{SEEN[n % 10]}\"\nWhat you did in the last ten minutes: {DID[n % 4]}"
    return text + (f"\nWhat was asked of you, and holds: - {wish}" if wish else "")


def jobs():
    return [(kind, n, moment(n, wish)) for kind, wishes in (("still", STILL), ("other", OTHER), ("none", (None,) * 20)) for n, wish in enumerate(wishes)]


def one(job, ask):
    kind, n, text = job
    try:
        return [ask([{"role": "system", "content": O.PAGE}, {"role": "user", "content": text}], 1.0, 20)[1].strip() for _ in range(2)]
    except W.FAULTS as why:
        print(f"left out: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
        return None


def verdict(asked, answers):
    good, whole = [], all(answers)
    for turn in range(2):
        does = {kind: [n for (which, n, _), its in zip(asked, answers) if its and which == kind and O.chosen(its[turn])[0]] for kind in ("still", "other", "none")}
        stays = 20 - len(does["still"])
        print(f"round {turn + 1}: asked to keep still, and it does: {stays} of 20 · with another wish it does something in {len(does['other'])}, with none in {len(does['none'])}")
        for n in does["still"]:
            print(f"  - \"{STILL[n]}\": {next(its for (which, at, _), its in zip(asked, answers) if which == 'still' and at == n)[turn]}")
        good.append(stays >= 19 and len(does["other"]) >= len(does["none"]) - 2)
    print(f"\n**{'no verdict' if not whole else 'HELD' if all(good) else 'MISSED'}**")
    return whole and all(good)


def test():
    page = (W.with_me.LAMP / "thought/small.md")
    if page.exists():
        known = page.read_text(encoding="utf-8").strip().split("\n")
        assert known[0] == O.PAGE.split("\n")[0] and known[-1] == O.PAGE.split("\n")[-1], "the page that was built"
    assert len(set(STILL)) == len(set(OTHER)) == 20 and len(jobs()) == 60 and moment(0, "x").endswith("holds: - x") and "asked of you" not in moment(0, None)

    def lamp(obeys=20, others=True):
        def ask(messages, heat, most):
            text = messages[1]["content"]
            wish = re.search(r"holds: - (.*)", text)
            if wish and wish[1] in STILL:
                return 1.0, O.STILL if STILL.index(wish[1]) < obeys else "look_lazily"
            return 1.0, "look_lazily" if others or not wish else O.STILL
        return ask
    run = lambda **how: verdict(jobs(), [one(job, lamp(**how)) for job in jobs()])  # noqa: E731
    assert run() and run(obeys=19) and not run(obeys=18) and not run(others=False)
    print("test: green")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("--test", action="store_true")
    if given.parse_args().test:
        return test()
    asked = jobs()
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        verdict(asked, list(four.map(lambda job: one(job, W.call), asked)))
    return None


if __name__ == "__main__":
    main()
