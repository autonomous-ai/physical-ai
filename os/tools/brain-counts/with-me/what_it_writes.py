#!/usr/bin/env python3
"""A thought writes twelve lines and its actions. What does each line weigh, how often does it say nothing, and what would be lost without those that no program reads? (The PM's W, 8260816815 on #13392.)
No model; no word it thought is printed, only numbers.

    what_it_writes.py RECORD --from "2026-12-31 13:30" --to "2026-12-31 14:30"
    what_it_writes.py --test

RECORD: the folder of the thinking's day.*.jsonl. Whole thoughts alone. Letters with the label and the line's end; tokens at 3.7 letters, as Backend reckons (8254199863 on #13331).
- **Who reads a line** is by the code of fc89b46116 and stands in `READ`: `habits` and `learning` go to no program, `thought` and `action selection` only with an action, as the reason for it.
  All twelve are read once more as the page of the day is written, from thoughts that have grown old.
- **`only there`:** of a line that says something, the share of its words (four letters and more) that stand in no other line and no action of the same record. *High: with the line a fact would go.*
- **the ways,** each upon the one before: 1. no line that says nothing · 2. `habits` goes, `learning` too · 3. `thought` and `action selection` as one line, the longer of the two, and only with an action
**Set before any run:** `learning` may go only if at most 1 in 20 thoughts has a `learning` with half or more of its words only there and no note action beside it. Else it stays, and is written only when it says something."""
import argparse
import collections
import datetime
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import with_me  # noqa: E402

READ = {"seeing": "talk, next thought", "listening": "whom an act answers", "the people": "talk", "the mood": "body, light", "awareness": "talk", "thought": "talk, with an action", "attending": "eyes",
        "habits": "nobody", "action selection": "talk, with an action", "learning": "nobody", "my notes": "next thought", "waits for": "next thought"}
NAMES = {"people": "the people", "mood": "the mood", "selection": "action selection", "notes": "my notes"}
NOTHING = re.compile(r"(nothing|none|no|still|no action|no one( here)?|nobody( here)?|empty|n/?a|-|)[.!]?", re.I)
LETTERS = 3.7


def record(text):
    """({line: what it says}, [actions], letters of the actions, letters in all): read as the program does, by the label, a line behind a dash is an action"""
    said, acts, acts_long = {}, [], 0
    for line in (text or "").splitlines():
        bare = line.strip()
        label, colon, rest = bare.lstrip("*# ").partition(":")
        name = label.strip(" *").lower().replace("_", " ")
        name = NAMES.get(name, name)
        if bare.startswith("-") or name == "actions":
            acts_long += len(line) + 1
            if bare.startswith("-"):
                acts.append(bare.lstrip("- "))
            elif rest.strip(" *").lower().rstrip(".") not in ("", "none", "nothing"):
                acts.append(rest.strip())
        elif colon and name in READ:
            said[name] = (rest.strip(" *"), len(line) + 1)
    return said, acts, acts_long, len(text or "") + 1


def words(text):
    return {word for word in re.findall(r"[^\W\d_]{4,}", text.lower())}


def only_there(said, acts, name):
    """The share of a line's words that nothing else in its record has; None for a line without such a word"""
    its = words(said[name][0])
    rest = words(" ".join([text for other, (text, _) in said.items() if other != name] + acts))
    return len(its - rest) / len(its) if its else None


def ways(said, acts, acts_long):
    full = {name: long for name, (text, long) in said.items()}
    some = {name: long for name, long in full.items() if not NOTHING.fullmatch(said[name][0])}
    read = {name: long for name, long in some.items() if READ[name] != "nobody"}
    why = [read.pop(name) for name in ("thought", "action selection") if name in read]
    return [sum(kept) + acts_long for kept in (full.values(), some.values(), [*read.values(), *why], [*read.values(), max(why, default=0) if acts else 0])]


