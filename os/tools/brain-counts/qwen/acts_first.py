#!/usr/bin/env python3
"""Somebody says something to the lamp. If its thought writes first what it does and only then the eleven lines, how soon is that there, and does it still fit?

    URL=… KEY=… python3 -B acts_first.py     # ten free photos, two lines each, two ways, and the look before: 50 calls, about a minute, on a Mac (`sips`)
    python3 -B acts_first.py --test

As `hears_first.py` beside it, which this loads: no picture in either way, only the words of what it saw just before. That was a second sooner than with ten pictures and
still missed two seconds, 16 and 13 of 20 (29 Dec): the first word came at half a second, and the rest is the writing.
- `after`: the record as it is, the actions last. They can be taken up when the whole is written
- `first`: the same opening, so the service still knows it, and one line more behind the moment: `ASKED`. They can be taken up as the eleven lines begin
Printed: when its actions are all there, how many within two seconds, when the whole is, whether the record is whole. Then for every line both ways' actions side by side, A and B in no order,
for two people to read; which is which stands at the very end. The photos are free and the lines made up here: no word of a person's is in it.
**Bars, before any run:** `first` has its actions there within 2 s in 18 of 20 · every record whole in 19 of 20 · and by each of two readers who haven't seen the end, A and B told apart as "fits better": `first` chosen in 7 or more of 20,
"alike" counting half. *What it could lose is just what a thought is for: it would do first and think then.*"""
import collections
import json
import os
import pathlib
import random
import re
import sys
import tempfile
import time
import urllib.error
import urllib.request
import base64

import hears_first
from hears_first import LINES, SIZES, field
from how_large import HERE, middle, pictures, with_me

ASKED = "They are waiting for you. This once write your actions first, as they stand in the record, and the eleven lines behind them.\n"
LABELS = ("seeing", "listening", "the people", "the mood", "awareness", "thought", "attending", "habits", "action selection", "learning", "my notes", "actions")
WAYS = ("after", "first")


def asked(way, made, line="", seeing=""):
    if way == "look":
        return hears_first.asked("look", made)
    messages = hears_first.asked("hears", made, line, seeing)
    if way == "first":
        messages[1]["content"] += ASKED
    return messages


