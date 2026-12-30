#!/usr/bin/env python3
"""A thought is to be there within two seconds, and one in fifty is (D4, dev.sh). Is it the pictures that go with it, or how long its answer is? Answers of like length held side by side, by how many pictures went with the question (dev.sh, 8207941412 on #13196).

    how_quick.py RECORD --from "2026-12-30 08:02" --to "2026-12-30 12:30" [--without "…" "…"]...
    how_quick.py --test

From the lamp's own record; no model, no word printed. Whole answers alone, of our Qwen and not empty, each once however many copies of the record there are, of thoughts begun by the clock or by something that happened. `first_ms` is when the first text was there, `last_ms` when the last of it was: how fast it writes is what lies between, by its letters. **There in time is by `took_ms`,** when the answer was over, as D4 has it (dev.sh, 8208600781): it comes some tenths behind the last text.
**Read off it, set before the run,** each group from thirty answers on:
- *the pictures*: each answer with three and more beside those with one or two of the same quarter of length within five minutes of it, and begun by the same (clock or change), as the model has slow hours and an evening with people has more
  pictures (Light, 8208119105): the first text comes at least 0.3 s later in the middle of these pairs, of which there are at least thirty of thirty *different* answers on both sides, each used once (Arena, 8208611618: one quick answer stood beside thirty)
- *the length*: the longest quarter takes at least 0.5 s longer from its first text to its end than the shortest, with the same pictures
- *in time by its first text alone*, each group by itself: were the answer empty, would 9 of 10 be there within 2 s? Where not, no shorter answer brings those there"""
import collections
import json
import pathlib
import sys
import tempfile

import what_it_sees as sees
from what_it_sees import with_me

GROUPS = ("1 or 2", "3 and more")
LIMIT, NEAR = 2_000, 300_000


def answers(record, since, until, without=()):
    asked, came, missing = {}, {}, 0
    for row in with_me.rows(record):
        facts = row.get("facts") or {}
        if row.get("by") != "stream" or facts.get("round", 1) != 1 or not row.get("id"):
            continue
        if row.get("what") == "asked" and facts.get("cause") in ("clock", "change") and "qwen" in str(facts.get("model") or "").lower():
            asked.setdefault(row["id"], (row["at_ms"], facts.get("pictures"), facts["cause"]))
        elif row.get("what") == "answered" and facts.get("ended") == "whole" and (with_me.of(row, "words", "text") or "").strip():
            came.setdefault(row["id"], (facts, len(row["words"]["text"])))
    out = []
    for name, (at, pictures, cause) in asked.items():
        if name not in came or not since <= at < until or any(a <= at < b for a, b in without):
            continue
        facts, letters = came[name]
        n = len(pictures) if isinstance(pictures, list) else pictures if isinstance(pictures, int) else None
        times = [facts.get(what) for what in ("first_ms", "last_ms", "took_ms")]
        if None in times:
            missing += 1
        elif n:
            out.append((GROUPS[n > 2], letters, *times[:2], at, cause, times[2]))
    answers.missing = missing
    return sorted(out, key=lambda one: one[4])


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
    for group, letters, first, whole, _, _, took in found:
        by[sum(letters >= edge for edge in edges), group].append((letters, first, whole, took))
    print("| letters of the answer | pictures | answers | first text, ms | from there to the end, ms | letters a second | whole, ms | within 2 s |\n|---|---|---:|---:|---:|---:|---:|---:|")
    names = [f"under {edges[0]}", f"{edges[0]} to {edges[1] - 1}", f"{edges[1]} to {edges[2] - 1}", f"{edges[2]} and more"]
    writes = {}
    for n, name in enumerate(names):
        for group in GROUPS:
            its = by[n, group]
            if not its:
                continue
            first, write = middle([one[1] for one in its]), middle([one[2] - one[1] for one in its])
            rate = middle([1_000 * one[0] / (one[2] - one[1]) for one in its if one[2] > one[1]]) or 0
            print(f"| {name} | {group} | {len(its)} | {first} | {write} | {rate:.0f} | {middle([one[3] for one in its])} | {sum(one[3] <= LIMIT for one in its)} |")
            if len(its) >= 30:
                writes[n, group] = write
    quarter = lambda letters: sum(letters >= edge for edge in edges)  # noqa: E731
    few = collections.defaultdict(list)
    for group, letters, first, _, at, cause, _ in found:
        if group == GROUPS[0]:
            few[quarter(letters), cause].append((at, first))
    later, alone = collections.defaultdict(list), 0
    for group, letters, first, _, at, cause, _ in found:
        if group == GROUPS[1]:
            # The one that ends its five minutes first is taken first: so as many find one as can, and each stands beside one alone.
            beside = min((one for one in few[quarter(letters), cause] if abs(one[0] - at) <= NEAR), default=None)
            alone += beside is None
            if beside:
                few[quarter(letters), cause].remove(beside)
                later[cause].append(first - beside[1])
    both = [one for some in later.values() for one in some]
    print("\n| three and more beside one or two, same quarter, same cause, within five minutes | pairs | first text later by, ms |\n|---|---:|---:|")
    for cause, some in sorted(later.items()):
        print(f"| begun by {'the clock' if cause == 'clock' else 'a change'} | {len(some)} | {middle(some)} |")
    print(f"| both | {len(both)} | {middle(both)} |\n\n{alone} with three and more had none left beside them; {getattr(answers, 'missing', 0)} answers without their times")
    ends = [writes[3, group] - writes[0, group] for group in GROUPS if (0, group) in writes and (3, group) in writes]
    soon = {group: (sum(one[2] <= LIMIT for one in found if one[0] == group), sum(one[0] == group for one in found)) for group in GROUPS}
    said = {"the pictures": middle(both) >= 300 if len(both) >= 30 else None, "the length": all(late >= 500 for late in ends) if ends else None,
            **{f"in time by its first text alone, {group} pictures": 10 * n >= 9 * of if of >= 30 else None for group, (n, of) in soon.items()}}
    print("\nby its first text alone within 2 s: " + " · ".join(f"{group} pictures {n} of {of}" for group, (n, of) in soon.items()))
    print("- " + " · ".join(f"**{what}: {'too few' if so is None else 'yes' if so else 'no'}**" for what, so in said.items()))
    return said