def tell(texts):
    every = [record(text) for text in texts]
    every = [one for one in every if one[0]]
    n = len(every)
    total = sum(long for *_, long in every)
    print(f"{n} whole thoughts, {total / n:.0f} letters each, some {total / n / LETTERS:.0f} tokens\n\n| line | who reads it | says something, of 100 | letters each | tokens | only there, the middle | half or more only there, of 100 thoughts |\n|---|---|---:|---:|---:|---:|---:|")
    lost = 0
    for name in READ:
        its = [one for one in every if name in one[0]]
        some = [one for one in its if not NOTHING.fullmatch(one[0][name][0])]
        shares = sorted(share for one in some if (share := only_there(one[0], one[1], name)) is not None)
        alone = sum(share >= 0.5 for share in shares)
        long = sum(one[0][name][1] for one in its) / n
        print(f"| {name} | {READ[name]} | {100 * len(some) / n:.0f} | {long:.0f} | {long / LETTERS:.0f} | {f'{shares[len(shares) // 2]:.2f}' if shares else '–'} | {100 * alone / n:.0f} |")
        if name == "learning":
            lost = sum((only_there(one[0], one[1], name) or 0) >= 0.5 and not any(act.lower().startswith("note") for act in one[1]) for one in some)
    acts = sum(one[2] for one in every) / n
    print(f"| the actions | the body, the talk | {100 * sum(bool(one[1]) for one in every) / n:.0f} | {acts:.0f} | {acts / LETTERS:.0f} | | |")
    whom = collections.Counter("for me" if text.lower().startswith("for me") else "not for me" if text.lower().startswith("not for me") else "nothing" if NOTHING.fullmatch(text) else "else" for one in every if "listening" in one[0] for text in [one[0]["listening"][0]])
    print("\n`listening`: " + " · ".join(f"{name} {count}" for name, count in whom.most_common()))
    left = [sum(ways(*one[:3])[k] for one in every) / n / LETTERS for k in range(4)]
    print("\n| | tokens a thought |\n|---|---:|\n" + "\n".join(f"| {name} | {some:.0f} |" for name, some in zip(("as it is", "1. no line that says nothing", "2. and `habits` and `learning` gone", "3. and one reason, only with an action"), left)))
    holds = 20 * lost <= n
    print(f"\n`learning` that would be lost, in {lost} of {n}: " + ("**it may go**" if holds else "**it stays, written only when it says something**"))
    return left, holds


def read(folder, since, until):
    for row in with_me.rows(folder):
        if row.get("by") == "stream" and row.get("what") == "answered" and not (row.get("id") or "").endswith("-look") and since <= row["at_ms"] < until and (row.get("facts") or {}).get("ended") == "whole":
            yield with_me.of(row, "words", "text") or ""


def test():
    quiet = "seeing: the red cable\nlistening: nothing\nthe people: no one here\nthe mood: still\nawareness: that cable\nthought: where does it lead\nattending: thing, the cable\nhabits: nothing\naction selection: no action\nlearning: nothing\nmy notes: the cable\nwaits for: the air; again in 10\nactions: none"
    busy = quiet.replace("learning: nothing", "learning: Paula collects stamps").replace("action selection: no action", "action selection: a kid would wiggle").replace("actions: none", "actions:\n- act: happy_wiggle")
    said, acts, long, total = record(busy)
    assert len(said) == 12 and acts == ["act: happy_wiggle"] and sum(long for _, long in said.values()) + long == total == len(busy) + 1
    assert only_there(said, acts, "learning") == 1 and only_there(said, acts, "my notes") == 0
    full, some, less, one = ways(said, acts, long)
    assert full == total and some == full - len("listening: nothing\nthe people: no one here\nthe mood: still\nhabits: nothing\n") and less == some - len("learning: Paula collects stamps\n")
    assert one == less - len("thought: where does it lead\n")
    said, acts, long, _ = record(quiet)
    assert not acts and ways(said, acts, long)[3] == ways(said, acts, long)[2] - len("thought: where does it lead\n")
    # Bold, another name for a line, an action on the label's own line.
    said, acts, *_ = record("**mood:** happy, small\nnotes: a mug\nactions: light: warm")
    assert said["the mood"][0] == "happy, small" and "my notes" in said and acts == ["light: warm"]
    assert tell([quiet] * 19 + [busy])[1] and not tell([quiet] * 18 + [busy] * 2)[1]
    assert tell([quiet] * 9 + [busy + "\n- note: today: Paula collects stamps"])[1]
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin")
    given.add_argument("--to")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    since, until = (datetime.datetime.fromisoformat(clock).replace(tzinfo=with_me.ZONE).timestamp() * 1000 for clock in (given.begin, given.to))
    texts = list(read(given.record, since, until))
    if not any(record(text)[0] for text in texts):
        sys.exit("**This record has no whole thought in that time: nothing can be said.**")
    tell(texts)


if __name__ == "__main__":
    main()
