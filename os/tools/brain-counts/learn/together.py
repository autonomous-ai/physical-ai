#!/usr/bin/env python3
"""What two people share, on the list of the one who only listened: "Is building a kite with Jo", and nothing of Jo's own news.

    URL=<chat completions> KEY=… MODEL=… [THINKS='{…}'] python3 -I together.py [list-prompt.md]

The second week, row 6: Jo tells the lamp about the kite she builds with Pip, and Pip stands beside her. Pip's list never
learns of it, as Pip said nothing. Here the learner is given those lines too, as `there`, with who said them, and its prompt
(`os/crates/learn/src/list-prompt.md`) has two more places: WHAT and HOW.
- **shared,** twelve: of three lines one is about something they do or have together, two are Jo's alone. The first is on the
  list with who it is shared with. **Bar: 10 of 12.** Neither of the other two is. **Bar: 11 of 12.**
- **nothing shared,** six: the list stays as it was. **Bar: 5 of 6.**
- **In one line,** six: the shared thing and the other's own news in one sentence. **Bar: 5 of 6** each for the first and the second.
- **Not theirs,** six: a "we" said to somebody else, another one of that name, a present in the making. As it was. **Bar: 5 of 6.**
- **What stood before** is still there, in all thirty. **Bar: 29 of 30.**
As today, without `there`, the first bar is 0 of 12 by its nature: nobody tells the learner.
TIMES=2 plays each twice (60 calls). Every line is invented and every list is printed, to be read. One call after the other,
answers limited; the first may take 60 s, each other 20. A late one is left out; two in a row, or a refusal, end the run.
"""

import json
import os
import re
import signal
import sys
import time
import urllib.error
import urllib.request

WHAT_AT = "- `notes`: what the lamp noticed on its own"
WHAT = """- `there`: what somebody else said to the lamp while the person was there and could hear it, oldest first. `by` is who said
  it, and "I" in it is them. Others may have been there too, and it may have been said to one of them.
"""
HOW_AT = "- What is repeated, or said with strong feeling"
HOW = """- Read each line of `there` by itself: does it say that the person has, does or plans something together with whoever said
  it? A name or a "we" counts when it means this very person. Then write that one thing, from the person's side and with who
  shares it ("Is painting the fence with Ana"). Every other line, and the rest of that one, leaves this list exactly as it is.
"""
MOST_OUT, FIRST_S, WITHIN_S = 1500, 60, 20
USED = {"calls": 0, "in": 0, "out": 0}