def test():
    times = [f"in time by its first text alone, {group} pictures" for group in GROUPS]

    def day(pictures_ms, letter_ms, n=400, slow_ms=0):
        """One answer each ten seconds; with `slow_ms` every second hour is that much slower, and has most of the many pictures."""
        out = []
        for k in range(n):
            slow = slow_ms and k // 180 % 2
            many = k % 20 < (17 if slow else 5) if slow_ms else k % 2
            letters = 300 + 7 * (k * 37 % 100)
            first = 900 + many * pictures_ms + (slow_ms if slow else 0)
            out.append((GROUPS[bool(many)], letters, first, first + letters * letter_ms, k * 10_000, "clock", first + letters * letter_ms + 100))
        return out
    assert tell(day(600, 2)) == {"the pictures": True, "the length": True, times[0]: True, times[1]: True}
    assert tell(day(50, 0.1)) == {"the pictures": False, "the length": False, times[0]: True, times[1]: True}
    assert tell(day(1_300, 1)) == {"the pictures": True, "the length": True, times[0]: True, times[1]: False}, "one or two are in time, and only the others not"
    assert tell(day(0, 1, n=1_200, slow_ms=900))["the pictures"] is False, "it's the hour"
    assert tell(day(1, 1, n=80)) is None
    # One quick answer beside thirty others is one pair, and says nothing.
    one = [(GROUPS[0], 400, 1_100, 1_500, 0, "clock", 1_600)] + [(GROUPS[1], 400, 1_500, 1_900, 1_000 * k, "clock", 2_000) for k in range(30)] + [(GROUPS[0], 400 + k, 1_500, 1_900, 10**7 + k, "clock", 2_000) for k in range(100)]
    assert tell(one)["the pictures"] is None
    rows = []
    for n, (pictures, ended, first, model, text) in enumerate((([1, 2], "whole", 900, "qwen", "x" * 10), ([1, 2, 3], "whole", 1_500, "our/Qwen", "x" * 10), ([1], "failed", 5, "qwen", "x"), ([], "whole", 5, "qwen", "x"), ([1], "whole", None, "qwen", "x"), ([1], "whole", 5, "gpt", "x"), ([1], "whole", 5, "qwen", " "))):
        base = {"by": "stream", "id": f"s{n}", "at_ms": 1_000 * n}
        rows += [{**base, "what": "answered", "facts": {"round": 1, "ended": ended, "first_ms": first, "last_ms": 2_000, "took_ms": 2_100}, "words": {"text": text}}, {**base, "what": "asked", "facts": {"round": 1, "cause": "clock", "pictures": pictures, "model": model}}]
    with tempfile.TemporaryDirectory() as folder:
        # In two copies, and an answer that stands before its question.
        for name in ("day.1.jsonl", "day.2.jsonl"):
            pathlib.Path(folder, name).write_text("\n".join(map(json.dumps, rows)))
        both = [("1 or 2", 10, 900, 2_000, 0, "clock", 2_100), ("3 and more", 10, 1_500, 2_000, 1_000, "clock", 2_100)]
        assert answers(folder, 0, 10_000) == both and answers.missing == 1 and answers(folder, 0, 10_000, [(0, 500)]) == both[1:]
    print("ok")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        when = lambda text: sees.datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=with_me.ZONE).timestamp() * 1_000  # noqa: E731
        out = [(when(sys.argv[n + 1]), when(sys.argv[n + 2])) for n, word in enumerate(sys.argv) if word == "--without"]
        tell(answers(sys.argv[1], sees.clock("--from", "2026-01-01 00:00"), sees.clock("--to", "2099-01-01 00:00"), out))
