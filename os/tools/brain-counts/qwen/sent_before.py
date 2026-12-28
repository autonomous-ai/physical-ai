#!/usr/bin/env python3
"""The server reads an unchanged beginning at once (the PM, 29 Dec 04:31). If a thought's older pictures stood before the words that change, how many of them would it have had already?

    sent_before.py RECORD [--from "2026-12-28 10:07"] [--to "2026-12-28 18:17"]     # RECORD: the folder with `day.*.jsonl`
    sent_before.py --test

No model, nothing written; it prints counts. Of each thought with eight pictures or more, by the times its pictures were taken (`asked`, `pictures`): how many went with the thought right before it, and how many went with any earlier one.
The camera gives three a second and a thought takes 2.4 s, so I expect three of ten and not nine.
**Bar, before the run:** seven of ten or more sent before, in the middle, and the order is worth a build as it is. Fewer, and the order alone saves only that share of the pictures' half second."""
import collections
import json
import pathlib
import sys
import tempfile

import what_it_sees
from what_it_sees import with_me


def thoughts(folder, since, until):
    for row in with_me.rows(folder):
        if row.get("by") == "stream" and row.get("what") == "asked" and row["facts"].get("round") == 1 and since <= row["at_ms"] < until:
            yield row["at_ms"], row["facts"].get("pictures") or []


def count(found):
    last, ever, out = [], collections.deque(maxlen=400), []
    for at, pictures in found:
        if len(pictures) >= 8:
            out.append((len(pictures), len(set(pictures) & set(last)), len(set(pictures) & set(ever)), at))
        last = pictures
        ever.extend(pictures)
    return out


def tell(out):
    if not out:
        return print("no thought with eight pictures or more")
    middle = lambda n: sorted(one[n] for one in out)[len(out) // 2]
    print(f"{len(out)} thoughts with eight pictures or more, {middle(0)} in the middle. Sent with the one right before: {middle(1)} in the middle; with any before: {middle(2)}")
    spread = collections.Counter(one[1] for one in out)
    print("| went with the thought before | " + " | ".join(map(str, sorted(spread))) + " |\n|---|" + "---:|" * len(spread) + "\n| thoughts | " + " | ".join(str(spread[n]) for n in sorted(spread)) + " |")
    print(f"seven or more: {100 * sum(one[1] >= 7 for one in out) / len(out):.0f} of 100 thoughts · all together {sum(one[1] for one in out)} of {sum(one[0] for one in out)} pictures")


def test():
    row = lambda n, first: {"by": "stream", "id": f"s-{n}", "at_ms": 1_000 + n, "what": "asked", "facts": {"round": 1, "pictures": [first + i for i in range(10)]}}
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(json.dumps(row(n, 7 * n)) for n in range(4)))
        out = count(thoughts(folder, 0, 10 ** 13))
    assert [one[:3] for one in out] == [(10, 0, 0), (10, 3, 3), (10, 3, 3), (10, 3, 3)], out
    tell(out)
    print("ok")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        tell(count(thoughts(sys.argv[1], what_it_sees.clock("--from", "2026-01-01 00:00"), what_it_sees.clock("--to", "2099-01-01 00:00"))))
