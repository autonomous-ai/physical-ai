#!/usr/bin/env python3
"""If a thought writes first what it does and only then thinks, what becomes of the thought after it? (Stage, 29 Dec)

    URL=… KEY=… python3 -B thought_after.py     # ten free photos, two lines each, two ways, and the next thought: 90 calls, two at a time, a minute or two, on a Mac (`sips`)
    python3 -B thought_after.py --test

`acts_first.py` beside it, which this loads, sets the two ways side by side for one thought. A pair can't show this: whether it thinks about what it has just done, in place of what they said.
So each way's answer is followed by the thought after it, 2 s on, as the stream asks it: what they said, what it did and that it did it, its own note, and the newest picture. The next one has the actions last in both ways.
Printed, of that next thought: how many are about what was said (a word of the line in `thought` or `my notes`), how many name its own move or light there, how many wish for the very same move or light again.
The photos are free and the lines made up; even so only numbers are printed.
**Bars, before any run,** acting first beside today's order, of 20: about what was said no fewer than 2 less · its own move named no more than 2 more · the same wished again no more than 2 more."""
import collections
import concurrent.futures
import json
import os
import pathlib
import re
import sys
import tempfile
import base64

import acts_first
from acts_first import WAYS, acts, asked, call
from hears_first import LINES, SIZES, field
from how_large import HERE, pictures


def moves(text):
    """Its moves and lights: what is asked of its body, by name."""
    return [one.partition(":")[2].split("{")[0].strip().lower() for one in acts(text) if one.startswith(("act:", "light:", "look:"))]


def after(made, line, text):
    """The messages of the thought behind the one that answered `text`."""
    did = "".join(f"\n  - your act: {one} (did)" for one in moves(text))
    notes = field(text, "my notes").replace('"', "'")
    messages = asked("look", made)
    before = f'At 14:10 on Tuesday:\n  - they said to you: "{line}"{did}' + (f'\nYour notes from your last step: "{notes}"' if notes and notes != "nothing" else "")
    return [messages[0], {"role": "user", "content": before}, messages[1]]


def judged(about, first, then):
    own = (field(then, "thought") + " " + field(then, "my notes")).lower()
    did = moves(first)
    words = {word for one in did for word in re.findall(r"[a-z]{3,}", one)} | ({"light"} if "light:" in "\n".join(acts(first)) else set())
    return any(word in own for word in about), any(re.search(rf"\b{word}", own) for word in words), bool(set(did) & set(moves(then)))


def one_photo(sizes, n, ask):
    rows, seeing = [], field(ask(asked("look", sizes[2]))[-1][1], "seeing")
    for turn in range(2):
        line, about = LINES[(2 * n + turn) % len(LINES)]
        for way in WAYS[:: 1 if (n + turn) % 2 else -1]:
            first = ask(asked(way, sizes[turn], line, seeing))[-1][1]
            rows.append((way, *judged(about, first, ask(after(sizes[turn], line, first))[-1][1])))
    return rows


def run(made, ask=call):
    rows = collections.defaultdict(list)
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        for n, job in enumerate([pool.submit(one_photo, sizes, n, ask) for n, sizes in enumerate(made)]):
            try:
                for way, *what in job.result():
                    rows[way].append(what)
            except (OSError, ValueError) as why:
                print(f"photo {n + 1} left out: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
    print("| the thought before | thoughts | about what was said | names its own move | wishes for the same again |\n|---|---:|---:|---:|---:|")
    out = {way: (len(rows[way]), *(sum(one[at] for one in rows[way]) for at in range(3))) for way in WAYS}
    for way, (of, *sums) in out.items():
        print(f"| {way} | {of} | {sums[0]} | {sums[1]} | {sums[2]} |")
    was, new = out["after"], out["first"]
    if was[0] == new[0] == 20:
        print("\nBars: " + ("held" if new[1] >= was[1] - 2 and new[2] <= was[2] + 2 and new[3] <= was[3] + 2 else "missed"))
    else:
        print("\nBars: not to be told, too few answers")
    return out


def main():
    if "--test" in sys.argv:
        label = "\n".join(f"{one}: x" for one in acts_first.LABELS[:-1])
        first = label.replace("my notes: x", "my notes: how is the sister") + "\nactions:\n- act: lean\n- light: warm {\"seconds\": 60}\n- talk: ask"
        assert moves(first) == ["lean", "warm"], moves(first)
        messages = after(("s", "l"), "hello", first)
        assert "your act: lean (did)" in messages[1]["content"] and 'last step: "how is the sister"' in messages[1]["content"] and isinstance(messages[2]["content"], list)
        assert judged(("sister",), first, first) == (True, False, True)
        assert judged(("sister",), first, label.replace("thought: x", "thought: I am leaning in") + "\nactions: none") == (False, True, False)
        says = lambda messages: [(1.0, first)]
        out = run([[("s", "l")] * 3] * 10, says)
        assert out["after"] == out["first"] and out["first"][0] == 20 and out["first"][3] == 20, out
        return print("ok")
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    photos = [one for one in json.loads((HERE.parents[1] / "see-count/questions.json").read_text(encoding="utf-8")) if one["kind"] == "doing" and one["people"]]
    folder = pathlib.Path(tempfile.mkdtemp(prefix="thought-after-"))
    cut = lambda one, size: base64.b64encode(pictures.as_the_lamp_sees(one, folder, longest=size)[0]).decode()
    return run([[tuple(cut(one, size) for size in sizes) for sizes in SIZES] for one in photos[:10]])


if __name__ == "__main__":
    main()
