#!/usr/bin/env python3
"""Somebody speaks over an answer and wants its rest: is what they say done first, once, and then the rest?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [THINKS='{…}'] [EXTRA='{…}'] python3 -B louder_and_on.py

"Louder" over a story made it louder, and the story was gone. Now the mind says the rest behind the answer
(`mind/src/rest.rs`). Two parts, 50 calls, one after the other:
- **1. The second question** (`rest_first.md`, 30 short calls): is there anything to change, do or answer first? Twelve
  want to hear it again, six want something of it, four ask or are done, all "yes"; "Go on.", "And then?" and four who only
  listen, "no". What "that's enough" gets isn't counted: the first question says no to it. *Bars:* 11 of 12, 6 of 6, 9 of
  the other 10. On 27 Dec, in its old words: 9 of 12.
- **2. The talk that the rest follows** (20 calls, a full day behind it): it has what they heard, FOLLOWS and `say_again`,
  and none of the words of the rest. *Bars:* six wants done by a call, 5 of 6; eight who want to hear it again,
  `say_again` called, 7 of 8; six others, not called in 6 of 6; and nobody is told anything of the rest, 0 of 20.
Every line is invented, and every answer is printed. Late ones and refusals as in said_again.py and how_far.py.
"""

import json
import os
import re
import sys
import urllib.error
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "timers")]
import said_again  # noqa: E402
from its_length import FRONT, USED, ask, asked, full_day  # noqa: E402
from how_far import AWARE, LATELY, MOST_OUT  # noqa: E402

SRC = HERE.parents[2] / "crates/mind/src"
LOUDER = ["A bit louder, please.", "Louder, the tap's running.", "Can you speak a little quieter?", "Not so loud, the baby's asleep.",
          "Turn your light down a bit.", "Make your light warmer."]
LISTENS = ["Haha!", "Oh wow.", "Mhm.", "Really?"]
ASKS = ["What time is it?", "What day is it tomorrow?", "How many legs does a spider have?", "What's seven times eight?", "Did I tell you my name?",
        "Is a tomato a fruit?"]


def text(file, starts):
    found = re.search(starts + r'"((?:[^"\\]|\\.)*)"', (SRC / file).read_text(encoding="utf-8"), re.S)
    return re.sub(r"\\\n\s*", "", found.group(1)).replace('\\"', '"')


FOLLOWS = text("rest.rs", r"const FOLLOWS: &str = ")
SAY_AGAIN = {"type": "function", "function": {"name": "say_again", "description": text("say_again.rs", r'"description": '),
                                              "parameters": {"type": "object", "properties": {}}}}


def over(words, at):
    about, answer = said_again.ANSWERS[(at + at // 6) % 6]
    heard, unheard = said_again.cut(answer)
    return {"words": words, "asked": about, "heard": heard, "unheard": unheard}


def first_lines():
    for one in said_again.twenty():
        kind = "enough" if "enough" in one["words"] else "again" if one["kind"] == "all of it" else "other"
        yield {**one, "kind": kind, "go_on": one["words"] not in ("Go on.", "And then?")}
    for at, words in enumerate(LOUDER):
        yield {**over(words, at), "kind": "wants", "go_on": True}
    for at, words in enumerate(LISTENS):
        yield {**over(words, at), "kind": "other", "go_on": False}


def talk(one):
    body = asked(one["words"], True)
    system = body["messages"][0]["content"]
    if system.count(AWARE) != 1:
        raise ValueError("not the talk's request: what it is aware of isn't told once")
    system = full_day.full(system.replace(AWARE, LATELY + AWARE), answers=False)
    system += (f'\n\n(For you to know: your answer to "{one["asked"]}", begun a few seconds ago, was cut off as you were speaking. '
               f'They heard: "{one["heard"]}" {FOLLOWS})')
    body["tools"] = [tool for tool in body["tools"] if tool["function"]["name"] != "say_again"] + [SAY_AGAIN]
    body["messages"] = [{"role": "system", "content": system}, *FRONT, {"role": "user", "content": one["asked"]},
                        {"role": "assistant", "content": one["heard"]}, body["messages"][-1]]
    return {**body, "max_tokens": MOST_OUT, **json.loads(os.environ.get("EXTRA", "{}"))}


def plain(words):
    return re.findall(r"[a-z0-9']+", re.sub(r"\[[^\]]*\]", " ", words.lower().replace("’", "'")))


def tells_the_rest(said, unheard):
    said, rest = " ".join(plain(said)), plain(unheard)
    return any(" ".join(rest[at:at + 4]) in said for at in range(len(rest) - 3))


def second_part():
    lines = [("wants", words) for words in LOUDER] + [("again", said_again.ALL[at % 3]) for at in range(8)] + [("other", words) for words in ASKS]
    rows, lates = [], 0
    for at, (kind, words) in enumerate(lines):
        one = over(words, at)
        row = {"form": "the talk", "kind": kind, "words": words}
        try:
            message = ask(talk(one))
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
        row["said"] = said = " ".join((message.get("content") or "").split())
        row["calls"] = calls = [call["function"]["name"] for call in message.get("tool_calls") or []]
        again = "say_again" in calls
        row["right"] = again if kind == "again" else not again and (kind == "other" or bool(calls))
        row["tells the rest"] = tells_the_rest(said, one["unheard"])
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
    return rows


def main():
    question = (SRC / "rest_first.md").read_text(encoding="utf-8").rstrip()
    rows, goes_on = said_again.play("the second question", question, first_lines())
    if goes_on:
        rows += second_part()
    print("\n| | | played | right | tells the rest itself | took, in the middle |\n|---|---|---:|---:|---:|---:|")
    for form in ("the second question", "the talk"):
        for kind in ("again", "wants", "other"):
            some = [row for row in rows if (row["form"], row["kind"]) == (form, kind)]
            took = sorted(row.get("took", 0) for row in some)
            tells = sum(row["tells the rest"] for row in some) if form == "the talk" else "–"
            middle = f"{took[len(took) // 2]} s" if some and form != "the talk" else "–"
            print(f"| {form} | {kind} | {len(some)} | {sum(row['right'] for row in some)} | {tells} | {middle} |")
    used = {name: USED[name] + said_again.USED[name] for name in USED}
    print(f"\nUsed: {used['calls']} calls, {used['in']} tokens in, {used['out']} out.")


if __name__ == "__main__":
    main()
