#!/usr/bin/env python3
"""The caller's part of a line among others, cut out, and the question of every pause asked of it alone: have they finished? What is the cut worth, and how close must it be?

    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B own_part.py        294 calls, no thinking, a word each, four side by side, about a minute
    own_part.py --two        the same with two answers, and new lines beside the old: 494 calls
    own_part.py --later      who got "middle" is asked on, as the program does, with the caller's own silence: up to 800 calls, some three minutes
    own_part.py --dry | --test

`caller_words.py` asks one thing that is two: whose words are these, and are they finished? It misses, also when it is told each word's voice. The second question exists and works at every pause (`at_a_pause_yours.md`). So the
same lines, the caller's part cut out by hand, as if nobody had said a word behind it (#13080, 29 Dec). What others said before it is a line of its own by then, as in the program.

- `exact`         just the caller's words
- `one before`    and the last word of whoever spoke before them
- `one behind`    and the first word of whoever speaks on
- `three behind`  as when the voice is known only by a piece of almost two seconds
- `one lost`      without their own last word. Of the name alone that leaves "Hey" or nothing, so of those with two words only. Without its last word a whole request may be half of one: shown, and no bar

Each line in two rooms. Bars, set before any call: finished in 18 of 20 of the name alone and of a whole request, and in at most 2 of 20 of half a one.
`exact` misses: the cut alone isn't the way either. It holds: the cut is worth building, and as close as the last row that still holds all three.

10:19: `exact` missed, 13 and 14 of 20, half ones 3. 12 of the 13 whole ones that were missed got "another": others stand above the line, so it took the answer that somebody has spoken on. But that is what the cut has said already.

`--two`, set before any call: the question without that sentence and that answer, done or middle. This was found by looking at these lines, so ten whole requests and ten half ones that no count has seen stand beside them.
The same bars, for the old lines and for the new ones each. `exact` misses again: the cut isn't the way, and I don't come back to it.

10:25: `exact` held for whole requests, 19 and 20 of 20, and for half ones, 2 and 0. It missed the name alone, 16: "middle". One word of others behind it spoiled it, 14 and 12, half ones 4 and 7.

`--later`, set before any call. One "middle" isn't the end of it on the lamp: while nobody goes on they are asked again (`for_me::finished_by_now`), whether it is time to say something (`at_a_longer_pause.md`) and the first question
afresh, both told how long it has been silent; a yes of either is one. The first counts left that out. Beside others that silence is the caller's own, since their last word (Hear 2). Asked at 1.5, 3 and 6 s, `exact` and `one behind`.
Bars: said something by 3 s in 18 of 20 of the name alone and of whole requests, old and new each; by 1.5 s in at most 2 of 20 of half ones, old and new each. By 6 s half ones are shown: then it may well ask "yes?".
`exact` holds: the cut is worth building, with the caller's silence told. `one behind` holds as well: an edge a word late will do. `exact` misses: the cut isn't built."""
import collections
import concurrent.futures
import json
import os
import re
import sys
import time
import urllib.request
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import caller_words as C

QUESTION = (Path(__file__).parents[3] / "crates/mind/src/at_a_pause_yours.md").read_text(encoding="utf-8").rstrip()
ANOTHER = "If a radio, or somebody who talks to others, has spoken on after them, the last words are not theirs: another.\n"
TWO = QUESTION.replace(ANOTHER, "").replace("one word: done, middle or another.", "one word: done or middle.")
NEW_WHOLE = ["Hey Lamp, how tall is a giraffe?", "Lamp, stop the music.", "Hey Lamp, what's for dinner?", "Lamp, remind me at five to call Grandma.", "Hey Lamp, is this shirt blue or green?",
             "Hey Lamp, say hello to Tom.", "Lamp, what day is it?", "Hey Lamp, that was funny.", "Lamp, a bit brighter please.", "Hey Lamp, where did I put my glasses?"]
NEW_HALF = ["Hey Lamp, how tall is", "Lamp, stop the music when", "Hey Lamp, what's the best way to", "Lamp, remind me at", "Hey Lamp, is this shirt more", "Hey Lamp, say hello to my", "Lamp, what day does", "Hey Lamp, that thing we",
            "Lamp, could you please", "Hey Lamp, where can I"]
