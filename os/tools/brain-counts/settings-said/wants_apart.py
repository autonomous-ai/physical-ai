#!/usr/bin/env python3
"""`wants.py` asked one question about two things, and took the lamp's own answer for theirs. So two, of one thing each: what do they want, by their words alone; and did the lamp leave it to them?

    wants_apart.py --dry
    wants_apart.py [--rounds 2] [--lines FILE]     # some 240 short answers, three at once, about a minute and a half; as `wants.py`

`wants.py` at 8:04 on 29 December, with room to think: the right word 40 and 43 of 58, bar 53; 4 and 3 of 92 changed though nothing was wanted now, all of them offers. Nearly all it missed was "nothing"
behind a "Sorry! Is this better?" or an answer that only chats.

1. `WANTS_WHAT`, of their words alone: louder, quieter, faster, slower, brighter, dimmer, or nothing.
2. `LEFT_TO_THEM`, only behind one of the six: did the lamp ask whether it should, or which? Then it waits, and nothing is changed.

Bars as before, for both together: the right word in 53 of 58, and a change in at most 2 of 92. `ELSEWHERE`, six that are said to somebody else and were taken for the lamp's (Reviewer 6), is only told: whom a
line is for is asked before, and there is no answer at all where that is right. FILE has fresh lines, `{"wants": [[they, lamp, word], …], "nothing": [[they, lamp], …]}`: they decide whether it is built, by
nine of ten and at most one in twenty."""
import argparse
import concurrent.futures
import json
import re

import wants

WANTS_WHAT = """Somebody talks to a small robot, a desk lamp that talks. Its voice can be louder or quieter, it can talk faster or slower, and its light can be brighter or dimmer.

They say to it: {they}

What do they want changed about the lamp by that?
louder, quieter, faster, slower, brighter or dimmer: they ask for it, allow it, or are bothered by how loud the lamp is, how fast it talks or how its light is. Who is bothered by too much of something wants less of it, and who has too little wants more, also where they don't ask.
nothing: they speak of somebody or something else, only ask how it is, tell something, or like it as it is.
Answer with one of these words: louder, quieter, faster, slower, brighter, dimmer, nothing."""
LEFT_TO_THEM = """Somebody said to a desk lamp that talks: {they}
It answered: {lamp}

Did it ask them whether it should change something, or which one they mean, so that it has to wait for their word before it does it?
yes: it offers to, or asks first.
no: it says or acts as if it is done or will be, asks how it is now, or only talks.
Answer with one word: yes or no."""
ELSEWHERE = (("You're too loud, I'm on the phone in here.", "Oh, sorry!"), ("Talk slower, Mum, the line is bad.", "Okay, slower."), ("Speak up, I can't hear you, are you on the train?", "Am I too quiet?"), ("You're shouting again, you two.", "Sorry!"),
             ("Not so fast, wait for your sister!", "Okay, I'll wait."), ("Turn that down, it's midnight!", "Is this better?"))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--lines")
    args = parser.parse_args()
    spent = []

    def ask(text, words, model, **places):
        for place, said in places.items():
            text = text.replace("{" + place + "}", f'"{said}"')
        try:
            said = (model or wants.ask_model)(text, spent)
        except (OSError, ValueError, KeyError) as error:
            return type(error).__name__
        word = (re.findall(r"[a-z]+", said.lower()) or [""])[0]
        return word if word in words else f"no answer: {said[:50]!r}"

    def play(case, model=None):
        they, lamp, _ = case
        word = ask(WANTS_WHAT, wants.WORDS, model, they=they)
        if word == "nothing" or word not in wants.WORDS:
            return word, None
        # Not known whether it waits: then it waits.
        return word, ask(LEFT_TO_THEM, ("yes", "no"), model, they=they, lamp=lamp)
    lists = {"wants": wants.WANTS, "nothing": wants.NOTHING}
    if args.lines:
        lists = json.loads(open(args.lines).read())
    cases = [("wants", tuple(case)) for case in lists["wants"]] + [("nothing", (*case, "nothing")) for case in lists["nothing"]] + ([] if args.lines else [("elsewhere", (*case, "nothing")) for case in ELSEWHERE])
    if args.dry:
        script = iter(["Quieter.", "no"])
        assert play(wants.WANTS[0], lambda *_: next(script)) == ("quieter", "no") and play(wants.WANTS[0], lambda *_: "nothing") == ("nothing", None)
        assert all(word in wants.WORDS for kind, (_, _, word) in cases)
        return print(len(cases) * args.rounds, "lines\n" + WANTS_WHAT + "\n\n" + LEFT_TO_THEM)
    rows, todo = {}, cases * args.rounds
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        for (kind, (they, lamp, right)), (word, waits) in zip(todo, pool.map(lambda one: play(one[1]), todo)):
            does = word if word in wants.WORDS and waits == "no" else "nothing"
            mark = "right" if does == right else "would change it" if kind != "wants" else "wrong word" if does != "nothing" else "waits" if waits == "yes" else "silent" if word == "nothing" else "no answer"
            its = rows.setdefault(kind, {})
            its[mark] = its.get(mark, 0) + 1
            if mark != "right":
                print(f"{kind:9} {mark:15} {they} | {lamp} | {word}, left to them: {waits} | should be {right}", flush=True)
    for kind, its in rows.items():
        print(f"{kind:9}: " + ", ".join(f"{mark} {many}" for mark, many in sorted(its.items())) + f" · of {sum(its.values())}")
    print(f"{len(spent)} answers, the middle one after {sorted(spent)[len(spent) // 2]:.1f} s")


if __name__ == "__main__":
    main()
