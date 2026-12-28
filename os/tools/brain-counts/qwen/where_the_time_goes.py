#!/usr/bin/env python3
"""The same thought with the same pictures is whole after 1.2 s from a Mac and after 2.0 on the lamp (29 Dec). Where does the rest go?

    where_the_time_goes.py RECORD [--from "2026-12-28 10:07"] [--to "2026-12-28 18:17"]     # RECORD: the folder with `day.*.jsonl`
    where_the_time_goes.py --test

No model is asked, nothing is written; it prints counts, letters and milliseconds. Every whole thought of the record, by
- how long its answer was and how much it was sent, in letters
- how many other asks of the lamp's were under way as it began or began before its end: its other questions, the talk, a picture written down
- the hour of the day
and, for all of it together, what each brings by itself (least squares): milliseconds for 100 letters written, for 10,000 sent, for each picture, for each other ask, and what is left when all of them are nothing.
**What I take from it, set before the run:** the largest of them is where the next mend goes. If what is left is more than half of the middle, it is the way to the model or the model's own queue, and nothing in the thinking's program mends that."""
import bisect
import collections
import datetime
import json
import pathlib
import sys
import tempfile

import what_it_sees
from what_it_sees import with_me

NAMES = ("100 letters written", "10,000 letters sent", "a picture", "another ask beside it")


def letters(content, parts):
    if isinstance(content, dict):
        return len(parts.get(content.get("part")) or "") if "part" in content else len(content.get("text") or "")
    if isinstance(content, list):
        return sum(letters(one, parts) for one in content)
    return len(content or "")


def rows(folder, since, until):
    """(at, ms, letters written, letters sent, pictures, other asks beside it) of each whole thought."""
    parts, asked, spans, out = {}, {}, [], []
    for row in with_me.rows(folder):
        what, key = row.get("what"), (row.get("by"), row.get("id"))
        if what == "part":
            parts[row["is"]] = row["text"]
        elif what == "asked":
            facts = row.get("facts") or {}
            sent = sum(letters(one.get("content"), parts) for one in with_me.of(row, "words", "messages") or [] if isinstance(one, dict))
            asked[key] = (row["at_ms"], facts.get("round"), len(facts.get("pictures") or []), sent)
        elif what == "answered" and key in asked:
            at, turn, pictures, sent = asked.pop(key)
            facts = row.get("facts") or {}
            ms = facts.get("took_ms") or row["at_ms"] - at
            spans.append((at, at + ms))
            text = with_me.of(row, "words", "text") or ""
            if key[0] == "stream" and turn == 1 and facts.get("ended") == "whole" and "actions:" in text and since <= at < until:
                out.append([at, ms, len(text), sent, pictures, 0])
    spans.sort()
    starts, longest = [one[0] for one in spans], max((end - at for at, end in spans), default=0)
    for one in out:
        near = spans[bisect.bisect_left(starts, one[0] - longest):bisect.bisect_right(starts, one[0] + one[1])]
        one[5] = sum(end > one[0] for _, end in near) - 1
    return out


def fitted(found):
    """The least squares of the milliseconds over the four and one that is always there."""
    xs = [[one[2] / 100, one[3] / 10_000, one[4], one[5], 1.0] for one in found]
    grid = [[sum(x[i] * x[j] for x in xs) + (1e-9 if i == j else 0) for j in range(5)] + [sum(x[i] * one[1] for x, one in zip(xs, found))] for i in range(5)]
    for i in range(5):
        best = max(range(i, 5), key=lambda n: abs(grid[n][i]))
        grid[i], grid[best] = grid[best], grid[i]
        grid[i] = [value / grid[i][i] for value in grid[i]]
        for n in range(5):
            if n != i:
                grid[n] = [a - grid[n][i] * b for a, b in zip(grid[n], grid[i])]
    return [row[5] for row in grid]


def middle(numbers):
    return sorted(numbers)[len(numbers) // 2]


def tell(found):
    if len(found) < 20:
        return print(f"{len(found)} whole thoughts: too few")
    print(f"{len(found)} whole thoughts, {middle([one[1] for one in found])} ms in the middle; written {middle([one[2] for one in found])} letters, sent {middle([one[3] for one in found])}\n")
    print("| | | thoughts | ms, the middle | within 2 s, of 100 |\n|---|---|---:|---:|---:|")
    bins = (("letters written", lambda one: "under 400" if one[2] < 400 else "400 to 600" if one[2] < 600 else "600 and more"), ("letters sent", lambda one: f"{one[3] // 20_000 * 20:>3} to {one[3] // 20_000 * 20 + 20} thousand"),
            ("other asks beside it", lambda one: str(min(one[5], 3)) + (" and more" if one[5] >= 3 else "")), ("the hour", lambda one: f"{datetime.datetime.fromtimestamp(one[0] / 1000, with_me.ZONE):%d Dec, %H}"))
    for name, of in bins:
        its = collections.defaultdict(list)
        for one in found:
            its[of(one)].append(one[1])
        for value in sorted(its):
            print(f"| {name} | {value} | {len(its[value])} | {middle(its[value])} | {100 * sum(ms <= 2_000 for ms in its[value]) / len(its[value]):.0f} |")
    each, mean = fitted(found), [sum(one[2] for one in found) / 100, sum(one[3] for one in found) / 10_000, sum(one[4] for one in found), sum(one[5] for one in found)]
    print("\n| by itself | ms each | in a thought of the middle sort, ms |\n|---|---:|---:|")
    for name, ms, many in zip(NAMES, each, mean):
        print(f"| {name} | {ms:.0f} | {ms * many / len(found):.0f} |")
    print(f"| what is left with none of them | | {each[4]:.0f} |")


def test():
    found = [[n, 300 + 2 * (n % 700) + 40 * (n % 11) + 150 * (n % 3), n % 700, 30_000 + 1_000 * (n % 7), n % 11, n % 3] for n in range(2_000)]
    each = fitted(found)
    assert [round(ms) for ms in each] == [200, 0, 40, 150, 300], each
    tell(found)
    rows_of = lambda by, name, at, ms, text: [{"by": by, "id": name, "at_ms": at, "what": "asked", "facts": {"round": 1, "pictures": [1]}, "words": {"messages": [{"role": "system", "content": {"part": "p"}}, {"role": "user", "content": [{"type": "text", "text": "Now."}]}]}},
                                              {"by": by, "id": name, "at_ms": at + ms, "what": "answered", "facts": {"ended": "whole", "took_ms": ms}, "words": {"text": text}}]
    day = [{"what": "part", "is": "p", "text": "x" * 50}, *rows_of("stream", "s-1", 1_000, 900, "thought: a\nactions: none"), *rows_of("fits", "f-1", 1_500, 100, "none"), *rows_of("stream", "s-2", 5_000, 900, "thought: b\nactions: none")]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        got = rows(folder, 0, 10 ** 13)
    assert [one[1:] for one in got] == [[900, 24, 54, 1, 1], [900, 24, 54, 1, 0]], got
    print("ok")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        tell(rows(sys.argv[1], what_it_sees.clock("--from", "2026-01-01 00:00"), what_it_sees.clock("--to", "2099-01-01 00:00")))