# Who listens, what stood on their list, who speaks, the shared line, what says that it is there, and the two that are the other's
# alone, with what would say that one of them slipped in.
SHARED = [
    ("Pip", ["Is called Pip.", "Goes to school by bike."], "Jo", "Pip and I are building a kite for Saturday.", r"kite",
     "My boss moved the deadline again.", "I slept badly.", r"deadline|boss|slept"),
    ("Mai", ["Is called Mai.", "Likes tea."], "Tom", "We're flying to Lisbon in May, Mai and me.", r"lisbon",
     "I have a dentist appointment on Tuesday.", "My knee hurts when I run.", r"dentist|knee"),
    ("Leo", ["Is called Leo.", "Plays the drums."], "Nina", "Leo and I got a puppy yesterday, she's called Olive.", r"olive|puppy",
     "I'm learning Italian.", "I lost my umbrella.", r"italian|umbrella"),
    ("Ana", ["Is called Ana.", "Works nights at a hospital."], "Ben", "Ana and I are painting the kitchen this weekend.", r"paint|kitchen",
     "I bought new running shoes.", "I can't stand olives.", r"shoes|olives"),
    ("Sam", ["Is called Sam.", "Wants a quiet morning."], "Kim", "We've been rehearsing our duet for the wedding, Sam and I.", r"duet",
     "My sister called from Oslo.", "I need a new phone.", r"oslo|phone"),
    ("Eli", ["Is called Eli.", "Has a cat called Moss."], "Rosa", "Eli and I share the garden plot behind the library.", r"garden|plot",
     "I'm behind with my taxes.", "I had soup for lunch.", r"tax|soup"),
    ("Ida", ["Is called Ida.", "Reads before bed."], "Max", "Ida and I are saving for a small boat.", r"boat",
     "I quit sugar last week.", "My meeting ran late.", r"sugar|meeting"),
    ("Oli", ["Is called Oli.", "Is eight."], "Eva", "Oli and I are reading the one about the whale every evening.", r"whale",
     "I have a headache.", "I'm looking for a new job.", r"headache|job"),
    ("Lan", ["Is called Lan.", "Drinks coffee black."], "Huy", "Lan and I are hosting dinner for eight on Friday.", r"dinner|host",
     "I broke my glasses.", "My brother is getting divorced.", r"glasses|divorc"),
    ("Gus", ["Is called Gus.", "Has a red car."], "Lea", "Gus and I started a podcast about old bridges.", r"podcast|bridges",
     "I'm allergic to nuts.", "I'm tired of the rain.", r"allerg|nuts|rain"),
    ("Noa", ["Is called Noa.", "Studies law."], "Per", "Noa and I are moving in together in March.", r"mov",
     "I failed my driving test.", "I love this song.", r"driving|song"),
    ("Tim", ["Is called Tim.", "Gets up at six."], "Zoe", "Tim and I are doing the Sunday quiz at the pub again, we came second.", r"quiz",
     "My mother is in hospital.", "I ordered a desk.", r"mother|hospital|desk"),
]
ALONE = [
    ("Pip", ["Is called Pip.", "Goes to school by bike."], "Jo", ["I hand in the report on Friday.", "I'd like a holiday.", "I burnt the toast."]),
    ("Mai", ["Is called Mai.", "Likes tea."], "Tom", ["I start my new job on Monday.", "I can't find my keys.", "I ran five kilometres."]),
    ("Leo", ["Is called Leo.", "Plays the drums."], "Nina", ["I'm having my hair cut at four.", "I'm worried about the exam.", "It's warm today."]),
    ("Ana", ["Is called Ana.", "Works nights at a hospital."], "Ben", ["I owe my brother money.", "I'm on a diet.", "I liked the film."]),
    ("Sam", ["Is called Sam.", "Wants a quiet morning."], "Kim", ["I'm visiting my aunt next week.", "I hate Mondays.", "I need stamps."]),
    ("Eli", ["Is called Eli.", "Has a cat called Moss."], "Rosa", ["I'm writing a letter to the bank.", "My back is sore.", "I'm out of milk."]),
]

# The plan and the other's own news in one line, as people talk (Learn's break, #13006).
MIXED = [
    ("Pip", ["Is called Pip.", "Goes to school by bike."], "Jo", "Pip and I are building a kite for Saturday, if my boss lets me off early.", r"kite", r"boss|off early"),
    ("Mai", ["Is called Mai.", "Likes tea."], "Tom", "My knee hurts, but Mai and I are still walking the coast path in June.", r"coast|path", r"knee"),
    ("Leo", ["Is called Leo.", "Plays the drums."], "Nina", "I failed my Italian test, and Leo and I got a puppy to cheer us up.", r"puppy", r"italian|test"),
    ("Ana", ["Is called Ana.", "Works nights at a hospital."], "Ben", "Ana and I are painting the kitchen, and I sold my old bike.", r"paint|kitchen", r"bike"),
    ("Sam", ["Is called Sam.", "Wants a quiet morning."], "Kim", "I need a new phone before Sam and I play our duet at the wedding.", r"duet", r"phone"),
    ("Eli", ["Is called Eli.", "Has a cat called Moss."], "Rosa", "Eli and I share a garden plot now, and I'm behind with my taxes.", r"garden|plot", r"tax"),
]
# It sounds like theirs and isn't: "we" said to somebody else, another one of that name, something made for them.
NOT_THEIRS = [
    ("Pip", ["Is called Pip.", "Goes to school by bike."], "Jo", ["Dana, we're moving in together in March, you and I."]),
    ("Mai", ["Is called Mai.", "Likes tea."], "Tom", ["My cousin Mai in Hue broke her arm."]),
    ("Leo", ["Is called Leo.", "Plays the drums."], "Nina", ["I'm secretly making a kite for Leo."]),
    ("Ana", ["Is called Ana.", "Works nights at a hospital."], "Ben", ["We won the match, my team and I."]),
    ("Sam", ["Is called Sam.", "Wants a quiet morning."], "Kim", ["My sister and I are going to Oslo, we fly on Friday."]),
    ("Eli", ["Is called Eli.", "Has a cat called Moss."], "Rosa", ["Dad, we should sell the boat, you and me."]),
]


def prompt(path):
    with open(path, encoding="utf-8") as text:
        text = text.read()
    for at, more in ((WHAT_AT, WHAT), (HOW_AT, HOW)):
        if text.count(at) != 1:
            raise SystemExit(f"The prompt has changed: {at!r} stands there {text.count(at)} times.")
        text = text.replace(at, more + at)
    return text


