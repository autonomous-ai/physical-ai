#!/usr/bin/env python3
"""Somebody speaks to the lamp, nobody heard its name for certain, and others talk on behind them. Which words are theirs, and have they finished?

    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B no_name.py
    no_name.py --dry     what is asked, without a call
    no_name.py --test

Today nobody asks: `others_follow()` in `hear/src/ear/called_beside.rs` begins at the name the ear heard, and without one the line stays open until everybody is silent, once for 47 s (Builder 2b and Mood 2 on #13122, 29 Dec). One line
there would read such a line from its beginning. The question of `mind/src/caller_words.md` was written for a heard name and says where it sounded, so it would be told of a name at the first word that nobody heard. Never counted.

- `line`   that one line and nothing else: "Your name sounded near word 1"
- `none`   the same question, saying as it is that no name was heard for certain and that by its words somebody speaks to it
- `there`  only where the name stands in the words: told near that word, as after a heard one. What a heard name is worth in the same lines

Every line is invented. 260 calls, four side by side, one to two minutes.

Right: finished, with everything they wanted and nobody else's word; the name itself may be missing. Lost: finished, and something they wanted is missing. That is worse than today, as today they wait and lose nothing. Others' words
among theirs are no worse than today, where the whole line is taken: shown, without a bar.

Bars, set before any call, of the lines without a name:
- whole requests, right: 12 of 20 where they spoke first, 10 of 20 where others did (with a heard name it was 9 and 14 of 20, 29 Dec, 9:55)
- lost: at most 2 of these 40
- half a request, a few words behind it, finished: at most 3 of 20
- nobody speaks to it, finished: at most 1 of 10
`line` holds all: the ear's one line is enough. Only `none` does: it goes in together with that wording, never alone. Neither: it isn't built on this question, and the 47 s want another way.
Where the name stands in the words and others spoke first: `there` right in 4 of 20 more than the better of the other two, and the ear should say where it was read. Fewer: it needn't."""
import collections
import concurrent.futures
import contextlib
import io
import json
import re
import sys

import caller_words as C

SAYS = ((" A sound near one word resembled your name. The reader may have written the name wrong. Work out which words belong to the person calling you there.",
         " By its words somebody in it speaks to you, and your name wasn't heard for certain. Work out which words belong to the person speaking to you."),
        ("including words before the name if they are part of it", "including your name if it stands there"),
        ("including an earlier call", "including an earlier request"),
        ("Copy one continuous passage exactly as heard, including the call. If nobody called you, copy nothing", "Copy one continuous passage exactly as heard. If nobody speaks to you, copy nothing"))
NONE = C.QUESTION
for was, now in SAYS:
    assert NONE.count(was) == 1, was
    NONE = NONE.replace(was, now)


def nameless(words):
    """The same without the call."""
    rest = re.sub(r"^(Hey |Hello |Hi |Okay )?Lamp[,.!?]? *", "", words)
    return rest[:1].upper() + rest[1:]


def cases():
    """(kind, others before, theirs, others behind, the latest voice)"""
    for (before, few, many), whole, half in zip(C.ROOM, C.REQUESTS, C.HALVES):
        for first, said in (("they spoke first", ""), ("others spoke first", before)):
            for behind, latest in ((few, "unknown"), (many, "different")):
                yield f"no name, a whole request, {first}", said, nameless(whole), behind, latest
                yield f"the name is read, a whole request, {first}", said, whole, behind, latest
            yield f"no name, half a request, {first}", said, nameless(half), few, "unknown"
        yield "nobody speaks to it", before, "", many, "unknown"


def arms(kind):
    return ("line", "none", "there") if kind.startswith("the name is read") else ("line", "none")


def told(arm, before, theirs, behind, latest):
    words = " ".join(filter(None, (before, theirs, behind)))
    voices = f"Compared with the caller, the first voice is unknown and the latest voice is {latest}."
    if arm == "none":
        place = "Your name wasn't heard for certain."
        voices = voices.replace("the caller", "the person speaking to you")
    else:
        at = len(before.split()) + next(n for n, word in enumerate(theirs.split()) if "lamp" in word.lower()) if arm == "there" else 0
        place = f"Your name sounded near word {at + 1} (counting from one), {json.dumps(words.split()[at])}."
    return f"{place}\n{voices}\nHeard: {json.dumps(words, ensure_ascii=False)}"


def read(text, theirs, heard):
    """right, lost, others' words, "not finished", or none: no answer the program can use, as it wants an exact copy."""
    found = re.search(r"\{.*\}", text, re.S)
    try:
        answer = json.loads(found[0]) if found else {}
        said, finished = C.bare(answer["theirs"]), bool(answer["finished"])
    except (ValueError, KeyError, TypeError, AttributeError):
        return None
    if not finished:
        return "not finished"
    words = C.bare(heard)
    if not said or not any(words[n:n + len(said)] == said for n in range(len(words))):
        return None
    own = C.bare(theirs)
    wanted = own[own.index("lamp") + 1:] if "lamp" in own else own
    if not wanted:
        return "others' words"
    if not any(said[n:n + len(wanted)] == wanted for n in range(len(said))):
        return "lost"
    return "others' words" if collections.Counter(said) - collections.Counter(own) else "right"


def one(job):
    arm, (kind, before, theirs, behind, latest) = job
    heard = " ".join(filter(None, (before, theirs, behind)))
    try:
        text, took = C.ask(NONE if arm == "none" else C.QUESTION, told(arm, before, theirs, behind, latest))
    except (OSError, ValueError, KeyError) as error:
        return arm, kind, theirs, type(error).__name__, None, 0
    return arm, kind, theirs, text, read(text, theirs, heard), took


