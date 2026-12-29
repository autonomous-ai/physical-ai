#!/usr/bin/env python3
"""Somebody says something to the lamp. Is its thought there sooner without a picture, told what it saw just before, and is it still about what they said?

    URL=… KEY=… python3 -B hears_first.py     # ten free photos, two lines each, two ways, and the look before: 60 calls, about a minute and a half, on a Mac (`sips`)
    python3 -B hears_first.py --test

For each photo first a look, as a step that somebody's words don't begin: the newest picture alone. Its `seeing` is what the second way is told. Then a line said to the lamp, both ways in turns:
- `today`: the last ten pictures, nine of 320 and the newest of 800
- `hears`: no picture, "What you saw before, 2 s ago: …" (`Stream::goes_by_what_it_saw`)
The second line of a photo has its pictures a few pixels smaller, so that none was seen before: the service is quicker with one it knows.
Printed: seconds to the first word and to the whole, how many within two seconds, in how many the thought is about what was said (a word of the line stands in `thought` or `my notes`), and in how many it names something to do. Of its answers no word is printed.
**Bars, before any run:** `hears` whole within 2 s in 18 of 20, and its thought about what was said in no fewer than `today` less 1. Both, or it isn't put before anybody as a mend.
*It can't show* the lamp's own way to the model, which is slower, how often the lamp is spoken to, nine different pictures (the nine small ones are one), or what is held up while they speak: that `hears` doesn't see, by its design."""
import argparse
import base64
import collections
import json
import os
import pathlib
import re
import sys
import tempfile
import time
import urllib.error

import how_large
from how_large import middle, pictures, with_me

LINES = (("I slept so badly last night", ("sle", "night", "tired", "rest")), ("my sister is coming on Friday", ("sister", "friday", "visit", "coming")),
         ("this printer never does what I want", ("print",)), ("I finally finished that report", ("report", "finish", "done")))
WAYS = ("today", "hears")
SIZES = ((320, 800), (312, 784), (304, 768))


def asked(way, made, line="", seeing=""):
    moment = "A new moment ({cause}).\nIt is 14:10 on Tuesday.\nThe picture: {{\"people_in_view\":1,\"facing_lamp\":1,\"conversation_open\":true,\"room\":\"quiet\"}}\n".format(cause="clock" if way == "look" else "change")
    if line:
        moment += f'Events since the last moment:\n  - 0 s ago: faced_line (l-7)\nHeard since the last moment:\n  - 0 s ago: {json.dumps({"line": "l-7", "words": line})}\n'
    small, large = made
    urls = {"look": [large], "today": [small] * 9 + [large], "hears": []}[way]
    before = f'What you saw before, 2 s ago: "{seeing}"\n' if seeing else ""
    moment += {"look": "Your camera's newest picture is attached (0 s ago).\nNothing heard or happened since your last step (2 s ago); only the picture is new.\n",
               "today": "Your camera's last 10 pictures are attached, oldest first, about a third of a second apart; the last is the newest (0 s ago).\n" + before,
               "hears": "No picture from your camera comes with this moment.\n" + before}[way]
    system = how_large.asked("none", {})[0]
    content = moment if not urls else [{"type": "text", "text": moment}] + [{"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + url}} for url in urls]
    return [system, {"role": "user", "content": content}]


def acts(text):
    """Whether it does anything: `actions: none`, or one a line behind it."""
    return any(line.strip(" -").lower() not in ("", "none") for line in text.partition("actions:")[2].splitlines())


def field(text, name):
    found = re.search(rf"^{name}: *(.*)$", text, re.M)
    return found[1].strip() if found else ""


def run(made, ask=how_large.call):
    rows, late = collections.defaultdict(list), 0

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
            time.sleep(10)
            return None

    try:
        for n, sizes in enumerate(made):
            for turn in range(2):
                line, about = LINES[(2 * n + turn) % len(LINES)]
                if turn == 0:
                    look = tried("look", sizes[2])
                    seeing = field(look[4], "seeing") if look else ""
                for way in WAYS[:: 1 if (n + turn) % 2 else -1]:
                    got = tried(way, sizes[turn], line, seeing)
                    if got:
                        own = (field(got[4], "thought") + " " + field(got[4], "my notes")).lower()
                        rows[way].append((got[0], got[1], any(word in own for word in about), acts(got[4])))
            print(f"photo {n + 1}: done", flush=True)
    except StopIteration:
        print("ended early")
    print("| | asked | first word, s | the whole, s | nine in ten | within 2 s | about what was said | does something |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    out = {}
    for way in WAYS:
        its = rows[way]
        if its:
            whole = sorted(one[1] for one in its)
            out[way] = (len(its), sum(one <= 2 for one in whole), sum(one[2] for one in its))
            print(f"| {way} | {len(its)} | {middle([one[0] for one in its]):.2f} | {middle(whole):.2f} | {whole[len(whole) * 9 // 10]:.2f} | {out[way][1]} | {out[way][2]} | {sum(one[3] for one in its)} |")
    if len(out) == 2 and all(one[0] == 20 for one in out.values()):
        print("\nBars: " + ("held" if out["hears"][1] >= 18 and out["hears"][2] >= out["today"][2] - 1 else "missed"))
    else:
        print("\nBars: not to be told, too few answers")
    return out


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--test", action="store_true")
    if given.parse_args().test:
        made = [[("s", "l")] * 3] * 10
        parts = [asked(way, ("s", "l"), "hello", "a desk")[1]["content"] for way in WAYS]
        assert len(parts[0]) == 11 and isinstance(parts[1], str) and "What you saw before, 2 s ago: \"a desk\"" in parts[1] and "faced_line" in parts[1], parts[1]
        assert acts("actions:\n- act: lean") and not acts("actions: none") and not acts("actions:\n- none")
        says = lambda messages: (0.4, 2.5 if isinstance(messages[1]["content"], list) else 1.2, 9, 9, "seeing: a desk\nthought: they slept badly, their sister comes, the printer, x\nmy notes: the report\nactions: none")
        assert run(made, says) == {"today": (20, 0, 20), "hears": (20, 20, 20)}
        return print("ok")
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    photos = [one for one in json.loads((how_large.HERE.parents[1] / "see-count/questions.json").read_text(encoding="utf-8")) if one["kind"] == "doing" and one["people"]]
    folder = pathlib.Path(tempfile.mkdtemp(prefix="hears-first-"))
    cut = lambda one, size: base64.b64encode(pictures.as_the_lamp_sees(one, folder, longest=size)[0]).decode()
    return run([[tuple(cut(one, size) for size in sizes) for sizes in SIZES] for one in photos[:10]])


if __name__ == "__main__":
    main()
