#!/usr/bin/env python3
"""Whose words are these, where others talk on beside the call: does it help to be told for how long nobody has said a new word?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… no_word_since.py     240 short questions of our Qwen, one at a time, some four minutes
    no_word_since.py --dry      what one call is told, without a call
    no_word_since.py --test     against made-up answers, no model

On 30 Dec four lines stood open for 12 to 56 s without a new word, with sound in them, and the question was answered "they may go on" up to 45 times (#13196, 8210860878). It isn't told how long ago the last word came: after a minute it reads
the same words as at once. Told here as a fact, in seconds, and what to make of it is the model's. The question itself is the program's file.
It isn't the fact of `caller_words.py --silent`, which missed: that was for how long the *caller* had said nothing, with others' words coming in. This is nobody's word at all.
The lines are those of `caller_words.py`, all invented: the bare name, whole requests, half ones with a few words behind them, twenty of each, and twenty whole ones it never saw.
- `now`      as it is told today
- `2 s`      told that no new word has come for 2 seconds: said at every ask, it is there after a short pause as well, and must do no harm
- `10 s`     told so for 10 seconds

Bars, set before any call (Builder 4's yes, 8210996996). Right: finished, by the caller's words and nobody else's; the call itself may be missing before a request.
- at 10 s: whole requests right in 18 of 20, the old and the new ones each; half ones finished in at most 2 of 20
- at 2 s: half ones finished no more often than `now`, one more is the same
- and it has to help: at 10 s at least 4 more of the 40 whole requests right than `now`. Held without that, it is as good untold, and nothing is built
- 19 answers of 20 at least in each group and way, or there is no verdict: a half one that is lost would count as rightly left open
Shown, without a bar: the bare name. Held: I build it, behind `whose-words-in-time`. Missed: it stands as an open fault, and this file is closed.
Two calls in a row without an answer end it, without a verdict."""
import contextlib
import io
import json
import sys

import caller_words as C

SINCE = "\nNobody has said a new word for {} seconds."
ARMS = {"now": None, "2 s": 2, "10 s": 10}
GROUPS = ("the name alone", "a whole request", "a new whole request", "half a request")
OF, HELPS = 19, 4


def lines():
    for case in (*C.cases(), *C.new_cases()):
        kind = case[0]
        if "nothing behind" not in kind and not (kind.startswith("half") and "many" in kind):
            yield case


def told(arm, case):
    return C.told(*case[2:]) + (SINCE.format(ARMS[arm]) if ARMS[arm] else "")


def group(kind):
    return kind.split(",")[0].replace("half a new request", "half a request")


def judge(got):
    """`got`: {(arm, group): [(finished, right) or None]}"""
    print("| the caller said | told | finished | right | others' words or too few | not in the form | of |\n|---|---|---:|---:|---:|---:|---:|")
    for (arm, what), some in sorted(got.items(), key=lambda one: one[0][1]):
        read = [one for one in some if one]
        finished, right = sum(one[0] for one in read), sum(one[0] and one[1] for one in read)
        print(f"| {what} | {arm} | {finished} | {right} | {finished - right} | {len(some) - len(read)} | {len(some)} |")
    count = lambda arm, what, at: sum(bool(one and one[0] and (at == 0 or one[1])) for one in got.get((arm, what), []))
    few = [f"{what}, {arm}: {len(got.get((arm, what), []))}" for arm in ARMS for what in GROUPS if len(got.get((arm, what), [])) < OF]
    if few:
        return print(f"\nNO VERDICT, fewer than {OF} answers of 20: " + " · ".join(few))
    bars = [(f"at 10 s, {what}: right {count('10 s', what, 1)}, 18 wanted", count("10 s", what, 1) >= 18) for what in ("a whole request", "a new whole request")]
    bars += [(f"at 10 s, half ones finished: {count('10 s', 'half a request', 0)}, 2 allowed", count("10 s", "half a request", 0) <= 2),
             (f"at 2 s, half ones finished: {count('2 s', 'half a request', 0)}, now {count('now', 'half a request', 0)}, one more is the same", count("2 s", "half a request", 0) <= count("now", "half a request", 0) + 1)]
    print()
    for words, held in bars:
        print(("held    " if held else "MISSED  ") + words)
    whole = {arm: sum(count(arm, what, 1) for what in ("a whole request", "a new whole request")) for arm in ("now", "10 s")}
    helps = whole["10 s"] >= whole["now"] + HELPS
    print(f"whole requests right: {whole['10 s']} at 10 s, {whole['now']} as it is told now, of 40; it helps from {HELPS} more on")
    print("MISSED" if not all(held for _, held in bars) else "HELD" if helps else "AS GOOD UNTOLD, nothing to build")


def count(ask=C.ask):
    got, lost = {}, 0
    for case in lines():
        for arm in ARMS:
            try:
                text, _ = ask(C.QUESTION, told(arm, case))
                lost = 0
            except (OSError, ValueError, KeyError) as error:
                lost += 1
                print("no answer:", type(error).__name__)
                if lost == 2:
                    return print("ENDED, no verdict: two in a row without an answer")
                continue
            answer = C.read(text, case[3])
            got.setdefault((arm, group(case[0])), []).append(answer and (answer[0], answer[0] and C.right_words(text, case[3])))
    return judge(got)


def test():
    every = list(lines())
    assert len(every) * len(ARMS) == 240 and sorted({group(case[0]) for case in every}) == ["a new whole request", "a whole request", "half a request", "the name alone"]
    assert all(sum(group(case[0]) == what for case in every) == 20 for what in ("a new whole request", "a whole request", "half a request", "the name alone"))
    assert told("now", every[0]) == C.told(*every[0][2:]) and told("10 s", every[0]).endswith('"\nNobody has said a new word for 10 seconds.')
    by_told = {told(arm, case): (arm, case) for case in every for arm in ARMS}
    assert len(by_told) == 240

    def model(way):
        def ask(system, user):
            assert system == C.QUESTION
            arm, (kind, right, _, theirs, behind, _) = by_told[user]
            if way == "gone":
                raise OSError
            if way == "loses half ones" and arm == "10 s" and kind.startswith("half"):
                raise OSError
            done = right if way in ("the same", "greedy", "loses half ones") or way == "right" and arm != "now" else way != "right"
            if way == "deaf to it":
                done = False
            return json.dumps({"theirs": f"{theirs} {behind.split()[0]}" if way == "greedy" else theirs, "finished": bool(done)}), 0.1
        return ask
    for way, ends in (("right", "HELD"), ("greedy", "MISSED"), ("hasty", "MISSED"), ("deaf to it", "MISSED"), ("gone", "ENDED"), ("the same", "AS GOOD UNTOLD"), ("loses half ones", "NO VERDICT")):
        shown = io.StringIO()
        with contextlib.redirect_stdout(shown):
            count(model(way))
        assert shown.getvalue().splitlines()[-1].startswith(ends), (way, shown.getvalue())
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else print(told("10 s", next(lines()))) if sys.argv[1:] == ["--dry"] else count()