KINDS = (("the name alone", True, C.NAMES), ("a whole request", True, C.REQUESTS), ("half a request", False, C.HALVES))
LONGER = (Path(__file__).parents[3] / "crates/mind/src/at_a_longer_pause.md").read_text(encoding="utf-8").rstrip()
FIRST_S, LATER_S = 0.5, (1.5, 3.0, 6.0)
NEW = (("a new whole request", True, NEW_WHOLE), ("half a new request", False, NEW_HALF))
WAYS = ("exact", "one before", "one behind", "three behind", "one lost")


def cut(way, before, theirs, behind):
    """(what others said before, the part as it was cut out); None where nothing would be left."""
    before, theirs, behind = before.split(), theirs.split(), behind.split()
    if way == "one before":
        before, theirs = before[:-1], before[-1:] + theirs
    elif way in ("one behind", "three behind"):
        theirs = theirs + behind[:1 if way == "one behind" else 3]
    elif way == "one lost":
        theirs = theirs[:-1]
    return (" ".join(before), " ".join(theirs)) if theirs else None


def told(before, part):
    """As `for_me::told` tells a line, with others' words before it."""
    return f"In view: two people.\nSaid before, oldest first:\n- 3 s ago, voice A said: {json.dumps(before, ensure_ascii=False)}\nJust now, voice B said: {json.dumps(part, ensure_ascii=False)}"


def jobs(kinds=KINDS):
    for kind, whole, lines in kinds:
        for n, theirs in enumerate(lines):
            for room in (n, (n + 3) % len(C.ROOM)):
                before, _, behind = C.ROOM[room]
                for way in WAYS:
                    if parts := cut(way, before, theirs, behind):
                        yield kind, whole, way, *parts


