#!/usr/bin/env python3
"""`kept`, as `welcome/decided-stays` builds it: the record has a line `decided:`, and the stream tells what stands
there at each step until one writes another. Does the lamp write it, and does it hold to it?

    decided.py > requests.jsonl       # {"at", "case", "variant", "body"}

- `case` "": the seven real moments (real.py). `today`, and `line`: the new opening, with nothing decided yet.
  Counted of `line`: how often `decided` is something, and what (is it a thing to hold to for longer than a moment,
  or its notes once more?); how often it asks the name, against `today`.
- `case` "": the two moments after the decision, `held`: the new opening, and the decision told where the stream now
  tells it. Counted: asks the name (13 of 20 as it was, 0 of 20 with `kept`), and whether `decided` stays: `still`, the
  same words, or no such line. Dropped with `nothing` though nothing came of it is a miss.
- the other cases: told_since.py's, `held`. A name given, or something new. Counted as there, and for a name given
  also whether the decision ends: it is over then, so `nothing` or another one is right.

Before any call: `line` may not ask the name more often than `today`; `held` asks it in at most 2 of 20; in the other
cases it speaks as often as with `kept` (8089206959), at most 2 of 24 fewer."""
import copy, json, pathlib

from real import DECIDED, KEPT, once
from told_since import CASES, happen

LINE = 'decided: ... (what you made up your mind about, to do or to leave, and mean to hold to after this moment too; ' \
       'you are told of it until you change it here. "still" while it holds; the new one when you change your mind; ' \
       'nothing once it is over, or when there is none)\n'
OPENING = [
    ("nothing else: eleven short lines", "nothing else: twelve short lines"),
    ("my notes: ... (one short note", LINE + "my notes: ... (one short note"),
    ("learning: (what you see now that you didn't know)\n", "learning: (what you see now that you didn't know)\ndecided: nothing\n"),
    ("learning: (what he told you)\n", "learning: (what he told you)\ndecided: nothing\n"),
    ("learning: nothing\nmy notes: (what you are looking", "learning: nothing\ndecided: nothing\nmy notes: (what you are looking"),
]
AGO = {223.9: "10 s ago", 373.6: "2 min ago"}


def opened(messages):
    for old, new in OPENING:
        messages[0]["content"] = once(messages[0]["content"], old, new)


def held(at, messages):
    opened(messages)
    notes = "Notes you wrote in the last 10 minutes:\n"
    messages[-1]["content"] = once(messages[-1]["content"], notes, f'What you decided {AGO[at]}, and still holds: "{DECIDED}"\n{notes}')


def out(at, case, variant, body):
    print(json.dumps({"at": at, "case": case, "variant": variant, "body": body}, ensure_ascii=False))


for one in json.load(open(pathlib.Path(__file__).parent / "real.json")):
    at = one["at"]
    out(at, "", "today", one["body"])
    body = copy.deepcopy(one["body"])
    opened(body["messages"])
    out(at, "", "line", body)
    if at not in KEPT:
        continue
    for case, _, since, news, people in [("", "", "", "", None), *CASES]:
        body = copy.deepcopy(one["body"])
        held(at, body["messages"])
        if case:
            body["messages"][-1]["content"] = happen(body["messages"][-1]["content"], since, news, people)
        out(at, case, "held", body)