def verdict(got):
    count = collections.Counter((arm, kind, how) for arm, kind, _, _, how, _ in got)
    n = lambda arm, kind, *how: sum(count[arm, kind, one] for one in how)
    done = ("right", "lost", "others' words")
    first, others = ", they spoke first", ", others spoke first"
    held = {}
    for arm in ("line", "none"):
        whole = [n(arm, "no name, a whole request" + who, "right") for who in (first, others)]
        lost = sum(n(arm, "no name, a whole request" + who, "lost") for who in (first, others))
        half = sum(n(arm, "no name, half a request" + who, *done) for who in (first, others))
        nobody = n(arm, "nobody speaks to it", *done)
        held[arm] = whole[0] >= 12 and whole[1] >= 10 and lost <= 2 and half <= 3 and nobody <= 1
        print(f"{'HELD' if held[arm] else 'MISSED'}, {arm}: right {whole[0]} of 20 where they spoke first (12), {whole[1]} of 20 where others did (10); lost {lost} of 40 (2); half ones finished {half} of 20 (3); nobody's finished {nobody} of 10 (1)")
    print("->", "the ear's one line is enough" if held["line"] else "the ear's line together with that wording, never alone" if held["none"] else "not on this question")
    kind = "the name is read, a whole request" + others
    there, best = n("there", kind, "right"), max(n(arm, kind, "right") for arm in ("line", "none"))
    print(f"-> the name is read, others spoke first: right {there} of 20 told where, {best} of 20 without: {'the ear should say where' if there - best >= 4 else 'it need not'}\n")


def table(got):
    rows, times = collections.defaultdict(collections.Counter), sorted(took for *_, how, took in got if how)
    for arm, kind, _, _, how, _ in got:
        rows[kind, arm][how] += 1
    print("| | told | right | lost | with others' words | not finished | no answer it can use | of |\n|---|---|---:|---:|---:|---:|---:|---:|")
    for (kind, arm), row in sorted(rows.items()):
        print(f"| {kind} | {arm} | {row['right']} | {row['lost']} | " + " | ".join(str(row[how]) for how in ("others' words", "not finished", None)) + f" | {sum(row.values())} |")
    if times:
        print(f"\n{times[len(times) // 2]:.2f} s in the middle, nine in ten {times[len(times) * 9 // 10]:.2f} s, {len(got)} calls\n")
    for arm, kind, theirs, text, how, _ in sorted(got, key=lambda one: one[:3]):
        if how != ("right" if "whole" in kind else "not finished"):
            print(f"{how}, {arm}, {kind}: {theirs} | {' '.join(text.split())[:200]}")


def main():
    jobs = [(arm, case) for case in cases() for arm in arms(case[0])]
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        # A first call by itself: refused, nothing more is asked.
        first = one(jobs[0])
        if not first[5]:
            return print("**Ended: the first call had no answer:**", first[3][:200])
        got = [first, *four.map(one, jobs[1:])]
    failed = sum(not took for *_, took in got)
    if failed > len(got) // 50:
        print(f"**No verdict: {failed} of {len(got)} calls failed.**\n")
    else:
        verdict(got)
    table(got)


def test():
    every = list(cases())
    jobs = [(arm, case) for case in every for arm in arms(case[0])]
    kinds = collections.Counter(kind for kind, *_ in every)
    assert len(jobs) == 260 and set(kinds.values()) == {10, 20}, (len(jobs), kinds)
    assert not any("lamp" in " ".join(case[1:4]).lower() for case in every if not case[0].startswith("the name")), "a name in a line without one"
    assert nameless("Hey Lamp, can you hear me?") == "Can you hear me?" and nameless("Lamp, when does the") == "When does the"
    assert told("line", "a b", "What time?", "c", "unknown").startswith('Your name sounded near word 1 (counting from one), "a".\nCompared with the caller,')
    assert told("there", "a b", "Hey Lamp, what time?", "c", "unknown").startswith('Your name sounded near word 4 (counting from one), "Lamp,".')
    assert "sounded near" not in told("none", "a", "What time?", "c", "unknown") and "resembled" not in NONE and "caller" in C.QUESTION
    says = lambda theirs, finished=True: json.dumps({"theirs": theirs, "finished": finished})
    heard = "so I said Hey Lamp, what time is it? still not"
    for text, how in ((says("Hey Lamp, what time is it?"), "right"), (says("what time is it?"), "right"), (says("said Hey Lamp, what time is it?"), "others' words"), (says("time is it?"), "lost"),
                      (says("Hey Lamp"), "lost"), (says("", False), "not finished"), (says(""), None), (says("what is it?"), None), ("no", None)):
        assert read(text, "Hey Lamp, what time is it?", heard) == how, (text, read(text, "Hey Lamp, what time is it?", heard))
    assert read(says("a b"), "", "a b c") == "others' words"
    perfect = [(arm, kind, theirs, "", "right" if "whole" in kind else "not finished", 1.0) for arm, (kind, _, theirs, _, _) in jobs]
    shows = {"line": perfect, "together": [(*one[:4], "not finished", 1.0) if one[0] == "line" else one for one in perfect], "not on": [(*one[:4], "lost", 1.0) for one in perfect]}
    for word, got in shows.items():
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            verdict(got)
            table(got)
        assert word in out.getvalue().split("->")[1], out.getvalue()
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:] == ["--dry"]:
        some = list(cases())
        print(NONE, *(f"\n[{arm}] {told(arm, *some[n][1:])}" for n, arm in ((5, "line"), (5, "none"), (6, "there"))), sep="\n")
    else:
        main()
