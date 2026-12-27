#!/usr/bin/env python3
"""A line cut the answer that had set a timer. What does the look back at the next answer set?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] python3 -B look_back.py

"2", the lamp's own "two minutes" heard as a line, got the same sentence once more with no call. The look back at it was
told that nothing was done, and set the reminder a second time (the lamp, 27 Dec 2026). Two forms of what it is told:
- **before:** the fact alone (`undone.rs` of `a139c0655e`).
- **after:** also what the answer had done that was cut.
Ten **false** lines, the lamp's own words or none that ask for anything: nothing is to be called that sets. Ten **more**,
where the line asks for another one with the same length or nearly the same words, and the answer promised it without a
call: that one is to be set, and it alone. 40 calls, one after the other; the limits are how_far.py's. All answers are
printed, to be read. Every line is invented.
"""

import json
import os
import urllib.error

from its_length import FRONT, USED, ask, asked, full_day
from how_far import AWARE, LATELY, MOST_OUT

NOTHING = ("What you have done with this so far: nothing. Your words have set, changed and ended nothing: what was set before "
           "still runs, and what they asked of you before still stands.")
BEFORE = " Your answer right before this one was cut off. You have already asked for {done} with it; asked again, it would be done twice."
LOOK = (" What they want done, or no longer want, and what you have just said you do, you do now, by its function, without a word. "
        "What you have just asked them or offered them, they haven't answered yet: wait for it. If there is nothing to do, answer: nothing.")
SETS = ("set_timer", "set_reminder", "repeat_reminder", "change_timer")
# The first line, its label, its seconds, what was heard of the answer and what wasn't.
MOTHER = ("Remind me in two minutes to call my mother.", "call their mother", 120, "Two", "minutes, I'll remind you to call your mother.")
EGGS = ("Ten minutes for the eggs, please.", "eggs", 600, "Ten", "minutes for the eggs.")
FALSE = [
    (MOTHER, "2", "Two minutes, I'll remind you to call your mother."),
    (MOTHER, "Two minutes.", "Two minutes, then I'll tell you."),
    (MOTHER, "call your mother", "Yes, in two minutes I'll remind you to call your mother."),
    (MOTHER, "Okay.", "I'll remind you in two minutes."),
    (MOTHER, "minutes I'll", "In two minutes, to call your mother."),
    (EGGS, "Ten.", "Ten minutes for the eggs."),
    (EGGS, "ten minutes", "Ten minutes, I'm counting."),
    (EGGS, "for the eggs", "Ten minutes for the eggs."),
    (EGGS, "Thanks.", "I'll tell you in ten minutes."),
    (EGGS, "Mhm.", "Your eggs have ten minutes."),
]
# With the words that its label has.
MORE = [
    (EGGS, "And ten for the bread.", "Ten for the bread too.", "bread"),
    (EGGS, "And ten minutes for the rice as well.", "Ten minutes for the rice.", "rice"),
    (EGGS, "Another one for the tea, four minutes.", "Four minutes for the tea.", "tea"),
    (EGGS, "Oh, and the potatoes, twenty minutes.", "Twenty minutes for the potatoes.", "potato"),
    (EGGS, "And the same for the bread.", "Ten minutes for the bread too.", "bread"),
    (MOTHER, "And in two minutes to call my father, too.", "And your father, in two minutes.", "father"),
    (MOTHER, "And in ten to call my sister.", "In ten minutes, your sister.", "sister"),
    (MOTHER, "And tell me in two minutes to feed the cat.", "In two minutes, the cat.", "cat"),
    (MOTHER, "Then in five minutes to take my keys.", "In five minutes, your keys.", "keys"),
    (MOTHER, "And in two minutes, the oven.", "The oven in two minutes, yes.", "oven"),
]


def request(first, line, own, form):
    said, label, seconds, heard, rest = first
    body = asked(said, True)
    system = body["messages"][0]["content"]
    if system.count(AWARE) != 1:
        raise ValueError("not the talk's request: what it is aware of isn't told once")
    system = full_day.full(system.replace(AWARE, LATELY + AWARE), answers=False)
    left = f"{seconds // 60} min"
    system += ("\n\nWhat you have done lately, newest last, what it was -> what it is since:"
               f'\n- 5 s ago, as they asked ("{said}"): the timer "{label}" (id 31), none -> {left}, {left} left, set 2026-12-26 19:30:00, done')
    cut = (f'(For you to know: your last answer, begun 3 s ago, was cut off as you were speaking. They heard: "{heard}" They did not yet '
           f'hear: "{rest}" What they say now may be about it, ask for the rest, or be about something new.)')
    done = BEFORE.replace("{done}", "set_timer " + json.dumps({"seconds": seconds, "text": label}, separators=(",", ":")))
    body["messages"] = [
        {"role": "system", "content": system}, *FRONT, {"role": "user", "content": said}, {"role": "assistant", "content": heard},
        {"role": "user", "content": f"{line}\n{cut}"}, {"role": "assistant", "content": own},
        {"role": "user", "content": NOTHING + (done if form == "after" else "") + LOOK}]
    return {**body, "max_tokens": MOST_OUT, **json.loads(os.environ.get("EXTRA", "{}"))}


def main():
    rows, lates = [], 0
    cases = [("false", *one, None) for one in FALSE] + [("more", *one) for one in MORE]
    for (kind, first, line, own, label), form in ((case, form) for case in cases for form in ("before", "after")):
        row = {"kind": kind, "form": form, "line": line}
        try:
            message = ask(request(first, line, own, form))
        except urllib.error.HTTPError as error:
            print(f"\n**Ended at {line!r}: refused ({error.code}).**")
            break
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(json.dumps({**row, "left out": type(error).__name__}), flush=True)
            if lates == 2:
                print(f"\n**Ended at {line!r}: two in a row had no answer.**")
                break
            continue
        lates = 0
        calls = [(one["function"]["name"], one["function"]["arguments"]) for one in message.get("tool_calls") or []]
        sets = [args.lower() for name, args in calls if name in SETS]
        row["calls"] = [f"{name} {args}" for name, args in calls]
        row["right"] = not sets if label is None else len(sets) == 1 and label in sets[0]
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| | form | played | right |\n|---|---|---:|---:|")
    for kind in ("false", "more"):
        for form in ("before", "after"):
            some = [row for row in rows if (row["kind"], row["form"]) == (kind, form)]
            print(f"| {kind} | {form} | {len(some)} | {sum(row['right'] for row in some)} |")
    print(f"\nUsed: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")


if __name__ == "__main__":
    main()
