#!/usr/bin/env python3
"""The small look shall no longer wait till nothing moves (the PM, 8224531972 on #13196, 4). Then a hand is often before what lies on the desk, and that picture is kept as the one the next look is held against: in print 4509 a box that had been there
all along was "new" in 15 of 15 once the hand was gone. **Does it help to ask such a find once more, beside the last picture in which nothing moved?** What that one shows already isn't new.

    URL=… KEY=… python3 -B behind_a_hand.py      90 calls, one at a time, on a Mac (`sips`). A refusal or two failures in a row end it
    python3 -B behind_a_hand.py --test

Pictures and question as in `in_fields.py` (`short`, the door's own since 30 Dec), of the thirty recordings that its `covered` and `uncovered` were not asked of: two stills 22 s apart, a box drawn in, a hand cut out of another recording laid before all of it.

| case | the two pictures | what it is on the desk | right |
|---|---|---|---|
| behind | the hand · the box | the box had been there, or was put down behind the hand: *these two can't say which* | - |
| old | the box, 22 s before · the box | it had been there: asked once more, beside the last still picture | no thing |
| new | no box, 22 s before · the box | it was put down behind the hand: the same second question | the box, and new |

**Bars, set before any run:**
- behind: a thing in 25 of 30 at least. *Else these pictures don't show the fault, and nothing is proven*
- **old: a thing in 2 of 30 at most.** Each is an old thing told as new all the same
- **new: the box named in 27 of 30 at least.** Each other one is a real find lost, which the product owner won't have
Both of the last two held: the second question is worth building, and costs one call for each find beside a picture in which something moved. Else it isn't, and the look waits or the fault stays and is written down.
*It can't show* how often a hand is before a thing at a real desk, half a hand, a picture smeared by moving, nor a thing that is moved. The recordings are free and nobody's words are in it: what it says may be printed."""
import argparse
import collections
import json
import os
import pathlib
import statistics
import sys
import tempfile
import time
import urllib.error

import in_fields
from in_fields import BOX_DRAWN, HERE, PROMPTS, covered, drawn, fields, jpeg, still

CASES = {"behind": ("hand", "box"), "old": ("box before", "box"), "new": ("before", "box")}


def asked_of():
    return [n for n in range(1, 46) if n % 3]


def rooms(folder):
    every, nine = (json.loads((HERE / file).read_text(encoding="utf-8"))["stills"] for file in ("all.json", "pictures.json"))
    hand = still(nine[10], 1, folder)
    for n in asked_of():
        first, second = (still(every[n - 1], which, folder) for which in (0, 1))
        rows = {"before": first, "box before": drawn(first, BOX_DRAWN), "hand": covered(second, hand), "box": drawn(second, BOX_DRAWN)}
        yield n, {name: jpeg(one, folder, f"{n}-{name}") for name, one in rows.items()}


def run(shown, ask):
    """{case: [(whether it says a thing, whether that is the box and new)]}, the seconds of each call."""
    prompt, found, took, failed, n = PROMPTS["short"].read_text(encoding="utf-8").strip(), collections.defaultdict(list), [], 0, 0
    for name, one in shown:
        cases = list(CASES)
        for case in cases[n % 3:] + cases[:n % 3]:
            began = time.monotonic()
            try:
                answer, failed = ask(prompt, *(one[picture] for picture in CASES[case])), 0
            except (OSError, KeyError, ValueError) as error:
                failed += 1
                print(f"no answer: {type(error).__name__} {getattr(error, 'code', '')}", flush=True)
                if failed == 2 or isinstance(error, urllib.error.HTTPError) and error.code < 500:
                    print("ended: refused, or two in a row")
                    return found, took
                time.sleep(20)
                continue
            took.append(time.monotonic() - began)
            has = fields(answer, "short")
            found[case].append((bool(has["thing"]), has["how"] == "new" and bool(in_fields.apart.DRAWN.search(has["thing"]))))
            print(f"{name} · {case} · {'read' if has['ok'] else 'NOT READ'} · {has['how'] or 'no thing'} · {has['thing'][:160]}", flush=True)
        n += 1
    return found, took


def show(found, took=()):
    things, boxes = ({case: sum(one[which] for one in found[case]) for case in CASES} for which in (0, 1))
    print("\n| case | a thing | the box, as new | of |\n|---|---:|---:|---:|\n" + "\n".join(f"| {case} | {things[case]} | {boxes[case]} | {len(found[case])} |" for case in CASES))
    if took:
        print(f"\n{statistics.median(took):.1f} s in the middle, the slowest {max(took):.1f}")
    if any(len(found[case]) < 28 for case in CASES):
        words = ["too few answers"]
    elif things["behind"] < 25:
        words = ["the fault isn't shown by these pictures"]
    else:
        words = [what for what, missed in (("an old thing is new all the same", things["old"] > 2), ("a new thing is lost", boxes["new"] < 27)) if missed] or ["**held: worth building**"]
    print("\n" + " · ".join(words))
    return words


def test():
    assert len(asked_of()) == 30 and not any(in_fields.wanted(n, "covered") for n in asked_of())
    shown = [(n, {name: f"{name}|{n}" for name in ("before", "box before", "hand", "box")}) for n in asked_of()]

    def lamp(behind=30, old=0, new=30):
        def ask(prompt, older, newer):
            assert newer.startswith("box|") and '"moved, ..."' in prompt and "looking:" not in prompt
            (case,), at = [case for case, two in CASES.items() if two[0] == older.split("|")[0]], asked_of().index(int(newer.split("|")[1]))
            says = {"behind": at < behind, "old": at < old, "new": at < new}[case]
            return f"changed: yes\nthing: {'new, a red box at the left' if says else 'no'}\nwho: no\ndoing: they talk\nseen: x"
        return ask
    word = lambda **how: show(*run(shown, lamp(**how)))
    assert word() == word(behind=25, old=2, new=27) == ["**held: worth building**"]
    assert word(behind=24) == ["the fault isn't shown by these pictures"]
    assert word(old=3) == ["an old thing is new all the same"] and word(old=3, new=26) == ["an old thing is new all the same", "a new thing is lost"]
    assert show(run(shown[:20], lamp())[0]) == ["too few answers"]

    def refused(*_):
        raise urllib.error.HTTPError("", 401, "", None, None)
    assert not run(shown, refused)[0]


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--test", action="store_true")
    given.add_argument("--dry", type=pathlib.Path)
    given = given.parse_args()
    if given.test:
        test()
        return print("\ntest: green")
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    folder = given.dry or pathlib.Path(tempfile.mkdtemp(prefix="behind-a-hand-"))
    folder.mkdir(parents=True, exist_ok=True)
    shown = list(rooms(folder))
    print(f"{len(shown)} rooms, {len(shown) * len(CASES)} calls", flush=True)
    if given.dry:
        return print(folder)
    return show(*run(shown, in_fields.apart.asked)) and None


if __name__ == "__main__":
    sys.exit(main())