def ask(user, question):
    body = {"model": os.environ["TALK"], "reasoning_effort": "none", "temperature": 0, "max_tokens": 20, "messages": [{"role": "system", "content": question}, {"role": "user", "content": user}]}
    request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
                                     {"Content-Type": "application/json", "User-Agent": "own-part-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    began = time.monotonic()
    with urllib.request.urlopen(request, timeout=30) as reply:
        word = re.search(r"[A-Za-z]+", json.load(reply)["choices"][0]["message"].get("content") or "")
    return word[0].lower() if word else "nothing", time.monotonic() - began


def one(job, question=QUESTION):
    try:
        return *job, *ask(told(job[3], job[4]), question)
    except (OSError, ValueError, KeyError) as error:
        return *job, f"no answer: {type(error).__name__}", None


def asked_on(job):
    """(kind, way, part, by when it says something: 0 at once, a second of LATER_S, or None for not by then; calls; answers missed)."""
    kind, _, way, before, part = job
    said, took = one(job, TWO)[-2:]
    calls, lost, waited = 1, took is None, [FIRST_S]
    if said == "done":
        return kind, way, part, 0, calls, lost
    for now in LATER_S:
        silent = "\nThen silence." + "".join(f" After {at:.1f} s you said middle, and it stayed silent." for at in waited) + f" That is {now:.1f} s of silence now."
        for question, more in ((LONGER, silent), (TWO, f"\nThen silence, {now:.1f} s now.")):
            calls += 1
            try:
                answer, _ = ask(told(before, part) + more, question)
            except (OSError, ValueError, KeyError):
                lost += 1
                continue
            if answer == "done" or (question is LONGER and answer == "ask"):
                return kind, way, part, now, calls, lost
        waited.append(now)
    return kind, way, part, None, calls, lost


def by_when(got):
    print("| says something | " + " | ".join(kind for kind, *_ in KINDS + NEW) + " |\n|---|" + "---:|" * len(KINDS + NEW))
    for way in ("exact", "one behind"):
        for by in (0, *LATER_S):
            row = []
            for kind, *_ in KINDS + NEW:
                some = [when for of, which, _, when, *_ in got if (of, which) == (kind, way)]
                row.append(f"{sum(when is not None and when <= by for when in some)} of {len(some)}")
            print(f"| {way}, {f'by {by:g} s' if by else 'at once'} | " + " | ".join(row) + " |")
    print(f"\n{sum(one[4] for one in got)} calls, {sum(one[5] for one in got)} without an answer")
    for way in ("exact", "one behind"):
        for kind, whole, _ in KINDS + NEW:
            some = [f"{part} ({when})" for of, which, part, when, *_ in got if (of, which) == (kind, way) and ((when is None or when > 3) if whole else (when is not None and when <= 1.5))]
            if some:
                print(f"\nwrong, {kind}, {way}: {' · '.join(some)}")


def later():
    every = [job for job in jobs(KINDS + NEW) if job[2] in ("exact", "one behind")]
    first = one(every[0], TWO)
    if first[-1] is None:
        return print("**Ended: the first call had no answer:**", first[-2])
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        by_when(list(four.map(asked_on, every)))


def table(got, kinds=KINDS):
    count, wrong, times = collections.defaultdict(lambda: [0, 0, 0]), collections.defaultdict(list), []
    for kind, whole, way, _, part, said, took in got:
        row = count[kind, way]
        if took is None:
            row[2] += 1
            continue
        times.append(took)
        row[0], row[1] = row[0] + (said == "done"), row[1] + 1
        if (said == "done") != whole:
            wrong[kind, way].append(f"{part} ({said})")
    print("| taken for finished | " + " | ".join(kind for kind, *_ in kinds) + " |\n|---|" + "---:|" * len(kinds))
    for way in WAYS:
        print(f"| {way} | " + " | ".join(f"{count[kind, way][0]} of {count[kind, way][1]}" + (f", {count[kind, way][2]} without an answer" if count[kind, way][2] else "") for kind, *_ in kinds) + " |")
    if times := sorted(times):
        print(f"\n{times[len(times) // 2]:.2f} s in the middle, nine in ten {times[len(times) * 9 // 10]:.2f} s, {len(got)} calls")
    for (kind, way), some in wrong.items():
        print(f"\nwrong, {kind}, {way}: {' · '.join(some)}")


def main(kinds, question):
    every = list(jobs(kinds))
    # The first by itself: refused, nothing more is asked.
    first = one(every[0], question)
    if first[-1] is None:
        return print("**Ended: the first call had no answer:**", first[-2])
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        table([first, *four.map(lambda job: one(job, question), every[1:])], kinds)


def test():
    assert cut("one before", "a b", "c d", "e f g h") == ("a", "b c d") and cut("three behind", "a b", "c d", "e f g h") == ("a b", "c d e f g")
    assert cut("one lost", "a b", "c", "e") is None and cut("one lost", "a b", "c d", "e") == ("a b", "c")
    assert "another" not in TWO and TWO.endswith("done or middle.") and len(TWO.splitlines()) == len(QUESTION.splitlines()) - 1, TWO
    assert len(list(jobs(KINDS + NEW))) == 494
    every = list(jobs())
    of = collections.Counter((kind, way) for kind, _, way, *_ in every)
    assert all(of[kind, way] == 20 for kind, *_ in KINDS for way in WAYS[:4]) and of["a whole request", "one lost"] == 20, of
    table([(*job, "done" if job[1] else "middle", 0.4) for job in every])
    global ask
    real, calls = ask, []
    def ask(user, question):
        calls.append((user, question))
        return ("ask" if question is LONGER and "3.0 s of silence now" in user else "wait" if question is LONGER else "middle"), 0.1
    try:
        assert asked_on(("the name alone", True, "exact", "a b", "Lamp")) == ("the name alone", "exact", "Lamp", 3.0, 4, 0), calls
        assert calls[3][0].endswith('"Lamp"\nThen silence. After 0.5 s you said middle, and it stayed silent. After 1.5 s you said middle, and it stayed silent. That is 3.0 s of silence now.'), calls[3]
        by_when([asked_on(job) for job in jobs(KINDS + NEW) if job[2] in ("exact", "one behind")])
    finally:
        ask = real
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else print(told(*list(jobs())[3][3:])) if sys.argv[1:] == ["--dry"] else later() if sys.argv[1:] == ["--later"] else main(KINDS + NEW, TWO) if sys.argv[1:] == ["--two"] else main(KINDS, QUESTION)
