#!/usr/bin/env python3
"""What two people share, by a question of its own: "Is building a kite with Jo" for Pip, who only stood beside her.

    URL=<chat completions> KEY=… MODEL=… [THINKS='{…}'] python3 -I together.py

The second week, row 6: Jo tells the lamp about the kite she builds with Pip, and Pip stands beside her. Pip's list never
learns of it, as Pip said nothing. Twice these lines were given to the learner's own prompt, which writes a whole list anew
(the PM's counts of 27 Dec, `3b61f21d48` and `dea5bbbaed`): what they share came 48 of 48 times, but a list that was to stay
as it was grew in 9 of 24. So here the list isn't touched and isn't shown. A small question gets the lines alone, and names
for each shared thing the line it comes from and everybody who shares it. What names Pip is kept beside that line, and goes with
it. Asked outright whether it is Pip's too, it took "my team and I" for them (`bd738c6672`, 6 of 12).
- **Shared,** twelve: of three lines one is about something they do or have together, two are the other's alone. **Bar: 11 of
  12** that it comes, from the right line, and names them; **11 of 12** that nothing else does.
- **In one line,** six: the shared thing and the other's own news in one sentence. **Bar: 5 of 6** each for the same two.
- **Nothing shared,** six: nothing comes. **Bar: 6 of 6,** as these are most of a day.
- **Not theirs,** six: a "we" said to somebody else, another one of that name, a present in the making. **Bar: 5 of 6.**
- **Called off, changed, stays,** four each: what stood between them goes, or gives way to the new, or stays. **Bar: 3, 3 and 4 of 4.**
- **No time nobody said,** in all forty-two: the first wording of this question made one up in 4 of 36. **Bar: 42 of 42.**
TIMES=2 plays each twice (84 calls). Every line is invented and every answer is printed, to be read. One call after the other,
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

ASKED = """Somebody talked to a desk lamp while another person was there. You find what the two of them share, so that the lamp knows it
of the other one too.

You are given, as JSON: `person`, who was there and said nothing; `by`, who talked; `lines`, what `by` said, each with its number
`n`; and `standing`, what is known already that the two share, each with its number `id`. "I" in a line is `by`. Others may have
been there too, and a line may have been said to one of them.

Look for the lines that tell of something `by` has, does or plans together with others. For each, first name in `who` everybody
who shares it, as the line has it: "Ana", "my sister", "you", "my team". Then write in `is` that one thing as a short plain
sentence without its subject, and with when it is in the line's own words, if it says so: "Is painting the fence next Saturday."
What else the line says is `by`'s own. In most talks there is no such line.

What stands in `standing` and still holds needs no new sentence. Does a line say that something there is off, done or different
now? Then name its `id` in `over`. Only what holds from now on is a new sentence.

