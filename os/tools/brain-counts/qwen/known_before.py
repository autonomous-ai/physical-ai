#!/usr/bin/env python3
"""The server needn't read a beginning anew that it had in the ask before. On the lamp it never knows one of a thought, 0 of 1,038, and nearly always one of its small questions (Reviewer 4, 29 Dec, from the journal). Do the pictures switch that off?

    URL=… KEY=… python3 -B known_before.py [--rounds 6]     # six ways in turns: 37 calls, a minute or two, on a Mac (`sips`)
    URL=… KEY=… python3 -B known_before.py --blocks [--rounds 6]     # seven ways, each six times in a row: 42 calls, a minute or two
    URL=… KEY=… python3 -B known_before.py --short [--rounds 6]      # five ways, each six times in a row: 30 calls, a minute
    python3 -B known_before.py --test

A thought's opening (this checkout's lines, twice over, some 9,000 tokens as on the lamp), the same in every ask; behind it a moment that is new each time.
- `words`: no picture · `one`: the newest, 800 wide · `ten`: nine of 320 and the newest · `apart`: as `ten`, the pictures in a message of their own behind the moment · `first`: as `one`, the picture before the moment's words · `after`: `words` right behind an ask with pictures
Printed: the tokens it says it knew from before (`cached_tokens`), and the seconds to the first word and to the whole.
**Set before any run:** `words` knows more than half of its tokens in 5 of 6, else this count shows nothing. Then, if `one` and `ten` know none: the pictures switch it off, and a thought is only as quick as an ask without them if it carries none. If they do know it, it's what the lamp sends or how, and that is looked for there.
**Read, 29 Dec 08:20:** with pictures 0 known in 24 of 24; without, it didn't tell. So the count shows nothing by itself: first word 0.57 s without, 1.03 with one, 1.28 with ten.
`--blocks`: each way six times in a row, so nothing else comes between, and with asks that must be known if anything is: `same` the very same ask again, without a picture; `same one` the very same with one; `question` a short
question behind the opening, as its small ones are on the lamp. And once for each way all that the server tells of its count, by its names.
**Set before that run:** `same` or `question` known in 4 of 6 or, where it doesn't tell, its first word a third sooner than its own first ask → the server remembers without pictures. `same one` known in none, and no sooner than its own first → pictures switch it off.
**Read, 29 Dec 08:45:** without pictures it remembers (0.6 s, then 0.3), and with the very same picture it's sooner too in 4 of 5, *while it says "0 known"*. So `cached_tokens` says nothing where there are pictures.
`--short`: is it the new picture itself that takes the time, or the opening read anew because of it? The same with an opening of one sentence. **Set before that run,** by the middle of the first word: a new picture behind the short opening
comes at least 0.3 s sooner than behind the long one → the long opening is read anew, and that's the server's to mend. Less than 0.15 s sooner → it's the picture itself, and only a thought without one is quicker. Between them: not known."""
import argparse
import base64
import collections
import json
import os
import pathlib
import sys
import tempfile
import time
import urllib.error
import urllib.request

import how_large
from how_large import pictures, with_me

WAYS = ("words", "one", "ten", "apart", "first", "after")
BLOCKS = ("words", "same", "question", "one", "same one", "ten", "same ten")
SHORT = ("short words", "short one", "one", "short ten", "ten")
TOLD = {}


def asked(way, n, made):
    if way.startswith("same"):
        return asked(way.partition(" ")[2] or "words", 1_000, made)
    if way.startswith("short"):
        return [{"role": "system", "content": "You are a lamp. Say in three short lines what you see and think."}, *asked(way.partition(" ")[2], n, made)[1:]]
    if way == "question":
        return [asked("words", n, made)[0], {"role": "user", "content": f"Is {n} more than ten? Answer yes or no."}]
    texts = with_me.texts(with_me.LAMP / "thought")
    opening = texts["character"] + "\n" + texts["steps"] + "\n\n" + texts["manners"] + "\n\n" + texts["record"]
    words = {"type": "text", "text": f"A new moment (clock), number {n}.\nIt is 14:{n % 60:02d} on Tuesday.\nNothing heard or happened since your last step ({n} s ago)."}
    url = lambda one, size: {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + one[size]}}
    some = [made[(n + at) % len(made)] for at in range(10)]
    ten = [url(one, 320) for one in some[:9]] + [url(some[9], 800)]
    messages = [{"role": "system", "content": opening + "\n\nYour day so far, as an example of how you think:\n" + opening}]
    if way in ("words", "after"):
        return [*messages, {"role": "user", "content": words["text"]}]
    if way == "apart":
        return [*messages, {"role": "user", "content": words["text"]}, {"role": "user", "content": ten}]
    return [*messages, {"role": "user", "content": {"one": [words, url(some[9], 800)], "ten": [words, *ten], "first": [url(some[9], 800), words]}[way]}]


