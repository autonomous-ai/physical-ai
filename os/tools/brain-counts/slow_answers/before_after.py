#!/usr/bin/env python3
"""The same list on two builds: is an answer there sooner, and by which part? Row 2 of #13080.

    before_after.py BEFORE AFTER        two folders of a play, each with its bus record, `bus.jsonl` or `.gz`, and its `journal.txt` or `.gz` if there is one
    before_after.py --test

It prints times and counts, no word, no name. From the last word of whoever asked to the first sound, in the parts of `among.py`. Below them the row's bars: 2.5 s in the middle, over 4 s one in ten,
and while others talk 4 s. One play each: with some thirty answers a middle moves by 0.2 s by chance, and one answer is 3 in 100 of "over 4 s"."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import among as A

S = A.slow


def play(folder):
    said, silent = A.lay_out(list(S.rows(folder)))
    journals = [path for name in ("journal.txt", "journal.txt.gz") if os.path.exists(path := os.path.join(folder, name))] if os.path.isdir(folder) else []
    return said, silent, A.journal(journals)


def told(some, minds):
    """The numbers of one play, by what they are."""
    whole = [one["all"] for one in some]
    if not whole:
        return {}
    out = {"answers": len(some), "the middle, s": S.middle(whole) / 1000, "nine in ten, s": S.middle(whole, 0.9) / 1000, "over 4 s, of 100": 100 * sum(ms > S.SLOW_MS for ms in whole) / len(whole)}
    out |= {f"{part}, mean ms": sum(one[part] for one in some) / len(some) for part in A.PARTS}
    late = [A.in_the_mind(one, minds[one["line"]])[0] for one in some if one["line"] in minds]
    return out | ({"before the mind begins, mean ms": sum(late) / len(late)} if late else {})


def main(before, after):
    plays = [play(before), play(after)]
    for name, among in (("all", None), ("while somebody else talks", True), ("nobody else talks", False)):
        both = [told([one for one in said if among is None or bool(one["among"]) == among], minds) for said, _, minds in plays]
        print(f"\n## {name}\n\n| | before | after | |\n|---|---:|---:|---:|")
        for what in dict.fromkeys(key for one in both for key in one):
            values = [one.get(what) for one in both]
            shown = ["–" if value is None else f"{value:.2f}" if what.endswith(", s") else f"{value:.0f}" for value in values]
            by = "" if None in values or what == "answers" else f"{values[1] - values[0]:+.2f}" if what.endswith(", s") else f"{values[1] - values[0]:+.0f}"
            print(f"| {what} | {shown[0]} | {shown[1]} | {by} |")
    print("\nfor the lamp and not answered aloud:", " · ".join(str(silent) for _, silent, _ in plays))
    print("the slowest of the second play:")
    for one in sorted(plays[1][0], key=lambda one: -one["all"])[:8]:
        print(f"  {S.clock(one['at'])}  {one['all'] / 1000:.1f} s: " + ", ".join(f"{part} {one[part]:.0f}" for part in A.PARTS if one[part] > 200) + f"   {one['line'][-14:]}")


def test():
    one = lambda ms, words: {"all": ms, "among": False, "line": "l", "at": 0} | dict.fromkeys(A.PARTS, 0) | {"words": words}
    got = told([one(2_000, 900), one(5_000, 3_100)], {})
    assert got["over 4 s, of 100"] == 50 and got["words, mean ms"] == 2_000 and "before the mind begins, mean ms" not in got, got
    assert told([], {}) == {}
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(*sys.argv[1:]) if len(sys.argv) == 3 else sys.exit(__doc__)
