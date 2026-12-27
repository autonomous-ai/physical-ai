#!/usr/bin/env python3
"""What do they want before the rest of a cut answer: something first, what they heard once more, or nothing?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [THINKS='{…}'] python3 -B louder_alone.py

The second question (`mind/src/rest_first.md`) was a yes or no, and took 3 of 12 "What did you say?" for nothing at all
(27 Dec, twice). Now it has three answers. 36 short calls:
- twelve want to hear it once more: "again"; the talk then tells it, as today. **Bar: 11 of 12.** A "first" is wrong here too.
- twelve want something of it, six of them the lines of 17:50: "first". **Bar: 11 of 12, and the six 6 of 6.**
- ten others: "Go on.", "And then?" and four who only listen, "nothing"; the time twice, "first". **Bar: 9 of 10.**
- "That's enough" twice is printed and not counted: the first question says no to it.
Every line is invented. Late ones, a refusal and the limits as in said_again.py.
"""

import json
import re
import sys
import time
import urllib.error
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import said_again  # noqa: E402

SIX = ["A bit louder, please.", "Louder, the tap's running.", "Can you speak a little quieter?", "Not so loud, the baby's asleep.",
       "Turn your light down a bit.", "Make your light warmer."]
MORE = ["Louder!", "Slower, please.", "Can you whisper?", "Turn the light off while you tell it.", "What's a basket?", "Set a timer for ten minutes."]
LISTENS = ["Haha!", "Oh wow.", "Mhm.", "Really?"]


def over(words, at):
    about, answer = said_again.ANSWERS[(at + at // 6) % 6]
    heard, unheard = said_again.cut(answer)
    return {"words": words, "asked": about, "heard": heard, "unheard": unheard}


def lines():
    for one in said_again.twenty():
        words = one["words"]
        if one["kind"] == "all of it":
            yield {**one, "kind": "once more", "wants": "again"}
        else:
            kind = "enough" if "enough" in words else "others"
            yield {**one, "kind": kind, "wants": "nothing" if words in ("Go on.", "And then?") else "first"}
    for at, words in enumerate(SIX + MORE):
        yield {**over(words, at), "kind": "the six of 17:50" if at < 6 else "six more", "wants": "first"}
    for at, words in enumerate(LISTENS):
        yield {**over(words, at), "kind": "others", "wants": "nothing"}


def main():
    question = (HERE.parents[2] / "crates/mind/src/rest_first.md").read_text(encoding="utf-8").rstrip()
    if not question.endswith("again, first or nothing."):
        raise SystemExit("the question isn't the one this was written for")
    rows, lates = [], 0
    for one in lines():
        row = {name: one[name] for name in ("kind", "words", "wants")}
        began = time.monotonic()
        try:
            said = said_again.ask(said_again.filled(question, one))
        except urllib.error.HTTPError as error:
            print(f"\n**Ended: refused ({error.code}).**")
            break
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(json.dumps({**row, "left out": type(error).__name__}), flush=True)
            if lates == 2:
                print("\n**Ended: two in a row had no answer.**")
                break
            continue
        lates = 0
        word = re.match(r"\W*(\w+)", said)
        row.update(answer=word.group(1).lower() if word else "", took=round(time.monotonic() - began, 1))
        # Anything but the three words is a "first" on the lamp.
        row["right"] = (row["answer"] if row["answer"] in ("again", "nothing") else "first") == one["wants"]
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| | played | right | took, in the middle | the longest |\n|---|---:|---:|---:|---:|")
    for kind in ("once more", "the six of 17:50", "six more", "others"):
        some = [row for row in rows if row["kind"] == kind]
        if some:
            took = sorted(row["took"] for row in some)
            print(f"| {kind} | {len(some)} | {sum(row['right'] for row in some)} | {took[len(took) // 2]} s | {took[-1]} s |")
    used = said_again.USED
    print(f"\nUsed: {used['calls']} calls, {used['in']} tokens in, {used['out']} out.")


if __name__ == "__main__":
    main()
