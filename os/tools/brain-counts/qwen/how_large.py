#!/usr/bin/env python3
"""What does the size of its newest picture cost a thought, and what does it see less of in a small one?

    URL=… KEY=… python3 -B how_large.py [--rounds 2]     # ten free photos, five ways: 100 calls, three to five minutes, on a Mac (`sips`)
    python3 -B how_large.py --dry        # fetches and makes the pictures, asks nobody
    python3 -B how_large.py --test

A step is sent its newest picture 800 pixels wide (`glimpse::NEWEST`), as at 320 the model couldn't say where a thing is. That is asked by itself since (`find.rs`), with the same large picture; the step is still sent it.
By day the whole answer took 2.0 s with one or two pictures and 1.5 with none (28 Dec), and 5 of 100 were there within two seconds.

Each of see-count's photos of somebody who does something, with a step's own opening (this checkout's lines) and a plain moment, in turns:
- `none`: no picture · `320`, `512`, `800`: the newest alone in that size · `two`: 800 with one of 320 before it, as today in a quiet room
Printed: the seconds to the first word and to the whole answer, the tokens in and out, the bytes sent, and in how many the record says what they do (`right`, the photo's own words).
**Bars, before any run,** for a smaller one: the whole answer sooner than at 800 by 0.3 s or more in the middle, and what they do named no less often than at 800, less 1 of 20. Both, or nothing is built.
*It can't show* the lamp's own way to the model, which is slower for more bytes, nor a dim room.
**Read, 29 Dec 04:05: missed, and nothing is built.** The whole after 1.18 s at 320, 1.16 at 512, 1.47 at 800, but 1.23 with 320 and 800 together, as it is today: most of the 1.47 was chance. 0.72 with none. On the lamp today's form takes 2.0: `where_the_time_goes.py`."""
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

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "with-me"), str(HERE.parents[1] / "see-count")]
import pictures  # noqa: E402
import with_me  # noqa: E402

WAYS = {"none": (), "320": (320,), "512": (512,), "800": (800,), "two": (320, 800)}
SIZES = (320, 512, 800)
MOMENT = ("A new moment (clock).\nIt is 14:10 on Tuesday.\nThe picture: {{\"people_in_view\":1,\"facing_lamp\":0,\"conversation_open\":false,\"room\":\"quiet\"}}\n{shown}\n"
          "Nothing heard or happened since your last step (2 s ago); only the picture is new.")
SHOWN = {"none": "No picture from your camera comes with this moment.", "two": "Two pictures from your camera are attached: the one of 40 s ago, then the newest (0 s ago)."}


def asked(way, made):
    texts = with_me.texts(with_me.LAMP / "thought")
    words = MOMENT.format(shown=SHOWN.get(way, "Your camera's newest picture is attached (0 s ago)."))
    content = [{"type": "text", "text": words}] + [{"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + made[size]}} for size in WAYS[way]]
    return [{"role": "system", "content": texts["character"] + "\n" + texts["steps"] + "\n\n" + texts["manners"] + "\n\n" + texts["record"]}, {"role": "user", "content": content}]


def call(messages):
    """As the stream asks, piece by piece: (seconds to the first word, to the end, tokens in, tokens out, the text)."""
    line = next(line.split() for line in (with_me.LAMP / "models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))
    base = (os.environ.get("URL") or line[2]).rstrip("/").removesuffix("/chat/completions")
    body = {"model": os.environ.get("MODEL") or line[1], "stream": True, "stream_options": {"include_usage": True}, "reasoning_effort": "none", "temperature": 0.3, "max_tokens": 800, "messages": messages}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    began, first, text, usage = time.monotonic(), None, "", {}
    with urllib.request.urlopen(request, timeout=60) as response:
        for raw in response:
            if not raw.startswith(b"data:") or raw[5:].strip() == b"[DONE]":
                continue
            piece = json.loads(raw[5:])
            usage = piece.get("usage") or usage
            for choice in piece.get("choices") or []:
                more = (choice.get("delta") or {}).get("content") or ""
                first = first or (time.monotonic() - began if more else None)
                text += more
    return first or 0.0, time.monotonic() - began, usage.get("prompt_tokens", 0), usage.get("completion_tokens", 0), text


def middle(numbers):
    return sorted(numbers)[len(numbers) // 2]


def tell(rows, made):
    print("| | asked | first word, s | the whole, s | nine in ten | within 2 s | tokens in | out | KB sent | says what they do |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for way in WAYS:
        its = rows[way]
        if its:
            whole = [one[1] for one in its]
            kb = middle([sum(len(one[size]) for size in WAYS[way]) for one in made.values()]) / 1024
            print(f"| {way} | {len(its)} | {middle([one[0] for one in its]):.2f} | {middle(whole):.2f} | {sorted(whole)[len(whole) * 9 // 10]:.2f} | {sum(one <= 2 for one in whole)} | {middle([one[2] for one in its])} | {middle([one[3] for one in its])} "
                  f"| {kb:.0f} | {sum(one[5] for one in its)} |")


def run(photos, made, rounds, ask=call):
    rows, late = collections.defaultdict(list), 0
    try:
        ask(asked("none", next(iter(made.values()))))       # the first one warms the way up, and isn't counted
    except (OSError, ValueError) as why:
        sys.exit(f"ended: the first failed, {type(why).__name__} {getattr(why, 'code', '')}")
    for turn in range(rounds):
        for n, one in enumerate(photos):
            for at in range(len(WAYS)):
                way = list(WAYS)[(at + n + turn) % len(WAYS)]
                try:
                    got = ask(asked(way, made[one["id"]]))
                    late = 0
                except (OSError, ValueError) as why:
                    late += 1
                    print(f"call failed: {way} {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
                    if late > 1 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                        return tell(rows, made)
                    time.sleep(20)
                    continue
                rows[way].append((*got, any(word.lower() in got[4].lower() for word in one["right"])))
    return tell(rows, made)


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--rounds", type=int, default=2)
    given.add_argument("--dry", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    photos = [one for one in json.loads((HERE.parents[1] / "see-count/questions.json").read_text(encoding="utf-8")) if one["kind"] == "doing" and one["people"]]
    if given.test:
        made = {one["id"]: {size: "x" * size for size in SIZES} for one in photos}
        two = asked("two", made[photos[0]["id"]])
        assert len(two[1]["content"]) == 3 and "Two pictures" in two[1]["content"][0]["text"] and len(asked("none", {})[1]["content"]) == 1
        run(photos, made, 1, lambda messages: (0.4, 1.0 + 0.1 * len(messages[1]["content"]), 9, 9, " ".join(photos[0]["right"])))
        return print("ok")
    folder, made = pathlib.Path(tempfile.mkdtemp(prefix="how-large-")), {}
    for one in photos:
        made[one["id"]] = {size: base64.b64encode(pictures.as_the_lamp_sees(one, folder, longest=size)[0]).decode() for size in SIZES}
    print(f"{len(made)} photos, made at " + ", ".join(f"{size}: {middle([len(one[size]) for one in made.values()]) // 1024} KB" for size in SIZES), flush=True)
    if given.dry:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    return run(photos, made, given.rounds)


if __name__ == "__main__":
    main()