def call(messages):
    """[(seconds, the text until then)], one for each piece that came."""
    line = next(line.split() for line in (with_me.LAMP / "models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))
    base = (os.environ.get("URL") or line[2]).rstrip("/").removesuffix("/chat/completions")
    body = {"model": os.environ.get("MODEL") or line[1], "stream": True, "reasoning_effort": "none", "temperature": 0.3, "max_tokens": 800, "messages": messages}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    began, text, pieces = time.monotonic(), "", []
    with urllib.request.urlopen(request, timeout=60) as response:
        for raw in response:
            if raw.startswith(b"data:") and raw[5:].strip() != b"[DONE]":
                for choice in json.loads(raw[5:]).get("choices") or []:
                    more = (choice.get("delta") or {}).get("content") or ""
                    if more:
                        text += more
                        pieces.append((time.monotonic() - began, text))
    if not pieces:
        raise ValueError("no answer")
    return pieces


def there(pieces):
    """When its actions were all written: as another line of the record begins behind them, else at the end."""
    behind = re.compile(r"^actions:.*?^(?:" + "|".join(LABELS[:-1]) + r"):", re.M | re.S)
    return next((at for at, text in pieces if behind.search(text)), pieces[-1][0])


def acts(text):
    """Its actions alone, one a line."""
    found = re.search(r"^actions:(.*?)(?=^(?:" + "|".join(LABELS[:-1]) + r"):|\Z)", text, re.M | re.S)
    return [line.strip(" -") for line in (found[1] if found else "").splitlines() if line.strip(" -")] or ["none"]


def whole(text):
    return all(re.search(rf"^{label}:", text, re.M) for label in LABELS)


def run(made, ask=call):
    rows, pairs, late = collections.defaultdict(list), [], 0

    def tried(way, *more):
        nonlocal late
        try:
            got = ask(asked(way, *more))
            late = 0
            return got
        except (OSError, ValueError) as why:
            late += 1
            print(f"call failed: {way} {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
            if late > 1 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                raise StopIteration from why
            time.sleep(5)
            return None

    try:
        for n, sizes in enumerate(made):
            look = tried("look", sizes[2])
            seeing = field(look[-1][1], "seeing") if look else ""
            for turn in range(2):
                line = LINES[(2 * n + turn) % len(LINES)][0]
                both = {}
                for way in WAYS[:: 1 if (n + turn) % 2 else -1]:
                    got = tried(way, sizes[turn], line, seeing)
                    if got:
                        rows[way].append((there(got), got[-1][0], whole(got[-1][1])))
                        both[way] = acts(got[-1][1])
                if len(both) == 2:
                    pairs.append((line, seeing, both))
    except StopIteration:
        print("ended early")
    print("| | asked | its actions are there, s | nine in ten | within 2 s | the whole, s | the record is whole |\n|---|---:|---:|---:|---:|---:|---:|")
    out = {}
    for way in WAYS:
        its = rows[way]
        if its:
            soon = sorted(one[0] for one in its)
            out[way] = (len(its), sum(at <= 2 for at in soon), sum(one[2] for one in its))
            print(f"| {way} | {len(its)} | {middle(soon):.2f} | {soon[len(soon) * 9 // 10]:.2f} | {out[way][1]} | {middle([one[1] for one in its]):.2f} | {out[way][2]} |")
    if out.get("first", (0,))[0] == 20:
        print("\nBars of the clock: " + ("held" if out["first"][1] >= 18 and out["first"][2] >= 19 else "missed") + ". The third is for two readers.")
    else:
        print("\nBars: not to be told, too few answers")
    order, dice = [], random.Random()
    print("\n## For two readers: which fits better, A, B or alike? Don't read the last line before.\n")
    for n, (line, seeing, both) in enumerate(pairs, 1):
        ways = dice.sample(WAYS, 2)
        order.append("A" if ways[0] == "first" else "B")
        print(f'{n}. It saw: {seeing}. They say: "{line}"')
        for name, way in zip("AB", ways):
            print(f"   {name}: " + " · ".join(both[way]))
    print("\n" * 12 + "`first` was: " + " ".join(f"{n}{one}" for n, one in enumerate(order, 1)))
    return out


def main():
    if "--test" in sys.argv:
        lines = "\n".join(f"{label}: x" for label in LABELS[:-1])
        behind, before = f"{lines}\nactions:\n- act: lean\n- talk: ask", f"actions:\n- act: lean\n- talk: ask\n{lines}"
        assert acts(behind) == acts(before) == ["act: lean", "talk: ask"] and acts(f"{lines}\nactions: none") == acts(f"actions: none\n{lines}") == ["none"]
        steps = lambda text: [(at / 10, text[:at * 8]) for at in range(1, len(text) // 8 + 2)]
        assert there(steps(behind)) == steps(behind)[-1][0] and there(steps(before)) < 1 < there(steps(behind)) and whole(before) and not whole(lines)
        assert asked("first", ("s", "l"), "hello", "a desk")[0] == asked("after", ("s", "l"), "hello", "a desk")[0]
        says = lambda messages: steps(before if ASKED in messages[1]["content"] else behind + " more" * 60)
        assert run([[("s", "l")] * 3] * 10, says) == {"after": (20, 0, 20), "first": (20, 20, 20)}
        return print("ok")
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    photos = [one for one in json.loads((HERE.parents[1] / "see-count/questions.json").read_text(encoding="utf-8")) if one["kind"] == "doing" and one["people"]]
    folder = pathlib.Path(tempfile.mkdtemp(prefix="acts-first-"))
    cut = lambda one, size: base64.b64encode(pictures.as_the_lamp_sees(one, folder, longest=size)[0]).decode()
    return run([[tuple(cut(one, size) for size in sizes) for sizes in SIZES] for one in photos[:10]])


if __name__ == "__main__":
    main()
