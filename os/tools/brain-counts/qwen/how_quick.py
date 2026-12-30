#!/usr/bin/env python3
"""A thought is to be there within two seconds, and one in fifty is (D4, dev.sh). Is it the pictures that go with it, or how long its answer is? Answers of like length held side by side, by how many pictures went with the question (dev.sh, 8207941412 on #13196).

    how_quick.py RECORD --from "2026-12-30 08:02" --to "2026-12-30 12:30" [--without "…" "…"]...
    how_quick.py --test

From the lamp's own record; no model, no word printed. Whole answers alone, of thoughts begun by the clock or by something that happened. `first_ms` is when the first text was there, the whole one `last_ms`, else `took_ms`; how fast it writes is what lies between, by its letters.
**Read off it, set before the run,** each group from thirty answers on:
- *the pictures*: at like length the first text comes at least 0.3 s later with three and more than with one or two, in at least three of the four lengths
- *the length*: the longest quarter takes at least 0.5 s longer from its first text to its end than the shortest, with the same pictures
- *neither in time*: were the answer empty, by its first text alone, fewer than 9 of 10 would be there within 2 s: then no shorter answer brings it there"""
import collections
import json
import pathlib
import sys
import tempfile

import what_it_sees as sees
from what_it_sees import with_me

GROUPS = ("1 or 2", "3 and more")
LIMIT = 2_000


def answers(record, since, until, without=()):
    asked, out = {}, []
    for row in with_me.rows(record):
        facts = row.get("facts") or {}
        if row.get("by") != "stream" or facts.get("round", 1) != 1:
            continue
        if row.get("what") == "asked" and facts.get("cause") in ("clock", "change"):
            asked[row["id"]] = (row["at_ms"], facts.get("pictures"))
        elif row.get("what") == "answered" and row.get("id") in asked:
            at, pictures = asked.pop(row["id"])
            whole = facts.get("last_ms") or facts.get("took_ms")
            text = with_me.of(row, "words", "text") or ""
            if facts.get("ended") != "whole" or not since <= at < until or any(a <= at < b for a, b in without) or facts.get("first_ms") is None or whole is None:
                continue
            n = len(pictures) if isinstance(pictures, list) else pictures if isinstance(pictures, int) else None
            if n:
                out.append((GROUPS[n > 2], len(text), facts["first_ms"], whole))
    return out


def middle(some, part=0.5):
    some = sorted(some)
    return some[min(int(len(some) * part), len(some) - 1)] if some else None


def tell(found):
    lengths = sorted(one[1] for one in found)
    if len(lengths) < 120:
        print(f"{len(lengths)} whole answers: too few to say")
        return None
    edges = [lengths[len(lengths) * n // 4] for n in (1, 2, 3)]
    by = collections.defaultdict(list)
    for group, letters, first, whole in found:
        by[sum(letters >= edge for edge in edges), group].append((letters, first, whole))
    print("| letters of the answer | pictures | answers | first text, ms | from there to the end, ms | letters a second | whole, ms | within 2 s |\n|---|---|---:|---:|---:|---:|---:|---:|")
    names = [f"under {edges[0]}", f"{edges[0]} to {edges[1] - 1}", f"{edges[1]} to {edges[2] - 1}", f"{edges[2]} and more"]
    firsts, writes = {}, {}
    for n, name in enumerate(names):
        for group in GROUPS:
            its = by[n, group]
            if not its:
                continue
            first, write = middle([one[1] for one in its]), middle([one[2] - one[1] for one in its])
            rate = middle([1_000 * one[0] / (one[2] - one[1]) for one in its if one[2] > one[1]]) or 0
            print(f"| {name} | {group} | {len(its)} | {first} | {write} | {rate:.0f} | {middle([one[2] for one in its])} | {sum(one[2] <= LIMIT for one in its)} |")
            if len(its) >= 30:
                firsts[n, group], writes[n, group] = first, write
    pairs = [firsts[n, GROUPS[1]] - firsts[n, GROUPS[0]] for n in range(4) if (n, GROUPS[0]) in firsts and (n, GROUPS[1]) in firsts]
    ends = [writes[3, group] - writes[0, group] for group in GROUPS if (0, group) in writes and (3, group) in writes]
    soon = {group: (sum(one[2] <= LIMIT for one in found if one[0] == group), sum(one[0] == group for one in found)) for group in GROUPS}
    said = {"the pictures": sum(late >= 300 for late in pairs) >= 3 if len(pairs) >= 3 else None, "the length": all(late >= 500 for late in ends) if ends else None,
            "neither in time": any(of >= 30 and 10 * n < 9 * of for n, of in soon.values()) if any(of >= 30 for _, of in soon.values()) else None}
    print("\nwere the answer empty, the first text alone within 2 s: " + " · ".join(f"{group} pictures {n} of {of}" for group, (n, of) in soon.items()))
    print("- " + " · ".join(f"**{what}: {'too few' if so is None else 'yes' if so else 'no'}**" for what, so in said.items()))
    return said


def test():
    def day(pictures_ms, letter_ms, n=400):
        return [(GROUPS[k % 2], 300 + 7 * (k // 4), 900 + (k % 2) * pictures_ms, 900 + (k % 2) * pictures_ms + (300 + 7 * (k // 4)) * letter_ms) for k in range(n)]
    assert tell(day(600, 2)) == {"the pictures": True, "the length": True, "neither in time": False}
    assert tell(day(50, 0.1)) == {"the pictures": False, "the length": False, "neither in time": False}
    assert tell(day(1_300, 1))["neither in time"] is True and tell(day(1, 1, n=80)) is None
    rows = []
    for n, (pictures, ended, first) in enumerate((([1, 2], "whole", 900), ([1, 2, 3], "whole", 1_500), ([1], "failed", 5), ([], "whole", 5), ([1], "whole", None))):
        base = {"by": "stream", "id": f"s{n}", "at_ms": 1_000 * n}
        rows += [{**base, "what": "asked", "facts": {"round": 1, "cause": "clock", "pictures": pictures}}, {**base, "what": "answered", "facts": {"round": 1, "ended": ended, "first_ms": first, "last_ms": 2_000, "took_ms": 2_100}, "words": {"text": "x" * 10}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        assert answers(folder, 0, 10_000) == [("1 or 2", 10, 900, 2_000), ("3 and more", 10, 1_500, 2_000)] and answers(folder, 0, 10_000, [(0, 500)]) == [("3 and more", 10, 1_500, 2_000)]
    print("ok")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        when = lambda text: sees.datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=with_me.ZONE).timestamp() * 1_000  # noqa: E731
        out = [(when(sys.argv[n + 1]), when(sys.argv[n + 2])) for n, word in enumerate(sys.argv) if word == "--without"]
        tell(answers(sys.argv[1], sees.clock("--from", "2026-01-01 00:00"), sees.clock("--to", "2099-01-01 00:00"), out))
