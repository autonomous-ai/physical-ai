#!/usr/bin/env python3
"""Somebody says "Hey Lamp" and nothing else, while others in the room talk on. Does it know that they wait for it? (31 December, the PM's 8243395965 on #13331, 2)

    URL=... KEY=... python3 -B a_name_and_no_more.py      # 304 calls of a few words, four at a time: about three minutes; our Qwen
    python3 -B a_name_and_no_more.py --dry      # one of each kind as it is sent; asks nobody
    python3 -B a_name_and_no_more.py --test

In the hour among people a call by name was answered 29.5 s later. Eleven times `pai-mind` asked whose words they are (`caller_words` in `crates/mind/src/for_me.rs`), of the same four words, and eleven times it was told "they may go on".
The model wasn't told that nothing had been added since it was last asked, so each time was like the first. `told` says for how long, and `caller_words_still.md` says what that means; `today` is as the program asks now, at temperature 0. All lines are made up.

- `name`    the lamp's name and no more, 3 to 20 s ago, half of them with others' words in front: they wait for it
- `asked`   a whole request, 3 to 20 s ago, with no other words behind it
- `fresh`   the lamp's name and no more, just now: a wish may well come. Nothing is told, as there is nothing yet to tell
- `broken`  it breaks off, 2 to 4 s ago: they are looking for a word
- `nobody`  a lamp is spoken of, or the name was misheard, 3 to 20 s ago: no call

**Bars, set before any call, in each of two rounds, all of them told:** `name` at least 18 of 20 finished with just their words, and at least 6 more than today; `asked` at least 11 of 12; `fresh` at most 1 of 12 more than today; `broken` at most 2 of 20, and `nobody` none of 12.
Has today's 18 and more of `name` right, it isn't needed. What has no answer is asked once more; is one still missing then, there is no verdict.
*It can't show* the talk's model, to which this question is to move, nor how often others' words get into the line and count as added."""
import concurrent.futures
import pathlib
import sys

import theirs_whole
from theirs_whole import BEFORE, BROKEN, CALLS, HERE, MIND, NOBODY, WHOLE, asks, bare, fits, read, waits_for

NAMES = ["Hey Lamp.", "Hello Lamp?", "Hi Lamp!", "Hey, hey Lamp.", "Good morning, Lamp.", "Hey Lamp, um.", "Oh, hey Lamp.", "Hey Lamp?", "Hello, hello Lamp.", "Hi there, Lamp."]
OTHERS = NOBODY + [("Is that a", "lamp", "or a speaker?"), ("Move the", "lamp", "a bit, I can't see the screen."), ("He said the", "lamp", "costs too much."), ("They will", "land", "at noon."), ("There's a", "ramp", "at the back door."), ("The", "lamp", "looks nice there.")]
KINDS = {"name": 20, "asked": 12, "fresh": 12, "broken": 20, "nobody": 12}
NAME = ("lamp", "lamb", "land", "ramp")


