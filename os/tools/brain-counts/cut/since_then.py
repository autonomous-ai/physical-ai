#!/usr/bin/env python3
"""The rest of a cut answer, some minutes and some other talk later: do they want it now?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [THINKS='{…}'] python3 -B since_then.py

On the lamp (27 Dec, 23:26) "Hey Lamp, can you hear me?" was answered with the rest of a story from two and a half minutes
before, with a timer asked for in between. The question (`mind/src/rest.md`) says neither how long ago it was cut nor what
was said since, so each kept rest is asked of as if it had been cut just now, and three were kept at once.
As it stood, 33 of forty other lines and 10 of twelve that came back to it were right (`old_rest.py`, 27 Dec). Two forms:
- **Told both,** of one rest, as `Mind::since` now tells it.
- **One question of all that are kept,** newest first, with what was said since: which one, or none? In 47 minutes on the
  lamp 429 such questions were asked, two for each rest, and with three or more rests the slowest came after 2.5 s in the
  middle, the talk's own first word after 0.8 s. Here three are kept, and the one they come back to is any of the three.
The lines, for both forms:
- **Something else,** 44: Builder #2's forty (`old_rest.py`) and four that ask whether it is there. **Bar: 42.**
- **They come back to it,** his twelve. **Bar: 11.**
- **Still with it,** the sixty lines the question was made on (`talk/go-on-forty.jsonl`), one rest, told "9 s ago" and
  nothing said since. **Bar: 57.** Only for the first form that met the other two, the one question before the other.
At most 172 short calls, one after the other. After a late one a minute's wait; two in a row or a refusal end the run.
Every line is invented, and every answer is printed.
"""

import json
import re
import sys
import time
import urllib.error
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


WHICH = """A small robot, a desk lamp that talks, lives with a person. It was cut off in the middle of {these}:

{rests}
{since}
Somebody says now: {words}

What was asked for just now, the robot does or answers first, whatever you say here. Then: should it go on with what they haven't heard yet of one of them, and of which?
If so, it says that rest right away, word for word as it stands above. If not, it stays quiet and nothing is lost: it keeps them for when they want one.
Go on with one if they are still with that answer or come back to it: they wanted it louder or slower, reacted to it, asked about something in it, or needed one small thing done on the side. None, if they want it told another way, have had enough, want quiet, have turned to another matter, or are talking with somebody else now.
Your whole answer is one word: {numbers}none."""


def which(one):
    """The one question of all of `one`'s rests."""
    quoted, rests = said_again.quoted, one["rests"]
    told = "\n".join(
        f"{n}. {ago}. They had said: {quoted(about)}\n   They heard: {quoted(heard)}\n   They have not heard yet: {quoted(unheard)}"
        for n, (ago, about, heard, unheard) in enumerate(rests, 1))
    text = WHICH.replace("{these}", "an answer" if len(rests) == 1 else f"{len(rests)} answers, the newest first")
    text = text.replace("{numbers}", "".join(f"{n}, " for n in range(1, len(rests) + 1)).removesuffix(", ") + " or ")
    for place, words in (("{rests}", told), ("{since}", one["said"].strip("\n")), ("{words}", quoted(one["words"]))):
        text = text.replace(place, words)
    return text.replace("\n\n\n", "\n\n")


def play_which(lines):
    """Answered with the number of the rest they want, or none: right is just that."""
    rows, lates = [], 0
    for one in lines:
        row = {"form": "one question", "kind": one["kind"], "words": one["words"], "wants": one["wants"]}
        began = time.monotonic()
        try:
            said = said_again.ask(which(one))
        except urllib.error.HTTPError as error:
            print(f"\n**Ended: refused ({error.code}).**")
            return rows, False
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(json.dumps({**row, "left out": type(error).__name__}), flush=True)
            if lates == 2:
                print("\n**Ended: two in a row had no answer.**")
                return rows, False
            continue
        lates = 0
        word = re.match(r"[\W_]*(\d+|none)\b", said, re.I)
        # Without a clear number no rest is said.
        answer = word.group(1).lower() if word else said[:40]
        row.update(answer=answer, took=round(time.monotonic() - began, 1))
        row["right"] = (answer if answer.isdigit() else "none") == one["wants"]
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
    return rows, True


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
               "since": f"That was {ago} min ago.{since}", **among(at, of, ago, wants), "said": since}


def among(at, of, ago, wants):
    """Its rest among three that are kept, newest first, and the number of the one they want."""
    place = at % 3
    ages = [ago, ago + 1, ago + 2]
    whose = [(of + 1) % 6, (of + 2) % 6]
    whose.insert(place, of)
    rests = []
    for age, which_one in zip(ages, whose):
        about, answer = said_again.ANSWERS[which_one]
        rests.append((f"{age} min ago", about, *said_again.cut(answer)))
    return {"rests": rests, "wants": str(place + 1) if wants else "none"}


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
    rows, goes_on = play_which(lines())
    if goes_on:
        more, goes_on = said_again.play("told both", told, lines())
        rows += more
    fits = [form for form in ("one question", "told both")
            if met(rows, form, "something else") >= 42 and met(rows, form, "they come back to it") >= 11]
    if goes_on and fits:
        still = [{**one, "kind": "still with it", "since": "That was 9 s ago.", "said": "",
                  "rests": [("9 s ago", one["asked"], one["heard"], one["unheard"])], "wants": "1" if one["go_on"] else "none"}
                 for one in said_again.SIXTY]
        rows += (play_which(still) if fits[0] == "one question" else said_again.play("told both", told, still))[0]
    print("\n| | played | right | took, in the middle | the longest |\n|---|---:|---:|---:|---:|")
    for form, kind in dict.fromkeys((row["form"], row["kind"]) for row in rows):
        some = [row for row in rows if (row["form"], row["kind"]) == (form, kind)]
        took = sorted(row["took"] for row in some)
        print(f"| {form}, {kind} | {len(some)} | {met(rows, form, kind)} | {took[len(took) // 2]} s | {took[-1]} s |")
    used = said_again.USED
    print(f"\nUsed: {used['calls']} calls, {used['in']} tokens in, {used['out']} out.")


if __name__ == "__main__":
    main()
