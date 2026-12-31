#!/usr/bin/env python3
"""How long does our server have to remember what a lamp has sent, and what is left to read then? (The PM's row "more lamps on one instance", #13331, 31 December.) No model, no words: only the numbers of each ask.

    python3 -B how_long_to_remember.py HOUR.jsonl [HOUR.jsonl …]        as `backend/…-one-busy-lamp-one-hour.jsonl` on `first/count-prints`
    python3 -B how_long_to_remember.py --test

A line is an ask: when (`s`), its kind, its letters, how many of them are the same from the first on as in the last ask of its kind, how long ago that was, and how many pictures went with it.
Read anew, if the server remembers for T seconds: every letter of an ask whose last one of its kind is longer ago than T, else only what is new in it.
**What it takes for granted:** the same lamp always at the same instance, and nothing pushed out before its time. An ask is held only against its own kind: that a thought and a question begin alike isn't counted.
**Pictures** are told apart: how many tokens one takes is the service's to say, so it is reckoned for 300 and for 400 (a picture of 640 by 480 in squares of 32 or 28 points). LETTERS_A_TOKEN is by the PM's own table of that hour, 11,600 tokens for a full thought of 37,800 letters."""
import collections, json, pathlib, sys  # noqa: E401

REMEMBERS_S = (0, 4, 10, 20, 30, 60, 120, 300, 600)
LETTERS_A_TOKEN = 3.25


def anew(rows, remembers_s):
    """The letters that are read anew."""
    out = 0
    for one in rows:
        ago = one.get("seconds_since_that")
        out += one["letters_in"] - ((one.get("same_as_the_last_of_its_kind") or 0) if ago is not None and ago <= remembers_s else 0)
    return out


def tell(rows):
    whole = anew(rows, 0)
    kinds = collections.defaultdict(list)
    for one in rows:
        kinds[one["kind"]].append(one)
    print("| kind | asks | of 100 letters | the last one of its kind was, s: the middle | 9 of 10 at most | pictures |\n|---|---:|---:|---:|---:|---:|")
    for name, each in sorted(kinds.items(), key=lambda one: -anew(one[1], 0)):
        if 100 * anew(each, 0) < whole:
            continue
        ago = sorted(one["seconds_since_that"] for one in each if one.get("seconds_since_that") is not None)
        times = f"{ago[len(ago) // 2]:.0f} | {ago[len(ago) * 9 // 10]:.0f}" if ago else "– | –"
        print(f"| {name} | {len(each)} | {100 * anew(each, 0) / whole:.0f} | {times} | {sum(one.get('pictures') or 0 for one in each)} |")
    print("\n| the server remembers for, s | " + " | ".join(map(str, REMEMBERS_S)) + " |\n|---|" + "---:|" * len(REMEMBERS_S))
    left = [100 * anew(rows, much) / whole for much in REMEMBERS_S]
    print("| text read anew, of 100 | " + " | ".join(f"{much:.0f}" for much in left) + " |")
    pictures = sum(one.get("pictures") or 0 for one in rows)
    minute = anew(rows, 60) / LETTERS_A_TOKEN
    print(f"\n- {pictures} pictures. With a minute's memory some {minute / 1000:.0f},000 tokens of text are left to read, and the pictures are {pictures * .3:.0f},000 to {pictures * .4:.0f},000 beside them.")
    return left


def test():
    rows = [{"kind": "a", "letters_in": 100, "same_as_the_last_of_its_kind": 0, "seconds_since_that": None, "pictures": 1}, {"kind": "a", "letters_in": 100, "same_as_the_last_of_its_kind": 80, "seconds_since_that": 50},
            {"kind": "a", "letters_in": 100, "same_as_the_last_of_its_kind": 90, "seconds_since_that": 500, "pictures": 9}, {"kind": "b", "letters_in": 100}]
    assert [anew(rows, much) for much in (0, 49, 50, 499, 500)] == [400, 400, 320, 320, 230]
    left = tell(rows)
    assert left[0] == 100 and left[REMEMBERS_S.index(60)] == 80 and left == sorted(left, reverse=True)
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    for name in sys.argv[1:]:
        rows = [json.loads(line) for line in pathlib.Path(name).read_text(encoding="utf-8").splitlines() if line.strip()]
        print(f"\n**{pathlib.Path(name).name}**, {len(rows)} asks\n")
        tell(rows)


if __name__ == "__main__":
    main()
