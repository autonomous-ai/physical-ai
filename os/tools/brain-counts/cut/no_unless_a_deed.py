#!/usr/bin/env python3
"""They speak right into its story. May the quick question's "no" end the wait, except where the talk does something for them?

    no_unless_a_deed.py dry | no_unless_a_deed.py      as `tell_on.py`; 80 lines, 240 calls, one at a time

Whether they want the rest of what was cut just now is asked of a model that thinks, 1.2 s in the middle and up to 4.9. Asked without (`quick.py`, SAYS=1), five of 61 who want it got a "no", and all
five wanted something done: slower, dimmer, a timer. That was found afterwards. The program knows such an answer by what the talk calls (`undone::lasts`).
- `today`  the question thinks, as it does now, for every line
- `new`    the quick one says no and the talk calls nothing that lasts: the answer goes out, nobody waits. Else the one that thinks is waited for, and it decides
Each line three times: the quick question, the thinking one, and the talk's first round with the note it has today.

`known` are the 40 lines of `tell_on.py`, `new` the 40 of `tell_on_to_the_end.py`, which neither question has seen. Bars, set before any call:
 - of 24 who want the rest, `new` loses at most one more than `today`, in each of the two sets
 - of 16 who don't, `new` brings it back at most as often as `today`
 - and it is worth it: of the 32 who don't, at least 20 no longer wait
Told besides, no bar: where the words come before such a call, as then they are out before anybody knows of it."""
import collections
import json
import re
import sys
import time

import tell_on as T
import tell_on_to_the_end as E

S, Q = T.S, T.Q
THINKS = {"reasoning_effort": "low"}
WITHOUT = json.loads('{"temperature": 0, "chat_template_kwargs": {"enable_thinking": false}}')
DOESNT_LAST = {"list_reminders", "lamp_help", "recall", "say_again", "see", "status", "the_time", "the_calendar", "check_my_work", "act", "look", "stop", "run_skill", "web_search", "look_up_web", "who_was_here"}
# `cut_off` and `was` of `held.rs`, with the rest kept.
NOTE = ('(For you to know: your last answer, begun 20 s ago, was cut off as you were speaking. They heard: "{}" They did not yet hear: "{}" That rest is kept for when they want it: tell of it only if '
        "what they say now asks for it. What they say now may be about it, ask for the rest, or be about something new.)")


def jobs():
    for when, kind, of, words in T.lines():
        if when == "just now":
            yield "known", kind, T.STORIES[of], words
    for kind, some in (("want", E.WANT), ("don't", E.DONT)):
        for of, words in some:
            yield "new", kind, E.STORIES[of], words


def asked(story, words, thinks):
    about, heard, unheard = story
    text = Q.wanted({"asked": about, "heard": heard, "unheard": unheard, "words": words})
    S.os.environ["THINKS"] = json.dumps(THINKS if thinks else WITHOUT)
    began = time.monotonic()
    said = S.ask(text if thinks else Q.with_its_end("just now", text))
    first = next(iter(re.findall(r"[^\W_]+", said.lower())), "")
    return (first == "yes") if thinks else Q.read("just now", said) == "yes", time.monotonic() - began


def talks(lane, story, words):
    first = T.every.kept()["first"]
    ask = T.every.with_line(first, words)
    return lane.ask([*ask[:-1], {"role": "user", "content": NOTE.format(story[1], story[2])}, ask[-1]], first["tools"])


def main():
    each = list(jobs())
    if sys.argv[1:] == ["dry"]:
        return print(NOTE.format(*each[0][2][1:]), collections.Counter(one[:2] for one in each))
    lane, rows = T.every.Lane(), []
    S.ask("Say ok.")
    for at, (of, kind, story, words) in enumerate(each):
        try:
            quick, short = asked(story, words, False)
            slow, long = asked(story, words, True)
        except (OSError, ValueError, KeyError) as error:
            print(json.dumps({"words": words, "left out": repr(error)[:80]}), flush=True)
            continue
        talk = talks(lane, story, words)
        if talk is None:
            continue
        said, calls = talk
        lasts = [name for name, _ in calls if name not in DOESNT_LAST]
        waits = quick or bool(lasts)
        row = {"of": of, "kind": kind, "words": words, "quick": quick, "thinks": slow, "lasts": lasts, "waits": waits, "new": slow if waits else False, "words first": bool(lasts and re.sub(r"\[[^\]]*\]", "", said).strip()),
               "s": [round(short, 1), round(long, 1)]}
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| lines | they | today right | new right | no longer wait |\n|---|---|---:|---:|---:|")
    for of, kind in dict.fromkeys((row["of"], row["kind"]) for row in rows):
        some = [row for row in rows if (row["of"], row["kind"]) == (of, kind)]
        right = lambda way: sum(row[way] == (kind == "want") for row in some)
        print(f"| {of} | {kind} | {right('thinks')} of {len(some)} | {right('new')} of {len(some)} | {sum(not row['waits'] for row in some)} |")
    took = sorted(row["s"][1] for row in rows)
    print(f"thinking: {took[len(took) // 2]} s in the middle, {took[len(took) * 9 // 10]} nine in ten, {took[-1]} the longest; words before a call that lasts: {sum(row['words first'] for row in rows)} of {sum(bool(row['lasts']) for row in rows)}", dict(lane.used), dict(S.USED))


if __name__ == "__main__":
    main()