def call(messages):
    """(tokens in, tokens known from before or None, seconds to the first word, to the end)"""
    line = next(line.split() for line in (with_me.LAMP / "models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))
    base = (os.environ.get("URL") or line[2]).rstrip("/").removesuffix("/chat/completions")
    body = {"model": os.environ.get("MODEL") or line[1], "stream": True, "stream_options": {"include_usage": True}, "reasoning_effort": "none", "temperature": 0.3, "max_tokens": 200, "messages": messages}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    began, first, usage = time.monotonic(), None, {}
    with urllib.request.urlopen(request, timeout=60) as response:
        for raw in response:
            if raw.startswith(b"data:") and raw[5:].strip() != b"[DONE]":
                piece = json.loads(raw[5:])
                usage = piece.get("usage") or usage
                if first is None and any((one.get("delta") or {}).get("content") for one in piece.get("choices") or []):
                    first = time.monotonic() - began
    TOLD["last"] = json.dumps(usage, sort_keys=True)
    known = usage.get("prompt_cache_hit_tokens", (usage.get("prompt_tokens_details") or {}).get("cached_tokens"))
    return usage.get("prompt_tokens", 0), known, first or 0.0, time.monotonic() - began


def blocks(made, rounds, ask=call, ways=BLOCKS):
    print("| | tokens in | known from before, each | first word, s, each | the whole, s, each |\n|---|---:|---|---|---|")
    out, told, n = {}, {}, 0
    for way in ways:
        its = []
        for _ in range(rounds):
            n += 1
            try:
                its.append(ask(asked(way, n, made)))
            except (OSError, ValueError) as why:
                print(f"call failed: {way} {type(why).__name__} {getattr(why, 'code', '')}: this way ends", flush=True)
                if isinstance(why, urllib.error.HTTPError) and why.code < 500:
                    return out
                break
        out[way], told[way] = its, TOLD.get("last")
        if its:
            print(f"| {way} | {its[0][0]} | {' '.join('-' if one[1] is None else str(one[1]) for one in its)} | {' '.join(f'{one[2]:.2f}' for one in its)} | {' '.join(f'{one[3]:.2f}' for one in its)} |", flush=True)
    print("\nThe middle of the first word, without each way's first: " + " · ".join(f"{way} {how_large.middle([one[2] for one in its[1:]]):.2f}" for way, its in out.items() if its[1:]))
    print("\nWhat it told of the last of each:")
    for way, words in told.items():
        print(f"- {way}: {words}")
    return out


def run(made, rounds, ask=call):
    rows, n, late = collections.defaultdict(list), 0, 0
    ask(asked("words", 0, made))        # so that every way finds the opening read already
    for turn in range(rounds):
        for way in WAYS:                # `after` stands right behind one with pictures, `words` behind one without
            n += 1
            try:
                rows[way].append(ask(asked(way, n, made)))
                late = 0
            except (OSError, ValueError) as why:
                late += 1
                print(f"call failed: {way} {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
                if late > 1 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                    break
                time.sleep(20)
    print("| | asks | tokens in | known from before, each | more than half known | first word, s | the whole, s |\n|---|---:|---:|---|---:|---:|---:|")
    out = {}
    for way in WAYS:
        its = rows[way]
        if its:
            out[way] = sum((one[1] or 0) * 2 > one[0] for one in its)
            print(f"| {way} | {len(its)} | {how_large.middle([one[0] for one in its])} | {' '.join('not told' if one[1] is None else str(one[1]) for one in its)} | {out[way]} | {how_large.middle([one[2] for one in its]):.2f} | {how_large.middle([one[3] for one in its]):.2f} |")
    return out


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--rounds", type=int, default=6)
    given.add_argument("--blocks", action="store_true")
    given.add_argument("--short", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        made = [{320: "a" * n, 800: "b" * n} for n in range(1, 11)]
        assert [len(asked(way, 3, made)[-1]["content"]) for way in ("one", "ten", "apart", "first")] == [2, 11, 10, 2] and len(asked("apart", 3, made)) == 3
        assert asked("words", 1, made)[0] == asked("ten", 2, made)[0] and asked("words", 1, made)[1] != asked("words", 2, made)[1]
        out = run(made, 2, lambda messages: (9_000, 8_000 if isinstance(messages[-1]["content"], str) else 0, 0.4, 1.0))
        assert out == {"words": 2, "one": 0, "ten": 0, "apart": 0, "first": 0, "after": 2}, out
        got = blocks(made, 2, lambda messages: (9_000, None, 0.4, 1.0))
        assert list(got) == list(BLOCKS) and asked("same one", 1, made) == asked("same one", 2, made) and asked("question", 1, made)[0] == asked("one", 1, made)[0], got
        got = blocks(made, 2, lambda messages: (9_000, None, 0.4, 1.0), SHORT)
        assert list(got) == list(SHORT) and asked("short ten", 3, made)[1:] == asked("ten", 3, made)[1:] and len(asked("short one", 3, made)[0]["content"]) < 100, got
        return print("ok")
    photos = [one for one in json.loads((how_large.HERE.parents[1] / "see-count/questions.json").read_text(encoding="utf-8")) if one["kind"] == "doing" and one["people"]]
    folder = pathlib.Path(tempfile.mkdtemp(prefix="known-before-"))
    made = [{size: base64.b64encode(pictures.as_the_lamp_sees(one, folder, longest=size)[0]).decode() for size in (320, 800)} for one in photos]
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    return blocks(made, given.rounds, ways=SHORT if given.short else BLOCKS) if given.blocks or given.short else run(made, given.rounds)


if __name__ == "__main__":
    main()
