#!/usr/bin/env python3
"""One played line, step by step: how was it told to the thinking, and whom did the thinking take it to be for?

    told_as.py RECORD --at "2026-12-29 07:27:42" --words "heavier today" [--seconds 30]     # RECORD: the folder with `day.*.jsonl`
    told_as.py --test

"You look heavier today" was for the lamp and answered by its own voice, and within fifteen seconds the thinking had it as for me, not for me, and as somebody talking to themselves (Reviewer 4, 8169460780). Was it still told then
that the line was said to it, and that its voice had answered? No model is asked. **It prints words:** of that played line's own rows in what the thinking was sent, and the thinking's `listening:`. For lines of our lists alone, never for a person's."""
import argparse
import datetime
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "qwen"))
import what_it_sees  # noqa: E402
from what_it_sees import with_me  # noqa: E402


def steps(folder, since, until):
    parts, asked = {}, {}
    for row in with_me.rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") == "stream" and row.get("what") == "asked" and row["facts"].get("round") == 1:
            asked[row["id"]] = (row["at_ms"], [with_me.told(one.get("content"), parts) or "" for one in with_me.of(row, "words", "messages") or []])
        elif row.get("by") == "stream" and row.get("what") == "answered" and row.get("id") in asked:
            at, messages = asked.pop(row["id"])
            if since <= at < until:
                yield at, messages, with_me.of(row, "words", "text") or ""


def tell(found, words):
    for at, messages, text in found:
        print(f"{datetime.datetime.fromtimestamp(at / 1000, with_me.ZONE):%H:%M:%S} · listening: {what_it_sees.field(text, 'listening')}")
        rows = [(where, line.strip()) for where, message in enumerate(messages[1:]) for line in message.splitlines() if words.lower() in line.lower()]
        for where, line in rows:
            print(f"    {'the moment' if where == len(messages) - 2 else 'before it'}: {line[:300]}")
        if not rows:
            print("    not told")


def test():
    tell([(0, ["page", 'At ten:\n  - 9 s ago, they said to you: "You look heavier today"', 'A new moment.\n  - your voice answered: "You look heavier today"'], "listening: not for me\nactions: none"), (1, ["page", "x"], "")], "heavier today")
    print("ok")


if __name__ == "__main__":
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--at")
    given.add_argument("--words")
    given.add_argument("--seconds", type=int, default=30)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
    else:
        middle = datetime.datetime.strptime(given.at, "%Y-%m-%d %H:%M:%S").replace(tzinfo=with_me.ZONE).timestamp() * 1000
        tell(steps(given.record, middle - given.seconds * 1000, middle + given.seconds * 1000), given.words)