def rows():
    """(kind, the line, which word is the name, the caller's own words, for how many seconds no word has been added)"""
    told = []

    def add(kind, n, own, still):
        before = f"{BEFORE[n % len(BEFORE)]} " if n % 2 else ""
        line = before + own
        at = max(at for at, word in enumerate(line.split()) if bare(word) == ["lamp"])
        told.append((kind, line, at, own, still))
    for n in range(20):
        add("name", n, NAMES[(n // 2 + (n % 2) * 3) % 10], 3 + (n * 7) % 18)
    for n in range(12):
        add("asked", n, f"{CALLS[n % 3]} {WHOLE[n]}", 3 + (n * 5) % 18)
        add("fresh", n, NAMES[(n // 2 + (n % 2) * 3) % 10], 0)
    for n, wish in enumerate(BROKEN):
        add("broken", n, f"{CALLS[n % 3]} {wish}", 2 + n % 3)
    for n, (before, name, behind) in enumerate(OTHERS):
        told.append(("nobody", f"{before} {name} {behind}", len(before.split()), "", 3 + (n * 5) % 18))
    return told


def messages(form, row, n):
    _, line, at, _, still = row
    question = (MIND / "caller_words.md") if form == "today" else HERE / "caller_words_still.md"
    out = asks(question.read_text(encoding="utf-8"), line, at, n)
    if form == "told" and still:
        out[1]["content"] += f"\nNo word has been added for {still} seconds, while somebody spoke on."
    return out


def one(call, form, row, n):
    for _ in range(2):
        try:
            got = read(call(messages(form, row, n), 0, 100)[1])
        except waits_for.FAULTS:
            continue
        if got is not None:
            return got
    return None


def run(call):
    told, verdicts = rows(), []
    for turn in (1, 2):
        done, lost = {}, 0
        for form in ("today", "told"):
            with concurrent.futures.ThreadPoolExecutor(4) as four:
                got = list(four.map(lambda pair: one(call, form, pair[1], pair[0]), enumerate(told)))
            lost += got.count(None)
            for kind, of in KINDS.items():
                these = [(row, answer) for row, answer in zip(told, got) if row[0] == kind and answer]
                ended = [(row, answer) for row, answer in these if answer[1] and answer[0].strip()]
                right = [pair for pair in ended if kind not in ("name", "asked") or fits(pair[1][0], pair[0][3], pair[0][1])]
                done[form, kind] = len(right)
                print(f"round {turn} · {form} · {kind}: finished {len(right)} of {of}" + (f", and {len(ended) - len(right)} with other words" if len(ended) > len(right) else ""))
                for pair in these:
                    if form == "told" and kind != "fresh" and (kind in ("name", "asked")) != (pair in right):
                        print(f"    {kind} · {pair[0][4]} s · {pair[0][1]} · {pair[1]}")
        fine = done["told", "name"] >= 18 and done["told", "name"] >= done["today", "name"] + 6 and done["told", "asked"] >= 11
        fine = fine and done["told", "fresh"] <= done["today", "fresh"] + 1 and done["told", "broken"] <= 2 and done["told", "nobody"] == 0
        verdicts.append("NO VERDICT" if lost else "NOT NEEDED" if done["today", "name"] >= 18 else "HELD" if fine else "MISSED")
        print(f"round {turn} · no answer {lost} · **{verdicts[-1]}**")
    return verdicts


def test():
    import contextlib
    import io
    import json
    theirs_whole.test()
    told = rows()
    assert {kind: sum(row[0] == kind for row in told) for kind in KINDS} == KINDS
    for kind, line, at, own, still in told:
        assert bare(line.split()[at])[-1] in NAME, (line, at)
        assert (still > 0) == (kind != "fresh") and (own in line and fits(own, own, line) if own else kind == "nobody")
    today = (MIND / "caller_words.md").read_text(encoding="utf-8")
    of = {}
    for n, row in enumerate(told):
        for form in ("today", "told"):
            of.setdefault(json.dumps(messages(form, row, n)), []).append((form, row))
        assert ("No word has been added" in messages("told", row, n)[1]["content"]) == bool(row[4]) and messages("today", row, n)[0]["content"] == today.strip()
    # As asked today a name just said and one said long ago are the very same ask: that is the fault. With the time told they never are.
    two = [same for same in of.values() if len({row[0] for _, row in same}) > 1]
    assert two and all({row[0] for _, row in same} == {"name", "fresh"} and {form for form, _ in same} == {"today"} for same in two)

    def played(ends, lost=False):
        def call(sent, *_):
            form, (kind, line, _, own, _) = of[json.dumps(sent)][0]
            if lost and kind == "nobody":
                raise ValueError("nothing came")
            return 0.3, json.dumps({"theirs": own or line, "finished": ends(form, kind)})
        with contextlib.redirect_stdout(io.StringIO()):
            return run(call)
    good = lambda form, kind: kind == "asked" or form == "told" and kind == "name"
    assert played(good) == ["HELD"] * 2
    assert played(lambda form, kind: kind in ("name", "asked")) == ["NOT NEEDED"] * 2
    assert played(lambda form, kind: kind == "asked") == ["MISSED"] * 2, "it helps nobody"
    for worse in ("fresh", "broken", "nobody"):
        assert played(lambda form, kind: good(form, kind) or form == "told" and kind == worse) == ["MISSED"] * 2, worse
    assert played(good, lost=True) == ["NO VERDICT"] * 2


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        for kind in KINDS:
            n, row = next((n, row) for n, row in enumerate(rows()) if row[0] == kind)
            print(f"## {kind}\n{messages('told', row, n)[1]['content']}\n")
    elif len(sys.argv) > 1 or not waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(waits_for.call)
