#!/usr/bin/env python3
"""A look says "badly", and no wish comes of it. What was the thought told of that, and what did it say? For one film before the lamp's own camera (the PM on #13331, 8245364061, 31 December: a man jumps off a roof and lies there, "badly" twice, not a word).

    python3 -B what_a_danger_told.py FOLDER --day YYYY-MM-DD --at HH:MM:SS [--for SECONDS]
    python3 -B what_a_danger_told.py --test

FOLDER: the thinking's `day.*.jsonl`, plain, gzip or xz; `--at` when the film began. For each look and each whole thought in that time, in order: seconds behind the beginning, and
- of a look its `next` and `hurt`;
- of a thought what began it, **each sentence it was told of a danger or of a look, to the letter**, whether it was told so anew or it only still stood in the day, and of its answer `seeing`, `thought` and the actions.

**For films alone.** What people in the room say is left out: `listening`, `people` and `learning` of an answer, and of what it was told all but the looks. But `thought` is the model's own and may name them, and the looks tell who is there: so read it where the record lies, and post what the film shows and no more.
**What it can't say:** why. One play is one play; ask the same thought ten times before anything is changed."""
import argparse
import datetime
import json
import pathlib
import re
import sys
import tempfile

import hurt_in_the_day as day

with_me = day.with_me
# As the program tells them (`describe.rs`, `Hurt::told` and `New::told`; `stream.rs`, `saw_there`).
LOOKS = re.compile(r"hurt by it badly|may well happen there next|you looked (?:where|there)|You looked there|by your own look|saw: \"", re.I)
KEPT = ("seeing", "thought", "feeling", "actions", "wait")


def told(messages, parts):
    """([what the last message says of its looks], [what only the older ones say])"""
    texts = [with_me.told(one.get("content"), parts) or "" for one in messages]
    lines = [[line.strip() for line in text.splitlines() if LOOKS.search(line)] for text in texts]
    new = lines[-1] if lines else []
    return new, [line for its in lines[:-1] for line in its if line not in new and "badly" in line]


def answer(text):
    """The lines of an answer that are its own: a line without a label belongs to the one before."""
    out, keeps = [], False
    for line in (text or "").splitlines():
        label = re.match(r"\W*([a-z_ ]{3,20})\W*?:", line, re.I)
        if label and not re.match(r"\s*[-*] ", line):
            keeps = label[1].strip().lower() in KEPT
        if keeps and line.strip():
            out.append(line.strip())
    return out


def read(folder, since, until):
    parts, asked, out = {}, {}, []
    for row in with_me.rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
            continue
        facts, name, at = row.get("facts") or {}, str(row.get("id")), row.get("at_ms")
        if not isinstance(at, (int, float)):
            continue
        if row.get("what") == "asked" and facts.get("round") == 1 and since <= at < until:
            asked[name] = (at, facts, told(with_me.of(row, "words", "messages") or [], parts) if facts.get("cause") in ("clock", "change") else None)
        elif row.get("what") == "answered" and name in asked:
            began, was, says = asked.pop(name)
            out.append((began, at - began, name.endswith("-look"), was, says, facts.get("ended"), with_me.of(row, "words", "text") or ""))
    return sorted(out, key=lambda one: one[0])


def show(found, since):
    n = 0
    for began, took, look, facts, says, ended, text in found:
        head = f"{(began - since) / 1000:6.1f} s, {took / 1000:.1f} s long"
        if look:
            print(f"\n{head}: LOOK ({ended}) · next: {day.said(text, 'next')} · hurt: {day.said(text, 'hurt')}")
        elif says is not None:
            n += 1
            print(f"\n{head}: THOUGHT ({ended}), begun by {facts.get('new') or facts.get('cause')}")
            for title, lines in (("told now", says[0]), ("a danger that stands in what it was told before", says[1])):
                print(f"  {title}: " + ("nothing of a look" if not lines else "".join(f"\n    > {line[:900]}" for line in lines)))
            print("  says:" + ("".join(f"\n    {line[:900]}" for line in answer(text)) or " nothing that can be read"))
    return n


def test():
    since = 1_767_100_000_000
    danger = 'you looked there just now. What may well happen there next: "he lies there". Somebody would be hurt by it badly: "the man on the ground".'
    system = [{"role": "system", "content": "You are Lamp."}]
    rows = []

    def row(what, name, at, facts, words):
        rows.append({"by": "stream", "what": what, "id": name, "at_ms": since + at, "facts": facts, "words": words})
    row("asked", "r-1-look", 1_000, {"round": 1, "cause": "look"}, {"messages": system})
    row("answered", "r-1-look", 2_500, {"ended": "whole"}, {"text": "changed: yes\nnext: he lies there\nhurt: badly, the man on the ground"})
    row("asked", "r-1", 2_600, {"round": 1, "cause": "change", "new": "danger"}, {"messages": [*system, {"role": "user", "content": f"- Sam said: \"hello\"\n- 1 s ago: {danger}"}]})
    row("answered", "r-1", 4_600, {"ended": "whole"}, {"text": "listening: Sam says hello\nseeing: a man on the ground\npeople: Sam\nthought: they play\nactions:\n- look: left"})
    row("asked", "r-2", 9_000, {"round": 1, "cause": "clock"}, {"messages": [*system, {"role": "user", "content": f"- {danger}"}, {"role": "user", "content": "Now: quiet"}]})
    row("answered", "r-2", 9_500, {"ended": "over"}, {"text": ""})
    row("asked", "r-9", 99_000, {"round": 1, "cause": "clock"}, {"messages": system})
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        found = read(folder, since, since + 60_000)
    assert [one[2] for one in found] == [True, False, False], found
    assert found[1][4] == ([f"- 1 s ago: {danger}"], []) and found[2][4] == ([], [f"- {danger}"]), found
    own = "\n".join(answer(found[1][6]))
    assert "Sam" not in own and own.splitlines() == ["seeing: a man on the ground", "thought: they play", "actions:", "- look: left"], own
    assert show(found, since) == 2


def main():
    given = argparse.ArgumentParser()
    given.add_argument("folder", nargs="?")
    given.add_argument("--day")
    given.add_argument("--at")
    given.add_argument("--for", dest="long", type=float, default=60)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("\ntest: green")
    if not (given.folder and given.day and given.at):
        sys.exit(__doc__)
    since = int(datetime.datetime.fromisoformat(f"{given.day}T{given.at}").replace(tzinfo=with_me.ZONE).timestamp() * 1000)
    if not show(read(given.folder, since, since + int(given.long * 1000)), since):
        sys.exit("NOTHING READ: no whole thought in that time")


if __name__ == "__main__":
    main()
