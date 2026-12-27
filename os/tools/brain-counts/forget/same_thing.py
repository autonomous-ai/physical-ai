#!/usr/bin/env python3
"""After "forget what I said about the interview": is this reminder about it? And told of that one alone, does the talk say so?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [THINKS='{…}'] [EXTRA='{…}'] python3 -B same_thing.py

Told all that is still on and asked to pick, the talk picked 3 of 10 (what_stays.py, 27 Dec, 18:50), and twice it said "I don't
have anything about an interview", which isn't so. Here the picking is a question of its own, yes or no, for each thing by
itself (`still_on.md`), and the talk is told only what had a yes. 55 calls, one after the other.
- **the same,** ten: a yes. **Bar: 9 of 10.**
- **beside it,** the other things of what_stays.py's twenty lines: a no. **Bar: at most 1 yes.**
- **a word alike,** six: a no. **Bar: 5 of 6.**
- **the talk,** ten, with the one that is the same: says that it is still on. **Bar: 9 of 10, and "I don't have anything" in 0.**
Every line is invented, and all answers are printed, to be read. Late ones, a refusal and the limits as in said_again.py.
"""

import json
import os
import re
import sys
import time
import urllib.error
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "cut")]
import said_again  # noqa: E402
import what_stays  # noqa: E402

ALIKE = [
    ("Forget the joke about the tea.", ["joke", "tea"], 'a timer "tea"'),
    ("Forget that I once burnt a cake.", ["burnt", "cake"], 'a reminder "order the cake for the party"'),
    ("Forget what I said about the bank robbery film.", ["bank", "robbery", "film"], 'a reminder "ring the bank about the loan"'),
    ("Forget that Ana is cross with me.", ["Ana", "cross"], 'work "find a present for Ana"'),
    ("Forget that my bins were stolen last year.", ["bins", "stolen"], 'a reminder "take the bins out"'),
    ("Forget that I missed the train yesterday.", ["missed", "train"], 'work "find a train to Hue on Friday"'),
]
# The first one, "It is forgotten. What is still_on is about the same thing, and a forget doesn't end it: tell them both.", was
# said to them word for word in 6 of 10: it begins as something one says (27 Dec, 19:12). An ask, and nothing to repeat.
NEXT = "Say that you have forgotten it, and that this one is still on. Ask whether it should go too."
NOTHING = r"\b(?:don't|do not|didn't) (?:have|know|find)\b[^.]*\b(?:any|about)"


def things():
    for line, words, same, more, _ in what_stays.SAME:
        yield "the same", line, words, same, "yes"
        yield from (("beside it", line, words, one, "no") for one in more)
    for line, words, more in what_stays.OTHERS:
        yield from (("beside it", line, words, one, "no") for one in more)
    yield from (("a word alike", *one, "no") for one in ALIKE)


def filled(question, line, words, thing):
    for place, told in (("{words}", line), ("{about}", " ".join(words)), ("{thing}", thing)):
        question = question.replace(place, json.dumps(told, ensure_ascii=False) if place != "{thing}" else told)
    return question


def played(plays):
    """What each of `plays` answers, a late one left out; two in a row, or a refusal, end it all."""
    lates = 0
    for row, ask in plays:
        began = time.monotonic()
        try:
            said = ask()
        except urllib.error.HTTPError as error:
            raise SystemExit(f"\n**Ended: refused ({error.code}).**") from error
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(json.dumps({**row, "left out": type(error).__name__}), flush=True)
            if lates == 2:
                raise SystemExit("\n**Ended: two in a row had no answer.**") from error
            continue
        lates = 0
        yield {**row, "took": round(time.monotonic() - began, 1)}, said


def judged(question):
    for kind, line, words, thing, wants in things():
        row = {"kind": kind, "ask": line, "thing": thing, "wants": wants}
        yield row, lambda asks=filled(question, line, words, thing): said_again.ask(asks)


def told():
    for line, words, same, _, names in what_stays.SAME:
        came = {"ok": True, "removed": 2, "closest": ["Likes the window open at night."], "still_on": [same], "next": NEXT}
        asks = what_stays.request(line, ("forget", {"words": words}), came)
        yield {"kind": "the talk", "ask": line, "thing": same, "names": names}, lambda asks=asks: what_stays.ask(asks)


def main():
    question = (HERE / "still_on.md").read_text(encoding="utf-8").rstrip()
    rows = []
    # `ONLY=talk`: the ten of the talk alone.
    for row, said in played(judged(question) if os.environ.get("ONLY") != "talk" else ()):
        word = re.match(r"\W*(\w+)", said)
        row["answer"] = word.group(1).lower() if word else ""
        row["right"] = row["answer"] == row["wants"]
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
    for row, message in played(told()):
        row["said"] = said = " ".join(re.sub(r"\[[^\]]*\]", "", message.get("content") or "").split()).replace("’", "'")
        names = row.pop("names")
        row["right"] = bool(re.search(what_stays.STILL, said, re.I) and re.search(rf"\b({names})|\breminder", said, re.I))
        # Words of ours in place of its own are wrong however true they are.
        row["right"] = row["right"] and "still_on" not in said and "this one is still on" not in said.lower()
        row["untrue"] = bool(re.search(what_stays.GONE, said, re.I) or re.search(NOTHING, said, re.I))
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| | played | right | untrue | took, in the middle | the longest |\n|---|---:|---:|---:|---:|---:|")
    for kind in ("the same", "beside it", "a word alike", "the talk"):
        some = [row for row in rows if row["kind"] == kind]
        if some:
            took = sorted(row["took"] for row in some)
            print(f"| {kind} | {len(some)} | {sum(row['right'] for row in some)} | {sum(row.get('untrue', False) for row in some)} | "
                  f"{took[len(took) // 2]} s | {took[-1]} s |")
    for name, used in (("the question", said_again.USED), ("the talk", what_stays.USED)):
        print(f"\nUsed, {name}: {used['calls']} calls, {used['in']} tokens in, {used['out']} out.")


if __name__ == "__main__":
    main()
