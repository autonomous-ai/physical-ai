#!/usr/bin/env python3
"""A thought's first letter comes 1.8 s after it is asked, with one or two pictures as well (prints 4003 and 4004), so that within 2 s it is never whole. On what do those 1.8 s hang: how much is sent up the line, how long the text is, how full the hour?

    before_the_first_word.py RECORD --from "2026-12-29 19:35" --to "2026-12-30 03:12"
    before_the_first_word.py --test

From the lamp's own record; no model, no word printed. Whole answers of our Qwen's, each once, of thoughts begun by the clock or by something that happened, whose pictures were kept count of (`pictures_kb`, as sent).
**Held side by side within five minutes and with the same cause,** each used once, thirty pairs at least: one that is in the upper third by a measure, and one in its lower third.
- *kilobytes of pictures*, once for all and once with one or two pictures alone, where it is the size and not the number
- *letters of text sent*, the opening and its history with it
- *how long before it the last one was asked*: whether the service still has the opening at hand
**Read, set before the run:** a measure counts where the middle of its pairs is 0.3 s and more. Two that count together may be one, as more pictures are more kilobytes and a longer text: then it is a pointer to both, and only a trial with the one changed parts them. None: it's the way, the queue or the reading of what is always the same, and the hours beside each other say how much the queue has.
What a Mac with a cable had for the same on 29 December: 1.0 s before the first word (the PM)."""
import collections
import datetime
import json
import pathlib
import random
import sys
import tempfile

import what_it_sees as sees
from how_quick import NEAR, middle
from what_it_sees import with_me

MEASURES = ("kilobytes of pictures", "kilobytes, one or two pictures", "letters of text sent", "seconds since the last was asked")


def asks(record, since, until):
    parts, asked, came = {}, {}, {}
    for row in with_me.rows(record):
        facts, name = row.get("facts") or {}, row.get("id")
        if row.get("what") == "part":
            parts[row["is"]] = len(row.get("text") or "")
        elif row.get("by") != "stream" or facts.get("round", 1) != 1 or not name:
            continue
        elif row.get("what") == "asked" and facts.get("cause") in ("clock", "change") and "qwen" in str(facts.get("model") or "").lower():
            asked.setdefault(name, (row["at_ms"], facts, with_me.of(row, "words", "messages") or []))
        elif row.get("what") == "answered" and facts.get("ended") == "whole" and facts.get("first_ms") is not None:
            came.setdefault(name, facts["first_ms"])
    out, last = [], None
    size = lambda content: parts.get(content.get("part"), 0) if isinstance(content, dict) else len(content or "") if isinstance(content, str) else sum(map(size, content or []))  # noqa: E731
    for name, (at, facts, messages) in sorted(asked.items(), key=lambda one: one[1][0]):
        gap, last = (at - last) / 1_000 if last is not None else None, at
        pictures, kb = facts.get("pictures"), facts.get("pictures_kb")
        if name in came and since <= at < until and kb is not None and isinstance(pictures, list) and pictures:
            out.append({"at": at, "cause": facts["cause"], "first": came[name], MEASURES[0]: kb, MEASURES[1]: kb if len(pictures) <= 2 else None, MEASURES[2]: sum(size(one.get("content")) for one in messages), MEASURES[3]: gap})
    return out