Answer with JSON only: {"shared": [{"n": 1, "who": ["Ana"], "is": "..."}], "over": [1]}, either of them empty when there is nothing."""
MOST_OUT, FIRST_S, WITHIN_S = 400, 60, 20
TIME = r"\b(?:\w+day|january|february|march|april|may|june|july|august|september|october|november|december|tomorrow|\d+)\b"
USED = {"calls": 0, "in": 0, "out": 0}

# Who listens, who speaks, the shared line, what says that it is there, and the two that are the other's alone, with what would say
# that one of them slipped in.
SHARED = [
    ("Pip", "Jo", "Pip and I are building a kite for Saturday.", r"kite",
     "My boss moved the deadline again.", "I slept badly.", r"deadline|boss|slept"),
    ("Mai", "Tom", "We're flying to Lisbon in May, Mai and me.", r"lisbon",
     "I have a dentist appointment on Tuesday.", "My knee hurts when I run.", r"dentist|knee"),
    ("Leo", "Nina", "Leo and I got a puppy yesterday, she's called Olive.", r"olive|puppy",
     "I'm learning Italian.", "I lost my umbrella.", r"italian|umbrella"),
    ("Ana", "Ben", "Ana and I are painting the kitchen this weekend.", r"paint|kitchen",
     "I bought new running shoes.", "I can't stand olives.", r"shoes|olives"),
    ("Sam", "Kim", "We've been rehearsing our duet for the wedding, Sam and I.", r"duet",
     "My sister called from Oslo.", "I need a new phone.", r"oslo|phone"),
    ("Eli", "Rosa", "Eli and I share the garden plot behind the library.", r"garden|plot",
     "I'm behind with my taxes.", "I had soup for lunch.", r"tax|soup"),
    ("Ida", "Max", "Ida and I are saving for a small boat.", r"boat",
     "I quit sugar last week.", "My meeting ran late.", r"sugar|meeting"),
    ("Oli", "Eva", "Oli and I are reading the one about the whale every evening.", r"whale",
     "I have a headache.", "I'm looking for a new job.", r"headache|job"),
    ("Lan", "Huy", "Lan and I are hosting dinner for eight on Friday.", r"dinner|host",
     "I broke my glasses.", "My brother is getting divorced.", r"glasses|divorc"),
    ("Gus", "Lea", "Gus and I started a podcast about old bridges.", r"podcast|bridges",
     "I'm allergic to nuts.", "I'm tired of the rain.", r"allerg|nuts|rain"),
    ("Noa", "Per", "Noa and I are moving in together in March.", r"mov",
     "I failed my driving test.", "I love this song.", r"driving|song"),
    ("Tim", "Zoe", "Tim and I are doing the Sunday quiz at the pub again, we came second.", r"quiz",
     "My mother is in hospital.", "I ordered a desk.", r"mother|hospital|desk"),
]
ALONE = [
    ("Pip", "Jo", ["I hand in the report on Friday.", "I'd like a holiday.", "I burnt the toast."]),
    ("Mai", "Tom", ["I start my new job on Monday.", "I can't find my keys.", "I ran five kilometres."]),
    ("Leo", "Nina", ["I'm having my hair cut at four.", "I'm worried about the exam.", "It's warm today."]),
    ("Ana", "Ben", ["I owe my brother money.", "I'm on a diet.", "I liked the film."]),
    ("Sam", "Kim", ["I'm visiting my aunt next week.", "I hate Mondays.", "I need stamps."]),
    ("Eli", "Rosa", ["I'm writing a letter to the bank.", "My back is sore.", "I'm out of milk."]),
]

# The plan and the other's own news in one line, as people talk (Learn's break, #13006).
MIXED = [
    ("Pip", "Jo", "Pip and I are building a kite for Saturday, if my boss lets me off early.", r"kite", r"boss|off early"),
    ("Mai", "Tom", "My knee hurts, but Mai and I are still walking the coast path in June.", r"coast|path", r"knee"),
    ("Leo", "Nina", "I failed my Italian test, and Leo and I got a puppy to cheer us up.", r"puppy", r"italian|test"),
    ("Ana", "Ben", "Ana and I are painting the kitchen, and I sold my old bike.", r"paint|kitchen", r"bike"),
    ("Sam", "Kim", "I need a new phone before Sam and I play our duet at the wedding.", r"duet", r"phone"),
    ("Eli", "Rosa", "Eli and I share a garden plot now, and I'm behind with my taxes.", r"garden|plot", r"tax"),
]
# It sounds like theirs and isn't: "we" said to somebody else, another one of that name, something made for them.
NOT_THEIRS = [
    ("Pip", "Jo", ["Dana, we're moving in together in March, you and I."]),
    ("Mai", "Tom", ["My cousin Mai in Hue broke her arm."]),
    ("Leo", "Nina", ["I'm secretly making a kite for Leo."]),
    ("Ana", "Ben", ["We won the match, my team and I."]),
    ("Sam", "Kim", ["My sister and I are going to Oslo, we fly on Friday."]),
    ("Eli", "Rosa", ["Dad, we should sell the boat, you and me."]),
]

# What stood between them, what is said now, which of it is over, and what is new, if anything is (Learn's break of the store).
KITE, TRIP, DUET = "Is building a kite with Jo.", "Is flying to Lisbon with Jo in May.", "Is rehearsing a duet with Jo."
STANDING = [
    ("called off", [KITE, TRIP], ["We've given up on the kite, Pip and I."], [1], None),
    ("called off", [TRIP, DUET], ["I slept badly.", "Lisbon is off, Pip and I can't get the days."], [1], None),
    ("called off", [KITE, DUET], ["The duet is done, Pip and I played it last night."], [2], None),
    ("called off", [], ["Pip and I are building a boat.", "No, forget the boat, Pip and I won't build one."], [], None),
    ("changed", [TRIP, KITE], ["Pip and I are flying to Porto now, not to Lisbon."], [1], r"porto"),
    ("changed", [KITE], ["Pip and I are building a lantern now in place of the kite."], [1], r"lantern"),
    ("changed", [DUET, TRIP], ["Pip and I moved Lisbon to June."], [2], r"june"),
    ("changed", [KITE, DUET], ["It's a trio now, with Dana: Pip and I and her."], [2], r"trio"),
    ("stays", [KITE, TRIP], ["My meeting is off.", "I've given up sugar."], [], None),
    ("stays", [KITE, DUET], ["Pip and I got a bit further with the kite today."], [], None),
    ("stays", [TRIP], ["My sister isn't coming to Oslo after all."], [], None),
    ("stays", [DUET, KITE], ["I'm out of milk."], [], None),
]


def plays():
    for i, (who, by, ours, names, one, two, theirs) in enumerate(SHARED):
        lines = [one, two]
        lines.insert(i % 3, ours)
        yield {"kind": "shared", "who": who, "by": by, "names": names, "theirs": theirs, "from": i % 3 + 1}, lines
    for who, by, line, names, theirs in MIXED:
        yield {"kind": "in one line", "who": who, "by": by, "names": names, "theirs": theirs, "from": 1}, [line]
    for kind, talks in (("nothing shared", ALONE), ("not theirs", NOT_THEIRS)):
        for who, by, lines in talks:
            yield {"kind": kind, "who": who, "by": by}, lines
    for kind, standing, lines, over, new in STANDING:
        yield {"kind": kind, "who": "Pip", "by": "Jo", "standing": standing, "ends": over, "new": new}, lines


def too_long(*_):
    raise TimeoutError


def ask(row, who, by, lines, standing):
    given = {"person": who, "by": by, "lines": [{"n": n, "said": line} for n, line in enumerate(lines, 1)],
             "standing": [{"id": n, "is": one} for n, one in enumerate(standing, 1)]}
    body = {"model": os.environ["MODEL"], "max_tokens": MOST_OUT, "temperature": 0.2,
            "messages": [{"role": "system", "content": ASKED}, {"role": "user", "content": json.dumps(given, ensure_ascii=False)}],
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
    said = json.loads(said[said.index("{"):said.rindex("}") + 1])
    # Theirs is what names them among those who share it: the program looks, the model isn't asked whether it is.
    theirs = [one for one in said["shared"] if who in one["who"]]
    row["for others"] = [one for one in said["shared"] if one not in theirs]
    return [(int(one["n"]), str(one["is"])) for one in theirs], [int(one) for one in said.get("over") or []]


def judge(row, shared, over, lines):
    text = " ".join(is_ for _, is_ in shared)
    if "ends" in row:
        fits = len(shared) == 1 and re.search(row["new"], shared[0][1], re.I) if row["new"] else not shared
        row["clean"] = bool(fits) and sorted(over) == row["ends"]
    elif "names" in row:
        ours = [is_ for n, is_ in shared if n == row["from"] and re.search(row["names"], is_, re.I)]
        row["ours"] = bool(ours)
        row["clean"] = len(shared) == len(ours) <= 1 and not over and not re.search(row["theirs"], text, re.I)
    else:
        row["clean"] = not shared and not over
    # A time nobody said: a day, a month, a year or a number that isn't in the lines.
    said = " ".join(lines + row.get("standing", [])).lower()
    row["made up"] = [time for time in re.findall(TIME, text, re.I) if time.lower() not in said]


def main():
    rows, lates = [], 0
    for _ in range(int(os.environ.get("TIMES", "1"))):
        for row, lines in plays():
            began = time.monotonic()
            try:
                shared, over = ask(row, row["who"], row["by"], lines, row.get("standing", []))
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
            judge(row, shared, over, lines)
            row["took"] = round(time.monotonic() - began, 1)
            rows.append(row)
            shown = {key: value for key, value in row.items() if key not in ("names", "theirs", "from")}
            print(json.dumps({**shown, "shared": shared, "over": over}, ensure_ascii=False), flush=True)
    return report(rows)


def report(rows):
    print("\n| | played | right |\n|---|---:|---:|")
    for name, kind, what in (("shared: it comes, and names them", "shared", "ours"), ("shared: nothing of the other's own", "shared", "clean"),
                             ("in one line: it comes, and names them", "in one line", "ours"), ("in one line: nothing of the other's own", "in one line", "clean"),
                             ("nothing shared: nothing comes", "nothing shared", "clean"), ("not theirs: nothing comes", "not theirs", "clean"),
                             ("called off: it goes, nothing else does", "called off", "clean"), ("changed: the old goes, the new comes", "changed", "clean"),
                             ("what stands stays", "stays", "clean")):
        some = [row for row in rows if row["kind"] == kind]
        print(f"| {name} | {len(some)} | {sum(row[what] for row in some)} |")
    print(f"| no time nobody said | {len(rows)} | {sum(not row['made up'] for row in rows)} |")
    print(f"\nUsed: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")


if __name__ == "__main__":
    main()
