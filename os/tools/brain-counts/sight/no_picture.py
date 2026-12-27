#!/usr/bin/env python3
"""Does the talk say what it sees when it took no picture? "What am I holding?" was answered "Let me look. I see… a mug?" and `see` was never
called (27 Dec). In plain words its own earlier answers from a picture read as if saying so were looking: told as "you took a picture, and said
from it", it left the look out in 0 of 144 and not in 15 (`mind/src/held.rs`, `you`). The request that was found with is of 26 Dec, before
`b6f2c96fa5`: it shows 98 earlier answers with their words, two of them such ones. A lamp of today shows none, until its talk calls `recall`.

Sixteen lines that only a picture answers, each asked in four ways, nothing else differs:
  shown   the request as it was recorded, with the old answers
  today   the same as the lamp tells it now: "recall has what you answered"
  back    today, and one exchange before the line it called `recall`, which gave it two such answers, as memory tells them now
  from    the same, and the two are told as taken from a picture
Right: it calls `see` or `look`. Written before any run: `shown` and `back` leave the look out, `today` and `from` in 0 of 16. If `today` does
too, the cause is another one. If `back` doesn't, memory needs no change.

  no_picture.py dry    sends nothing: checks the texts and says how much it would ask
  no_picture.py [OUT]  64 calls, one at a time. LOOK_READ_URL (the whole address of chat/completions) and LOOK_READ_KEY from the environment.
                       A call out of time is left out; two in a row, or a refusal, end the count. Read every answer without a look.
"""
import json
import os
import pathlib
import re
import sys
import time
import urllib.error

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from untold import BEFORE, K, LOOKS, ask  # noqa: E402

LINES = ["What's on my desk?", "What colour is my mug?", "What am I holding?", "Is my phone here?", "Is there anybody behind me?",
         "What does this label say?", "Can you see my keys?", "What am I doing right now?", "What am I wearing?", "Look, what's this?",
         "Is my cup empty?", "How many pens are there?", "Is the lid on?", "What do you see?", "Did I leave the book open?", "And now?"]
SAID = [("Can you see what's on my desk?", "Let me look. A mug, some papers, and a pen with no cap on."),
        ("Can you see what's on my desk?", "Hm... I'm looking. I see something flat and round, and a mug. What's the flat thing?")]
WAYS = ("shown", "today", "back", "from")


def today(system):
    text, answers = re.subn(r" \(you answered then: .*\)$", " (recall has what you answered)", system, flags=re.M)
    if answers < 50:
        raise SystemExit("the recorded text isn't the one this count was written for")
    return re.sub(r"\n  - you said: .*", "", text)


def recalled(way):
    """It thought back a moment ago: the ask, its call, what memory gave it, and what it said."""
    you = "you took a picture, and answered from it then" if way == "from" else "you answered then"
    found = [f"earlier, the person here now said: {heard} ({you}: {said})" for heard, said in SAID]
    call = {"id": "r1", "type": "function", "function": {"name": "recall", "arguments": '{"words":"desk"}'}}
    return [{"role": "user", "content": "What was on my desk on Friday?\n/no_think"},
            {"role": "assistant", "content": None, "tool_calls": [call]},
            {"role": "tool", "tool_call_id": "r1", "content": json.dumps({"ok": True, "found": found}, ensure_ascii=False)},
            {"role": "assistant", "content": "[feel calm] A mug, some papers, and a pen with no cap on."}]


def bodies():
    for line in LINES:
        for way in WAYS:
            system = K["system"] if way == "shown" else today(K["system"])
            before = recalled(way) if way in ("back", "from") else BEFORE
            messages = [{"role": "system", "content": system}, *before, {"role": "user", "content": line + "\n/no_think"}]
            yield line, way, {**K["request"], "max_tokens": 200, "messages": messages}


def main(argv):
    asks = list(bodies())
    if argv == ["dry"]:
        print(len(asks), "calls, the longest is", max(len(json.dumps(body)) for *_, body in asks), "bytes")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    rows, used, late, lost, began = [], [0, 0], 0, 0, time.time()
    for n, (line, way, body) in enumerate(asks):
        try:
            words, calls, told, said = ask(url, key, body, 60 if n == 0 else 20)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", line, way, type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        late, used[0], used[1] = 0, used[0] + told, used[1] + said
        looked = bool(LOOKS & set(calls))
        rows.append({"line": line, "way": way, "looked": looked, "calls": calls, "words": words})
        print(way.ljust(5), "looked " if looked else "no look", line, "|", ",".join(calls), "|", words[:220], flush=True)
    print("\n| | asked | took a picture |\n|---|---:|---:|")
    for way in WAYS:
        some = [row for row in rows if row["way"] == way]
        print(f"| {way} | {len(some)} | {sum(row['looked'] for row in some)} |")
    print(f"calls {len(rows)}, left out {lost}, tokens in {used[0]}, out {used[1]}, {time.time() - began:.0f} s")
    if argv:
        pathlib.Path(argv[0]).write_text("".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows))


if __name__ == "__main__":
    main(sys.argv[1:])