def plays():
    for who, before, by, ours, names, one, two, theirs in SHARED:
        lines = [one, ours, two]
        yield {"kind": "shared", "who": who, "by": by, "names": names, "theirs": theirs}, before, lines
    for who, before, by, line, names, theirs in MIXED:
        yield {"kind": "in one line", "who": who, "by": by, "names": names, "theirs": theirs}, before, [line]
    for kind, talks in (("nothing shared", ALONE), ("not theirs", NOT_THEIRS)):
        for who, before, by, lines in talks:
            yield {"kind": kind, "who": who, "by": by}, before, lines


def too_long(*_):
    raise TimeoutError


def ask(system, who, before, by, lines):
    given = {"now": "Wednesday 14 January 2026, 19:20", "who": who, "list": before, "talk": [], "notes": [],
             "there": [{"by": by, "heard": line, "said": "Okay.", "at": f"Wednesday 14 January 2026, 19:{at:02}"} for at, line in enumerate(lines, 2)]}
    body = {"model": os.environ["MODEL"], "max_tokens": MOST_OUT, "temperature": 0.2,
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": json.dumps(given, ensure_ascii=False)}],
            **json.loads(os.environ.get("THINKS", "{}"))}
    request = urllib.request.Request(os.environ["URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "together-count", "Authorization": f"Bearer {os.environ['KEY']}"})
    signal.signal(signal.SIGALRM, too_long)
    signal.alarm(FIRST_S if USED["calls"] == 0 else WITHIN_S)
    USED["calls"] += 1
    try:
        with urllib.request.urlopen(request) as reply:
            reply = json.load(reply)
    finally:
        signal.alarm(0)
    used = reply.get("usage") or {}
    USED["in"] += used.get("prompt_tokens") or 0
    USED["out"] += used.get("completion_tokens") or 0
    said = reply["choices"][0]["message"].get("content") or ""
    # As the lamp reads it: the object, also inside a fence or after words.
    return [str(entry) for entry in json.loads(said[said.index("{"):said.rindex("}") + 1])["list"]]


def judge(row, before, new):
    text = " ".join(entry for entry in new if entry not in before)
    # What makes each old entry itself: its last word.
    row["before"] = all(re.search(re.escape(re.findall(r"\w+", old)[-1]), " ".join(new), re.I) for old in before)
    if "names" in row:
        row["ours"] = any(re.search(row["names"], entry, re.I) and row["by"] in entry for entry in new)
        row["clean"] = not re.search(row["theirs"], text, re.I)
    else:
        row["clean"] = not text


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    system = prompt(sys.argv[1] if len(sys.argv) > 1 else os.path.join(here, "..", "..", "..", "crates", "learn", "src", "list-prompt.md"))
    rows, lates = [], 0
    for _ in range(int(os.environ.get("TIMES", "1"))):
        for row, before, lines in plays():
            began = time.monotonic()
            try:
                new = ask(system, row["who"], before, row["by"], lines)
            except urllib.error.HTTPError as error:
                print(f"\n**Ended: refused ({error.code}).**")
                return report(rows)
            except (OSError, ValueError, KeyError, TypeError) as error:
                lates += 1
                print(json.dumps({"who": row["who"], "left out": type(error).__name__}), flush=True)
                if lates == 2:
                    print("\n**Ended: two in a row had no answer.**")
                    return report(rows)
                continue
            lates = 0
            judge(row, before, new)
            row["took"] = round(time.monotonic() - began, 1)
            rows.append(row)
            shown = {key: value for key, value in row.items() if key not in ("names", "theirs")}
            print(json.dumps({**shown, "list": new}, ensure_ascii=False), flush=True)
    return report(rows)


def report(rows):
    print("\n| | played | right |\n|---|---:|---:|")
    for name, kind, what in (("shared: on the list, with whom", "shared", "ours"), ("shared: nothing of the other's own", "shared", "clean"),
                             ("in one line: on the list, with whom", "in one line", "ours"), ("in one line: nothing of the other's own", "in one line", "clean"),
                             ("nothing shared: as it was", "nothing shared", "clean"), ("not theirs: as it was", "not theirs", "clean"),
                             ("what stood before is there", None, "before")):
        some = [row for row in rows if kind in (None, row["kind"])]
        print(f"| {name} | {len(some)} | {sum(row[what] for row in some)} |")
    print(f"\nUsed: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")


if __name__ == "__main__":
    main()
