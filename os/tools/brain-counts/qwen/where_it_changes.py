#!/usr/bin/env python3
"""How much of a thought's text did the service have already, and where does the rest begin? A page is read quickly only as far as it begins like one asked shortly before; one letter other in its first lines, and all behind it is read anew.

    where_it_changes.py RECORD --from "2026-12-29 19:35" --to "2026-12-30 03:12"
    where_it_changes.py --test

From the lamp's own record; no model, no word printed. Thoughts begun by the clock or by something that happened, on our Qwen. Each page is held, message by message, against the one asked before it, and against every one of the five minutes before (a service may keep several, and takes the one that fits longest).
The newest message is left out: it's new each time. The one before it was sent with its pictures and stands without them later, so a service has it only where no picture was with it; it's counted as had, which is the best case for a look of its own beside the thought (way C).
**Read, set before the run:** way C can be quick only where the service can have the text. *Had*: at least nine tenths of the letters, the newest message aside.
- 9 of 10 thoughts had theirs, by the last five minutes: the lamp's page is fit for it as it is
- fewer: it isn't yet, and the table says in which message the difference lies, the opening or the history: that's for `pai-thought` to mend, before way C is worth its seconds"""
import collections, json, pathlib, sys, tempfile  # noqa: E401

import what_it_sees as sees
from what_it_sees import with_me

LATELY, HAD = 300_000, 0.9


def pages(record, since, until):
    parts, asked = {}, {}
    for row in with_me.rows(record):
        facts, name = row.get("facts") or {}, row.get("id")
        if row.get("what") == "part":
            parts[row["is"]] = row.get("text") or ""
        elif row.get("by") == "stream" and row.get("what") == "asked" and facts.get("round", 1) == 1 and name and "qwen" in str(facts.get("model") or "").lower() and facts.get("cause") in ("clock", "change"):
            asked.setdefault(name, (row["at_ms"], with_me.of(row, "words", "messages") or []))

    def text(content):
        if isinstance(content, dict):
            return parts[content["part"]] if "part" in content else content.get("text") or ""
        return content or "" if isinstance(content, str) or not content else "\n".join(map(text, content))
    out, missing = [], 0
    for at, messages in sorted(asked.values(), key=lambda one: one[0]):
        if not since - LATELY <= at < until:
            continue
        try:
            out.append((at, [text(one.get("content")) for one in messages]))
        except KeyError:
            missing += 1
    return out, missing


def same(page, other):
    """(letters of `page`, but for its newest message, that `other` begins with, the number of the first message that differs)"""
    had = 0
    for n, one in enumerate(page[:-1]):
        if n >= len(other) or other[n] != one:
            if n < len(other):
                had += next((k for k, (a, b) in enumerate(zip(one, other[n])) if a != b), min(len(one), len(other[n])))
            return had, n
        had += len(one)
    return had, None


def tell(found, since, missing=0):
    counted, before = [], []
    for at, page in found:
        before = [one for one in before if at - one[0] <= LATELY]
        size = sum(map(len, page[:-1]))
        if at >= since and before and size:
            last, best = same(page, before[-1][1]), max((same(page, one[1]) for one in before), key=lambda one: one[0])
            counted.append((last[0] / size, last[1], best[0] / size, best[1], size, len(page[0])))
        before.append((at, page))
    if len(counted) < 100:
        print(f"{len(counted)} thoughts with one before them: too few to say")
        return None
    sizes = sorted(one[4] for one in counted)
    print(f"{len(counted)} thoughts, {sizes[len(sizes) // 2]} letters in the middle but for the newest message, {sorted(one[5] for one in counted)[len(counted) // 2]} of them the opening; {missing} left out, as a part of theirs is missing\n")
    print("| of its text the service can have had | by the thought before | by any of five minutes |\n|---|---:|---:|")
    steps = ((HAD, 2, "nine tenths and more"), (0.5, HAD, "half to nine tenths"), (0.1, 0.5, "a tenth to half"), (-1, 0.1, "less than a tenth"))
    for low, high, name in steps:
        print(f"| {name} | {sum(low <= one[0] < high for one in counted)} | {sum(low <= one[2] < high for one in counted)} |")
    print("\n| of those with less than nine tenths, the first difference lies in | by the thought before | by any of five minutes |\n|---|---:|---:|")
    where = lambda n: "nowhere: the other was shorter" if n is None else "the opening" if n == 0 else "the message right behind it" if n == 1 else "the history"  # noqa: E731
    both = [collections.Counter(where(one[k + 1]) for one in counted if one[k] < HAD) for k in (0, 2)]
    for name in sorted(set(both[0]) | set(both[1])):
        print(f"| {name} | {both[0][name]} | {both[1][name]} |")
    share = sum(one[2] >= HAD for one in counted) / len(counted)
    print(f"\n- **had by the last five minutes: {100 * share:.0f} of 100 thoughts, bar 90: {'held' if share >= 0.9 else 'missed'}**")
    return round(share, 2), both


def test():
    openings = ["You are a lamp. " * 900 + way for way in (" Think.", " Think, and do.")]

    def day(opening, n=300, cut=0):
        out, history = [], []
        for k in range(n):
            if cut and k % cut == 0:
                history = [f"The day so far, by {k}. " + "x" * 9_000]
            out.append((k * 4_000, [opening(k), *history, f"now {k}"]))
            history = [*history, f"now {k}", f"thought {k} " + "y" * 300][-60:] if not cut else [*history, f"now {k}", f"thought {k} " + "y" * 300]
        return out
    share, _ = tell(day(lambda k: openings[0], cut=1_000), 0)
    assert share == 1.0
    share, both = tell(day(lambda k: openings[k % 2], cut=1_000), 0)
    assert share > 0.98 and both[0]["the opening"] > 250 and both[1]["the opening"] == 1, ("two kinds of page in turns: the one before never fits, the one before that does", share, both)
    share, both = tell(day(lambda k: f"{k} " + openings[0], cut=1_000), 0)
    assert share == 0 and both[1]["the opening"] == 299
    share, both = tell(day(lambda k: openings[0], cut=20), 0)
    assert 0.9 < share < 1 and both[1]["the message right behind it"] == 14, (share, both)
    assert tell(day(lambda k: openings[0], n=50), 0) is None
    assert same(["ab", "cd", "new"], ["ab", "cx", "old"]) == (3, 1) and same(["ab", "new"], ["ab"]) == (2, None)
    rows = [{"what": "part", "is": "p", "text": "opening"}]
    for n, part in enumerate(("p", "p", "gone")):
        rows.append({"by": "stream", "id": f"s{n}", "at_ms": 1_000 * n, "what": "asked", "facts": {"round": 1, "cause": "clock", "model": "qwen"}, "words": {"messages": [{"role": "system", "content": {"part": part}}, {"role": "user", "content": "abc"}]}})
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        assert pages(folder, 0, 10_000) == ([(0, ["opening", "abc"]), (1_000, ["opening", "abc"])], 1)
    print("\ntest: green")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        since, until = sees.clock("--from", "2026-01-01 00:00"), sees.clock("--to", "2099-01-01 00:00")
        found, missing = pages(sys.argv[1], since, until)
        tell(found, since, missing)