def pairs(found, measure):
    """(how much the lower and the upper third have in the middle, how much later the upper one's first word is, pair by pair)"""
    its = [one for one in found if one[measure] is not None]
    if len(its) < 90:
        return None, None, []
    by = sorted(one[measure] for one in its)
    low, high = by[len(by) // 3], by[2 * len(by) // 3]
    if high <= low:
        return None, None, []
    lower, upper = [one for one in its if one[measure] <= low], [one for one in its if one[measure] >= high]
    out, free = [], list(lower)
    for one in upper:
        beside = next((other for other in free if abs(other["at"] - one["at"]) <= NEAR and other["cause"] == one["cause"]), None)
        if beside:
            free.remove(beside)
            out.append(one["first"] - beside["first"])
    return middle([one[measure] for one in lower]), middle([one[measure] for one in upper]), out


def tell(found):
    print(f"{len(found)} thoughts, the first letter after {middle([one['first'] for one in found])} ms in the middle, one in ten within {middle([one['first'] for one in found], 0.1)}\n")
    print("| measure | the lower third has | the upper third has | pairs | first letter later by, ms | |\n|---|---:|---:|---:|---:|---|")
    said = {}
    for measure in MEASURES:
        low, high, some = pairs(found, measure)
        said[measure] = None if len(some) < 30 else middle(some) >= 300
        show = lambda value: "-" if value is None else f"{value:.0f}"  # noqa: E731
        print(f"| {measure} | {show(low)} | {show(high)} | {len(some)} | {show(middle(some))} | {'too few' if said[measure] is None else '**counts**' if said[measure] else 'no'} |")
    hours = collections.defaultdict(list)
    for one in found:
        hours[datetime.datetime.fromtimestamp(one["at"] / 1_000, with_me.ZONE).strftime("%d., %H:00")].append(one["first"])
    print("\n| hour | thoughts | first letter, ms | one in ten within |\n|---|---:|---:|---:|\n" + "\n".join(f"| {hour} | {len(some)} | {middle(some)} | {middle(some, 0.1)} |" for hour, some in sorted(hours.items())))
    counts = [measure for measure, so in said.items() if so]
    print("\n- **" + (", ".join(counts) if counts else "none of these: the way, the queue, or the reading of what is always the same") + "**")
    return said


def test():
    def day(by, slope, n=600, slow=0):
        """Four thoughts a minute; `by` is what the time hangs on."""
        out, dice = [], random.Random(5)
        for k in range(n):
            kb = dice.randrange(40, 341, 60)
            one = {"at": k * 15_000, "cause": "clock", MEASURES[0]: kb, MEASURES[1]: kb if dice.random() < 0.5 else None, MEASURES[2]: dice.randrange(20_000, 25_000), MEASURES[3]: dice.uniform(2, 9)}
            out.append({**one, "first": round(1_000 + slope * (one[by] or 0) + (slow if k > n // 2 else 0))})
        return out
    assert tell(day(MEASURES[0], 3)) == {MEASURES[0]: True, MEASURES[1]: True, MEASURES[2]: False, MEASURES[3]: False}
    assert tell(day(MEASURES[2], 0.2))[MEASURES[2]] is True and tell(day(MEASURES[3], 150))[MEASURES[3]] is True
    assert not any(tell(day(MEASURES[0], 0, slow=900)).values()), "a slow hour is none of them"
    assert set(tell(day(MEASURES[0], 3, n=60)).values()) == {None}
    rows = [{"what": "part", "is": "p", "text": "x" * 100}]
    for n in range(3):
        base = {"by": "stream", "id": f"s{n}", "at_ms": 1_000 * n}
        rows += [{**base, "what": "asked", "facts": {"round": 1, "cause": "clock", "model": "qwen", "pictures": [1] * (n + 1), "pictures_kb": 10 * n}, "words": {"messages": [{"role": "system", "content": {"part": "p"}}, {"role": "user", "content": "abc"}]}}, {**base, "what": "answered", "facts": {"round": 1, "ended": "whole", "first_ms": 900}, "words": {"text": "y"}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        got = asks(folder, 1_000, 10_000)
    assert [(one[MEASURES[0]], one[MEASURES[1]], one[MEASURES[2]], one[MEASURES[3]]) for one in got] == [(10, 10, 103, 1.0), (20, None, 103, 1.0)], got
    print("ok")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        tell(asks(sys.argv[1], sees.clock("--from", "2026-01-01 00:00"), sees.clock("--to", "2099-01-01 00:00")))
