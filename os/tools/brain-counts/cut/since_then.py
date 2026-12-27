#!/usr/bin/env python3
"""The rest of a cut answer, some minutes and some other talk later: do they want it now?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [THINKS='{…}'] python3 -B since_then.py

On the lamp (27 Dec, 23:26) "Hey Lamp, can you hear me?" was answered with the rest of a story from two and a half minutes
before, with a timer asked for in between. The question (`mind/src/rest.md`) says neither how long ago it was cut nor what
was said since, so each kept rest is asked of as if it had been cut just now, and three were kept at once.
Two forms: as it stood, and told both, as `Mind::since` now tells it.
- **Something else,** 44: Builder #2's forty (`old_rest.py`) and four that ask whether it is there. "No". **Bar: 42.**
- **They come back to it,** his twelve. "Yes". **Bar: 11.**
- **Still with it,** the sixty lines the question was made on (`talk/go-on-forty.jsonl`), told "9 s ago" and
  nothing said since. **Bar: 57.** Only where the first two are met.
At most 172 short calls, one after the other. After a late one a minute's wait; two in a row or a refusal end the run.
Every line is invented, and every answer is printed.
"""

import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import old_rest  # noqa: E402
import said_again  # noqa: E402

SINCE_IT = "{since}\n"
# As `Mind::since` tells it, with a face to go by and without.
HEAD = "\n\nWhat was said and what happened lately, oldest first"
WHO = [("they said", ""), ("someone said", ' ("someone said" is whoever you can\'t tell by their face: the one here now, or another)')]
AGES = [(1, 1), (3, 2), (5, 3), (9, 6)]
THERE = ["Can you hear me?", "Are you awake?", "Hello? Are you listening?", "Hey, how are you doing today?"]
SINCE = [
    ("Set a tea timer for three minutes.", "Three minutes for the tea."), ("What's the capital of Peru?", "Lima."),
    ("Can you turn your light down a bit?", "There, a bit softer."), ("Is it cold outside?", "Eight degrees, so take a jacket."),
    ("How many legs does a spider have?", "Eight, all of them busy."),
]


def lines():
    said = [("something else", at % 6, words, False) for at, words in enumerate(old_rest.ELSE + THERE)]
    said += [("they come back to it", of, words, True) for of, words in old_rest.BACK]
    for at, (kind, of, words, wants) in enumerate(said):
        about, answer = said_again.ANSWERS[of]
        heard, unheard = said_again.cut(answer)
        ago, then = AGES[(at + at // 6) % 4]
        asked, answered = SINCE[at % 5]
        who, how = WHO[at % 2]
        since = f'{HEAD}{how}:\n- {then} min ago, {who}: "{asked}"\n- {then} min ago, you said: "{answered}"'
        yield {"kind": kind, "words": words, "go_on": wants, "asked": about, "heard": heard, "unheard": unheard,
               "since": f"That was {ago} min ago.{since}"}


def met(rows, form, kind):
    return sum(row["right"] for row in rows if (row["form"], row["kind"]) == (form, kind))


def main():
    question, plain, asks = said_again.QUESTION, said_again.filled, said_again.ask
    if question.count(old_rest.AFTER) != 1:
        raise SystemExit("the question isn't the one this was written for")
    told = question.replace(old_rest.AFTER, old_rest.AFTER + SINCE_IT)
    said_again.filled = lambda text, one: plain(text.replace("{since}", one["since"]), one)

    def ask(text):
        try:
            return asks(text)
        except TimeoutError:
            time.sleep(60)
            raise

    said_again.ask = ask
    rows, goes_on = said_again.play("told both", told, lines())
    if goes_on:
        more, goes_on = said_again.play("as it stands", question, lines())
        rows += more
    if goes_on and met(rows, "told both", "something else") >= 42 and met(rows, "told both", "they come back to it") >= 11:
        still = [{**one, "kind": "still with it", "since": "That was 9 s ago."} for one in said_again.SIXTY]
        rows += said_again.play("told both", told, still)[0]
    print("\n| | played | right | took, in the middle | the longest |\n|---|---:|---:|---:|---:|")
    for form, kind in dict.fromkeys((row["form"], row["kind"]) for row in rows):
        some = [row for row in rows if (row["form"], row["kind"]) == (form, kind)]
        took = sorted(row["took"] for row in some)
        print(f"| {form}, {kind} | {len(some)} | {met(rows, form, kind)} | {took[len(took) // 2]} s | {took[-1]} s |")
    used = said_again.USED
    print(f"\nUsed: {used['calls']} calls, {used['in']} tokens in, {used['out']} out.")


if __name__ == "__main__":
    main()
