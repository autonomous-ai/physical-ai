#!/usr/bin/env python3
"""Which lines in a recorded list did nobody of us play? Another lamp in the room answers the same questions, and ours answers
it back (#13006 8128749633). Counts and seconds only: no words leave the Mac the recording is on.

    from_elsewhere.py LIST...      a list's folder, with run.json (its plan) and bus.jsonl or bus.jsonl.gz
    from_elsewhere.py --rows LIST  each question of the list too: clean, or how many such lines came before its answer began

A line is `ours` if half of its word pairs stand in the plan, `the lamp's` if they stand in what it was saying, and from
elsewhere if neither holds a third. Lines under four words are left out: nobody can tell whose they are. So the numbers are
near and not exact."""
import collections
import gzip
import json
import os
import re
import sys


def words(text):
    return re.sub(r"[^\w' ]", " ", (text or "").lower()).split()


def share(its, of):
    pairs = list(zip(its, its[1:]))
    have = set(zip(of, of[1:]))
    return sum(pair in have for pair in pairs) / len(pairs) if pairs else 0


def texts(plan):
    if isinstance(plan, str):
        yield plan
    elif isinstance(plan, (list, dict)):
        for one in plan.values() if isinstance(plan, dict) else plan:
            yield from texts(one)


def bus(folder):
    path = os.path.join(folder, "bus.jsonl")
    with gzip.open(path + ".gz", "rt") if os.path.exists(path + ".gz") else open(path) as file:
        for line in file:
            if any(f'"{topic}"' in line for topic in ("voice/saying", "voice/state", "hearing/line", "call/verdict", "voice/line")):
                try:
                    one = json.loads(line)
                except ValueError:
                    continue
                yield (one["at"] if one["at"] < 1e14 else one["at"] / 1000), one["t"], one["b"]


def read(folder, rows):
    with open(json.load(open(os.path.join(folder, "run.json")))["plan"]) as file:
        plan = [word for text in texts(json.load(file)) for word in [*words(text), "|"]]
    said, heard, called, ends, answers, holds, whole, since = {}, {}, {}, {}, {}, [], [], None
    for at, topic, body in bus(folder):
        if topic == "voice/saying":
            # Each piece comes twice, the second time with its end.
            said.setdefault((body.get("of"), body.get("at")), (at, words(body.get("words"))))
        elif topic == "voice/line":
            whole.append((at, words(body.get("text"))))
            if body.get("answers"):
                answers.setdefault(body["answers"], body.get("ask"))
        elif topic == "hearing/line":
            line = heard.setdefault(body["line"], [at, at, ""])
            line[1], line[2] = at, body.get("words") or line[2]
        elif topic == "call/verdict" and body.get("line") and body.get("settled"):
            called[body["line"]] = (body.get("called") or {}).get("open") is True
            if body.get("ended_us") and body.get("at_us"):
                ends.setdefault(body["line"], at - (body["at_us"] - body["ended_us"]) / 1000)
        elif topic == "voice/state":
            if body.get("holds") and since is None:
                since = at
            elif not body.get("holds") and since is not None:
                holds.append((since, at))
                since = None
    begins = {}
    for (of, _), (at, _) in said.items():
        begins[of] = min(at, begins.get(of, at))
    ours, others = [], []
    for name, (began, ended, text) in heard.items():
        its = words(text)
        if len(its) < 4:
            continue
        own = [word for at, piece in sorted(said.values()) if began - 20_000 < at < ended + 1_500 for word in piece]
        # The whole line is told once it is over: after what was heard of it.
        own += [word for at, line in whole if began - 5_000 < at < ended + 60_000 for word in ["|", *line]]
        if share(its, plan) >= 0.5:
            ours.append((name, began, ended))
        elif share(its, plan) < 0.35 and share(its, own) < 0.35:
            others.append((name, began, ended))
    beside = [end - start for start, end in holds if any(began < end and ended > start for _, began, ended in others)]
    clean = collections.Counter()
    for name, began, _ in sorted(ours, key=lambda one: one[1]):
        answer = begins.get(answers.get(name))
        if answer is None:
            clean["no answer"] += 1
        else:
            between = sum(b < answer and e > began for _, b, e in others)
            clean["disturbed" if between else "clean"] += 1
            if rows:
                after = f"{(answer - ends[name]) / 1000:.1f} s" if name in ends else "?"
                print(f"    {name[-8:]}: answered {after} after its last word, {between} from elsewhere between")
    between = f"{clean['clean']} of {clean['clean'] + clean['disturbed']}" if begins else "not recorded when they began"
    to_them = sum(name in answers for name, *_ in others)
    print(f"| `{os.path.basename(folder.rstrip('/'))}` | {len(others)} | {sum(called.get(name, False) for name, *_ in others)} | "
          f"{to_them} of {len(answers)} | {sum(beside) / 1000:.0f} of {sum(end - start for start, end in holds) / 1000:.0f} | "
          f"{between} |")


if __name__ == "__main__":
    rows = "--rows" in sys.argv
    print("| list | lines from elsewhere | taken for the lamp's | our answers that went to one | seconds the voice waited beside one | "
          "our questions answered with none between |\n|---|---:|---:|---:|---:|---:|")
    for folder in sys.argv[1:]:
        if folder != "--rows":
            read(folder, rows)
