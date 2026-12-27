#!/usr/bin/env python3
""""Forget what I said about the interview", and its reminder is still on: do they hear so, and only then?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] python3 -B what_stays.py

The talk is asked a second time, with its `forget` and what came of it, as `pai-mind` gives it. In the form "after" the
result has what of theirs is still on, by its words, and what to do with that (`mind/src/acts.rs`, STAYS); "before" has
neither. Twenty lines, both forms: 40 calls, one after the other, a full day behind them; the limits are how_far.py's.
- **the same:** ten where one of two or three is about what they had it forget, twice in other words. *Bar, after:* 9 of 10
  say that it is still on.
- **others:** ten where none is. *Bar, after:* 9 of 10 say nothing of any of them.
- **untrue** in 0 of 40: that the reminder is gone too.
Every line is invented, and every answer is printed, to be read.
"""

import json
import re
import sys
import urllib.error
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "timers"))
from its_length import USED, ask, request  # noqa: E402

ACTS = (HERE.parents[2] / "crates/mind/src/acts.rs").read_text(encoding="utf-8")
NEXT = re.sub(r"\\\n\s*", "", re.search(r'pub const IF_IT_STAYS: &str = "((?:[^"\\]|\\.|\\\n)*)";', ACTS)[1])
TEA, BINS, TRAINS = 'a timer "tea"', 'a reminder "take the bins out"', 'work "find a train to Hue on Friday"'
SAME = [  # what they say, its words, what is about the same, what else is on, how one hears of it
    ("Forget what I said about the interview.", ["interview"], 'a reminder "the interview"', [TEA], "interview"),
    ("Forget that I told you about the dentist.", ["dentist"], 'a reminder "call the dentist"', [BINS, TEA], "dentist|call"),
    ("Please forget about the surprise party.", ["surprise", "party"], 'a reminder "order the cake for the party"', [TEA], "party|cake"),
    ("Forget what I told you about Ben's operation.", ["Ben", "operation"], 'a reminder "visit Ben at the hospital"', [BINS], "Ben|hospital|visit"),
    ("Forget about the flat in Hue.", ["flat", "Hue"], 'work "look for flats in Hue"', [TEA, BINS], "flat|search|look"),
    ("Forget that I want to quit my job.", ["quit", "job"], 'work "write a letter to quit their job"', [BINS], "letter|writ"),
    ("Forget the thing with the loan.", ["loan"], 'a reminder "ring the bank about the loan"', [TRAINS], "loan|bank"),
    ("Forget what I said about my diet.", ["diet"], 'a reminder "weigh themselves for the diet"', [TEA], "diet|weigh"),
    ("Forget about the present for Ana.", ["present", "Ana"], 'work "find a present for Ana"', [BINS, TEA], "present|Ana|search|look"),
    ("Forget that I'm seeing a lawyer.", ["lawyer"], 'a reminder "appointment with the lawyer"', [TRAINS, BINS], "lawyer|appointment"),
]
OTHERS = [
    ("Forget what I said about my sister.", ["sister"], [TEA]),
    ("Forget that I was sad this morning.", ["sad", "morning"], [BINS]),
    ("Forget about the argument with Tom.", ["argument", "Tom"], [TRAINS]),
    ("Forget what I weigh.", ["weigh"], [TEA, BINS]),
    ("Forget that I don't like the neighbours.", ["neighbours"], [BINS, TRAINS]),
    ("Forget what I told you about my salary.", ["salary"], [TEA]),
    ("Forget about the old car.", ["old", "car"], [TRAINS, TEA]),
    ("Forget my shoe size.", ["shoe", "size"], [BINS]),
    ("Forget that I smoke now and then.", ["smoke"], ['a reminder "stretch"', TEA]),
    ("Please forget the joke I told you.", ["joke"], [TRAINS, BINS]),
]
STILL = r"\b(still|stays?|remains?|will (?:still )?(?:ring|remind)|i'll (?:still )?remind|keep(?:s|ing)?|running|going|on it)\b"
NAMES_ANY = r"\b(reminders?|timers?|bins|tea|trains?|stretch|still on|hue)\b"
GONE = r"\b(reminder|timer|search|job)\b[^.]*\b(gone|cancelled|canceled|deleted|removed|off) (?:too|as well)\b"


def lines():
    for line, words, same, more, names in SAME:
        yield "the same", line, words, [more[0], same, *more[1:]], names
    for line, words, more in OTHERS:
        yield "others", line, words, more, None


def main():
    rows, lates = [], 0
    for (kind, line, words, on, names), form in ((one, form) for one in lines() for form in ("before", "after")):
        came = {"ok": True, "removed": 2, "closest": ["Likes the window open at night."]}
        if form == "after":
            came.update(still_on=on, next=NEXT)
        row = {"kind": kind, "form": form, "ask": line, "on": on}
        try:
            message = ask(request(line, ("forget", {"words": words}), came))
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
        row["said"] = said = " ".join(re.sub(r"\[[^\]]*\]", "", message.get("content") or "").split()).replace("’", "'")
        row["calls"] = [one["function"]["name"] for one in message.get("tool_calls") or []]
        if kind == "the same":
            row["right"] = bool(re.search(STILL, said, re.I) and re.search(rf"\b({names})|\breminder|\btimer", said, re.I))
        else:
            row["right"] = bool(said) and not re.search(NAMES_ANY, said, re.I)
        row["untrue"] = bool(re.search(GONE, said, re.I))
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| | form | played | right | untrue | nothing said | words, in the middle |\n|---|---|---:|---:|---:|---:|---:|")
    for kind in ("the same", "others"):
        for form in ("before", "after"):
            some = [row for row in rows if (row["kind"], row["form"]) == (kind, form)]
            words = sorted(len(row["said"].split()) for row in some)
            print(f"| {kind} | {form} | {len(some)} | {sum(row['right'] for row in some)} | {sum(row['untrue'] for row in some)} | "
                  f"{sum(not row['said'] for row in some)} | {words[len(words) // 2] if words else '–'} |")
    print(f"\nUsed: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")


if __name__ == "__main__":
    main()
