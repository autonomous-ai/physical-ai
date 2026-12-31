#!/usr/bin/env python3
"""How often did the lamp say a call aloud that the model had written as words? "set_timer(seconds=3600)" was read out, and no timer was set.

    in_words.py RUN [RUN ...]     the bus records, as for among.py
    in_words.py --test

By the words it said (`voice/line`). It prints how many lines, of how many, and for each its time and the function's name: never a word of it. With round
brackets, `name(…)` and `(name word=…`; behind "[" or "<" the program has caught it since 26 Dec, so none of those should be there: they are told apart."""
import re
import sys

import slow

slow.WANTED = ("voice/line",)
NAMES = r"(?:[a-z]+(?:_[a-z]+)+|act|calendar|forget|light|look|recall|remember|see|status|stop|time)"
ROUND = re.compile(rf"(?<![\w-])({NAMES})\(|\(({NAMES})\s+\w+\s*[=:]")
OTHER = re.compile(rf"[\[<]\s*({NAMES})[\s:=({{]")


def found(text):
    for how, by in (("round", ROUND), ("other", OTHER)):
        if one := by.search(text):
            return how, next(name for name in one.groups() if name)
    return None


def main(runs):
    lines, hits = 0, []
    for run in runs:
        for at, _, body in slow.rows(run):
            text = body.get("text") or ""
            lines += bool(text.strip())
            if one := found(text):
                hits.append((at, *one))
    print(f"{lines} lines said, {len(hits)} with a call in them")
    for at, how, name in hits:
        print(f"  {slow.clock(at)}  {how}  {name}")


def test():
    for text, right in [('set_timer(seconds=3600, text="timer")', ("round", "set_timer")), ('(set_timer seconds=3600 text="t") An hour.', ("round", "set_timer")),
                        ("(light to=off) Okay.", ("round", "light")), ("[set_timer seconds=5]", ("other", "set_timer")), ("Bye (see you later)!", None),
                        ("I see (or not) the light (a red one).", None), ("It's ten.", None)]:
        assert found(text) == right, (text, found(text))
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:]) if sys.argv[1:] else sys.exit(__doc__)
