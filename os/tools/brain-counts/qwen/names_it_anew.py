#!/usr/bin/env python3
"""A thought names the thing its eyes stay on. In other words than the thought before, it counts as another thing whose place isn't known yet: the head goes to rest, and out again once it's found.

    names_it_anew.py RECORD [--from "2026-12-29 04:10"] [--to "2026-12-29 04:52"]     # RECORD: the folder with `day.*.jsonl`
    names_it_anew.py --test

**What it counts is what a thought wrote. Since the calm (28 Dec) one that only thinks has it turned into "still" (`record::only_thinks`), so of its row nothing is carried out: only "is asked" moves the head** (Quiet 2, 29 Dec).
No model, nothing written, no word printed. Of the thoughts whose `attending:` is a thing, each beside the thing held before it, apart for those that only think (asked at 1.0 since `7757a014c1`) and those asked what they want (0.3):
- *the same words, or `still`*: the head stays · *other words, one of them the same*: likely the same thing named anew · *no word the same*: another thing
**Bar, before any run:** named anew in 1 of 20 or fewer. Over it the head must not let go of where it looks while it finds out where the thing is; and if it is more often so at 1.0 than at 0.3, the warm thought makes the head restless."""
import collections
import pathlib
import json
import sys
import tempfile

import what_it_sees


def count(found):
    sums, held, first, last = collections.Counter(), None, None, None
    for at, _, moment, _, _, text, _ in found:
        first, last = first or at, at
        said = what_it_sees.field(text, "attending").strip().strip('"').lower()
        kind = "only thinks" if "You have weighed all that came" in moment else "is asked"
        if said.startswith("still"):
            sums[kind, "same"] += held is not None
            continue
        if not said.startswith("thing"):
            held = None if said else held
            continue
        name = said.partition(",")[2].strip()
        if held is None:
            sums[kind, "first"] += 1
        else:
            sums[kind, "same" if name == held else "anew" if what_it_sees.bag(name) & what_it_sees.bag(held) else "another"] += 1
        held = name
    return sums, (last or 0) - (first or 0)


def tell(sums, ms):
    print("| | with a thing before | the same words | **the same, named anew** | another thing | after no thing |\n|---|---:|---:|---:|---:|---:|")
    for kind in ("only thinks", "is asked"):
        of = sum(sums[kind, what] for what in ("same", "anew", "another"))
        if of:
            print(f"| {kind} | {of} | {sums[kind, 'same']} | **{sums[kind, 'anew']}** ({100 * sums[kind, 'anew'] / of:.0f} of 100) | {sums[kind, 'another']} | {sums[kind, 'first']} |")
    lets_go = sum(sums[kind, what] for kind in ("is asked",) for what in ("anew", "another"))
    print(f"In {ms / 60_000:.0f} minutes the head was told to let go of one thing for the next, by those that are asked, {lets_go} times, {60 * lets_go / max(ms / 60_000, 1e-9):.0f} an hour.")


def test():
    says = ["thing, the white cup", "still", "thing, white cup on the desk", "thing, the window", "nothing", "thing, the window", "thing, the window"]
    rows = []
    for n, said in enumerate(says):
        base = {"by": "stream", "id": f"s-{n}", "at_ms": 60_000 * (n + 1)}
        rows += [{**base, "what": "facts", "words": {"world": {}}}, {**base, "what": "asked", "facts": {"round": 1, "cause": "clock"}, "words": {"messages": [{"role": "user", "content": "You have weighed all that came, x"}]}},
                 {**base, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": f"attending: {said}\nthought: x\nactions: none"}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        sums, ms = count(what_it_sees.thoughts(folder, 0, 10 ** 13))
    assert [sums["only thinks", what] for what in ("first", "same", "anew", "another")] == [2, 2, 1, 1] and ms == 360_000, (sums, ms)
    tell(sums, ms)
    print("ok")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        tell(*count(what_it_sees.thoughts(sys.argv[1], what_it_sees.clock("--from", "2026-01-01 00:00"), what_it_sees.clock("--to", "2099-01-01 00:00"))))
