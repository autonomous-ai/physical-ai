#!/usr/bin/env python3
"""When did the lamp's own looks write that somebody came? For `pai-thought replay --found`: with it and `--near all` the replay says what it costs at the most that whoever sits down at its desk begins a thought in a busy room too
(8244036112 (2) a on #13331): each "came" counts as one who sat down, as those looks weren't asked who was near.

    python3 -B who_came_by_the_look.py FOLDER --day YYYY-MM-DD --from HH:MM --to HH:MM > came.txt
    python3 -B who_came_by_the_look.py --test

FOLDER: the thinking's `day.*.jsonl`, plain or packed. **One line for each: the look's own time in ms and "who came", never a word of what it saw.** The number of looks and of those goes to stderr.
Then twice, on the same lists: `replay HOUR --waits … --looks … --found all.txt` and the same with `--near all`, where `all.txt` is `found.txt` and `came.txt` in one."""
import argparse
import datetime
import json
import os
import pathlib
import re
import sys
import tempfile

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "with-me"))
import with_me  # noqa: E402

CAME = re.compile(r"^\W*who\W*?:\W*came\b", re.I | re.M)


def came(folder, since, until):
    """([ms of each look that wrote it], how many looks there were)"""
    asked, looks = {}, {}
    for row in with_me.rows(folder):
        name, at = str(row.get("id")), row.get("at_ms")
        if not name.endswith("-look") or not isinstance(at, (int, float)):
            continue
        if row.get("what") == "asked":
            asked.setdefault(name, at)
        elif row.get("what") == "answered" and (row.get("facts") or {}).get("ended") == "whole":
            looks.setdefault(name, (asked.get(name, at), with_me.of(row, "words", "text") or ""))
    within = [one for one in looks.values() if since <= one[0] < until]
    return sorted(int(at) for at, text in within if CAME.search(text)), len(within)


def test():
    def row(what, name, at, text=None):
        return {"id": name, "at_ms": at, "what": what, "facts": {"round": 1} if what == "asked" else {"ended": "whole"}, **({"words": {"text": text}} if text else {})}
    rows = []
    for n, text in enumerate(("changed: yes\nwho: came, a man\nseen: x", "changed: yes\nwho: left, a man", "changed: no", "**who:** Came, two of them", "seen: they came back\nwho: no")):
        rows += [row("asked", f"t-{n}-look", 1000 * n), row("answered", f"t-{n}-look", 1000 * n + 700, text)]
    rows += [row("asked", "t-9", 100), row("answered", "t-9", 900, "who: came"), row("answered", "t-8-look", 99000, "who: came")]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        assert came(folder, 0, 50000) == ([0, 3000], 5), came(folder, 0, 50000)
        assert came(folder, 500, 3000) == ([], 2)
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("folder", nargs="?")
    given.add_argument("--day")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=with_me.ZONE).timestamp() * 1000  # noqa: E731
    times, looks = came(given.folder, ms(given.begin), ms(given.to))
    print("".join(f"{at} who came\n" for at in times), end="")
    print(f"{looks} looks, {len(times)} of them with somebody who came", file=sys.stderr)


if __name__ == "__main__":
    main()
