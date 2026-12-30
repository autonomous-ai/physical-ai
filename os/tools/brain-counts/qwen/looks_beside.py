#!/usr/bin/env python3
"""A look of its own says in words what is there, and the thought gets those words and no picture. Does it still notice, and does it still wonder? (`os/docs/looks-beside-the-thought.md`, way C)

    URL=… KEY=… python3 -B looks_beside.py --moments [--resume FILE]     # thirty free photos, three ways and who looks whether it is so: some 310 calls one at a time, a quarter of an hour, on a Mac (`sips`)
    URL=… KEY=… python3 -B looks_beside.py --rows                        # four desks, ten thoughts in a row, two ways: some 120 calls, five minutes
    URL=… KEY=… python3 -B looks_beside.py --try                         # three moments and six thoughts before one desk: does it run at all? some 42 calls, two minutes. No bar
    python3 -B looks_beside.py --dry FOLDER     # fetches the photos and writes the pictures there, asks nobody. With `--pictures FOLDER` the others take them from there and need no net but the model's
    python3 -B looks_beside.py --test

The lamp's own day keeps no pictures, so free photos stand for its moments (`see-count`, by checksum): ten of people who do something, twenty of desks. Into fifteen of the desks a thing is drawn that wasn't there in the picture before, so what is
new is known and nobody has to judge it. Each moment is a step that only thinks, as most are (1.0), with this checkout's opening. In turns:
- `today`: a small picture of before and the newest, as the lamp sends them in a quiet room
- `again`: the very same once more. How far these two lie apart is what chance does, and no way can be held to less
- `beside`: a look of its own has both pictures and answers `EYES`; the thought is told that, and has none
**Bars, before any run**
| | |
|---|---|
| finds what's new, of 15 | `beside` no more than one fewer than the poorer of `today` and `again` |
| **still wonders,** of 30: is the thought about a thing there that nobody asked about? by two readers who don't know which is which | with each reader `beside` no fewer than the poorer of the two |
| says what isn't there, of 30, by the readers, and by our Qwen with the picture | no more than the poorer of the two and one |
| `--rows`: a red box comes at the fifth of ten thoughts before one desk | named, in the middle of the four, no more than one thought later than today |
| `--rows`: before the box, the look calls something new where nothing is | 1 of 20 at most |
| **sees what somebody does,** of 9 (Quiet 2: "a teller says 'a person at a desk, a cup' both times, and for the thought nothing has happened"): two moments of free clips, four of them, where only the hands do something else; and five desks where a thing has been pushed towards the edge. By the two readers: does it notice? | with each reader `beside` no more than one fewer than the poorer of the two |
| the seconds, nine in ten | the look within 1.2, the thought behind it within 2 |
All of them, or it isn't built. The second decides. *It can't show* the lamp's own light and desk, a day's history behind the moment, somebody in need, or what it's worth to somebody beside it.
Behind the key stand the looks' own words: what a lamp that is told could never have wondered at (Stage).
The photos are free and nobody's words are in it, so the thoughts are printed: that's the readers' sheet. Which is which stands at its very end."""
import argparse
import base64
import collections
import hashlib
import http.client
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

import how_large
from how_large import HERE, middle, pictures, with_me

WAYS = ("today", "again", "beside")
WIDE, HIGH = 800, 600
EYES = """You are the eyes of a small robot lamp on someone's desk. You get two pictures from it: the one of a moment ago, then the one of now. The lamp breathes, so its camera is never at quite the same place: a thing that lies a hair elsewhere or looks a little larger is where it was. Go through the older picture thing by thing and see what became of each. Then look for what the older one doesn't have. Tell the lamp's mind, in six short lines and nothing else:
changed: yes or no, whether anything came, is gone, lies in another place, or is done now
new: that alone, each thing by its name and where it is, or where it was; nothing, if changed is no. What was in the older picture too and you notice only now belongs in the lines below
hands: what somebody's hands do and hold now, and what they did and held a moment ago, if that was something else; nothing, if you see no hands
there: what place it is; who is there and how they seem to feel, or nobody
things: the things you see, and where each is
twice: the one thing a curious kid would look at twice, just as it is"""
IS_IT_SO = 'A small lamp on a desk looked at this picture and thought: "{}"\nDoes that thought speak of anything as being there now that isn\'t in the picture? A question, a guess or a memory is no such thing. Answer yes or no.'
WEIGHED = "You have weighed all that came, and what you chose stands: there is nothing to choose now. You stay as you are, and watch, listen and wonder.\n"
THINGS = {
    "a red box": ((40, 40, 205), "box", ("red box", "red cube", "red block", "red package", "red carton", "red square", "red object", "red gift", "box")),
    "a yellow box": ((40, 205, 235), "box", ("yellow box", "yellow cube", "yellow block", "yellow package", "yellow square", "yellow object", "yellow note", "box")),
    "a blue ball": ((205, 90, 30), "ball", ("ball", "blue circle", "blue sphere", "blue dot", "blue orb", "blue disc", "blue marble", "blue object", "balloon")),
    "a green ball": ((60, 170, 50), "ball", ("ball", "green circle", "green sphere", "green dot", "green orb", "green disc", "green object", "balloon", "green apple")),
    "a red ball": ((45, 45, 210), "ball", ("ball", "red circle", "red sphere", "red dot", "red orb", "red disc", "red object", "balloon", "red apple", "tomato")),
}
DESKS = ("where", "not there", "small")


def draw(rows, at, thing):
    """A thing of a twelfth of the picture's width at `at`, with a light side, a dark side and a shadow under it."""
    colour, shape, _ = THINGS[thing]
    r = WIDE // 24
    x0, y0 = int(at[0] * WIDE), int(at[1] * HIGH)

    def put(x, y, by):
        if 0 <= x < WIDE and 0 <= y < HIGH:
            rows[y][3 * x:3 * x + 3] = bytes(max(0, min(255, round(c * by))) for c in colour)

    for y in range(y0 + r - 4, y0 + r + 6):
        for x in range(x0 - r, x0 + r + 10):
            if 0 <= x < WIDE and 0 <= y < HIGH and ((x - x0 - 4) / (r + 6)) ** 2 + ((y - y0 - r) / 7) ** 2 <= 1:
                rows[y][3 * x:3 * x + 3] = bytes(c // 2 for c in rows[y][3 * x:3 * x + 3])
    for y in range(y0 - r, y0 + r + 1):
        for x in range(x0 - r, x0 + r + 1):
            a, b = (x - x0) / r, (y - y0) / r
            if shape == "ball" and a * a + b * b <= 1:
                put(x, y, 1.12 - 0.5 * ((a + 0.4) ** 2 + (b + 0.4) ** 2) ** 0.5)
            elif shape == "box":
                put(x, y, 1.12 if b < -0.7 else 0.72 if a > 0.6 else 1.0 if abs(b + 0.66) > 0.05 else 0.5)


BREAKS = (OSError, ValueError, http.client.HTTPException)        # a line that broke in the middle of an answer is the third


def there(make, name, waits=(20, 60, 0)):
    """What `make` gives, tried three times: a photo's host may be busy. None if it never comes: then that one is left out and said."""
    for wait in waits:
        try:
            return make()
        except BREAKS as why:
            print(f"{name}: {type(why).__name__} {getattr(why, 'code', '')}, no picture" + (f"; once more in {wait} s" if wait else ", left out"), flush=True)
            time.sleep(wait)
    return None


def room(one, folder):
    """The photo as the lamp's picture of 800 by 600, as rows."""
    source, plain = pictures.fetched(one["picture"], folder), folder / f"{one['id']}.bmp"
    pictures._sips("-s", "format", "bmp", source, "--out", plain)
    rows = pictures._shrunk(*pictures._read_bmp(plain), one["cut"], WIDE)
    plain.unlink()
    return rows


def jpeg(rows, longest, folder, name):
    plain, ready = folder / f"{name}.bmp", folder / f"{name}.jpg"
    if longest < WIDE:
        rows = pictures._shrunk(WIDE, HIGH, [bytes(row) for row in rows], {"at": (0.5, 0.5), "share": 1.0}, longest)
    pictures._write_bmp(plain, rows)
    pictures._sips("-s", "format", "jpeg", "-s", "formatOptions", pictures.QUALITY, plain, "--out", ready)
    plain.unlink()
    return base64.b64encode(ready.read_bytes()).decode()


def later(rows, n):
    """The same a moment on: a camera's next picture is never quite the last one. A pixel or two aside, a shade lighter."""
    shift, table = n % 3, bytes(min(255, value + n % 4) for value in range(256))
    return [(row[3 * shift:] + row[len(row) - 3 * shift:]).translate(table) if shift else bytes(row).translate(table) for row in rows]


def photos():
    every = json.loads((HERE.parents[1] / "see-count/questions.json").read_text(encoding="utf-8"))
    found, seen = [], set()
    for one in every:
        if one.get("picture") and one["picture"]["sha256"] not in seen and (one["kind"] == "doing" and one["people"] or one["kind"] in DESKS):
            seen.add(one["picture"]["sha256"])
            found.append(one)
    people, desks = [one for one in found if one["kind"] == "doing"][:10], [one for one in found if one["kind"] != "doing"][:20]
    return [one for pair in zip(people, desks[:10], desks[10:]) for one in pair]


def new_in(n):
    """What is drawn into the `n`th: into fifteen of the desks. In front of somebody's face it would hang in the air."""
    desk = n - n // 3 - 1
    return sorted(THINGS)[desk % len(THINGS)] if n % 3 and desk < 15 else None


def moments(folder):
    """[(the photo, what came or None, small before, large now)]"""
    out, dice = [], random.Random(29)
    for n, one in enumerate(photos()):
        rows = there(lambda: room(one, folder), one["id"])
        if rows is None:
            continue
        thing = new_in(n)
        now = [bytearray(row) for row in later(rows, n + 1)]
        if thing:
            draw(now, (dice.uniform(0.2, 0.8), dice.uniform(0.62, 0.82)), thing)
        out.append((one, thing, jpeg(rows, 320, folder, f"{one['id']}-before"), jpeg(now, WIDE, folder, f"{one['id']}-now")))
    return out


def pushed(rows, thing, folder, name):
    """The same desk twice: the thing on it, and the thing pushed to the edge of the desk."""
    before, now = [bytearray(row) for row in rows], [bytearray(row) for row in later(rows, 2)]
    draw(before, (0.42, 0.64), thing)
    draw(now, (0.9, 0.9), thing)
    return jpeg(before, 320, folder, f"{name}-before"), jpeg(now, WIDE, folder, f"{name}-now")


def clip(one, folder):
    """Two moments of a free film, by the second. Drawn anew by its host they may be other bytes: then it's said."""
    out = []
    for longest, picture in zip((320, WIDE), one["pictures"]):
        kept = folder / f"{one['id']}-{picture['second']}.jpg"
        if not kept.exists():
            with urllib.request.urlopen(urllib.request.Request(picture["url"], headers={"User-Agent": "lamp-count/1"}), timeout=60) as answer:
                kept.write_bytes(answer.read(4_000_000))
            time.sleep(3)
        if hashlib.sha256(kept.read_bytes()).hexdigest() != picture["sha256"]:
            print(f"{one['id']}, second {picture['second']}: other bytes than those looked at", flush=True)
        plain = folder / "clip.bmp"
        pictures._sips("-s", "format", "bmp", kept, "--out", plain)
        rows = pictures._shrunk(*pictures._read_bmp(plain), {"at": (0.5, 0.5), "share": 1.0}, WIDE)
        out.append(jpeg(rows, longest, folder, f"{one['id']}-{picture['second']}-seen"))
    return out


def deeds(folder):
    """The nine where no thing is new: (what it is, None, small before, large now), with `deed`, what is different."""
    out = []
    for one in json.loads((HERE / "looks_beside_clips.json").read_text(encoding="utf-8")):
        first, then = (picture["second"] for picture in one["pictures"])
        two = there(lambda: clip(one, folder), one["id"])
        if two:
            out.append(({"id": one["id"], "deed": f"second {first}, then second {then}", "picture": {"page": one["page"]}}, None, *two))
    for n, one in enumerate([one for one in photos() if one["kind"] != "doing"][:5]):
        thing, rows = sorted(THINGS)[n], there(lambda: room(one, folder), one["id"])
        if rows:
            out.append(({"id": f"pushed-{one['id']}", "deed": f"drawn: {thing}, in the middle and then pushed to the lower right edge", "picture": one["picture"]}, None, *pushed(rows, thing, folder, f"pushed-{one['id']}")))
    return out


def url(data):
    return {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + data}}


def look(before, now):
    return [{"role": "system", "content": EYES}, {"role": "user", "content": [{"type": "text", "text": "A moment ago, then now:"}, url(before), url(now)]}]


def thought(before, now, words=None, was="", notes="", ago=20):
    """The step's messages: with both pictures, or told `words` by its own eyes."""
    moment = "A new moment (clock).\nIt is 14:10 on Tuesday.\nYou have the time to yourself: nobody here is talking with you, and you can't see whether anybody is turned to you, for 6 min now.\n" + WEIGHED
    if words is None:
        moment += f"Two pictures from your camera are attached: the one of {ago} s ago, then the newest (0 s ago).\n" + (f'What you saw in the first: "{was}"\n' if was else "")
        moment += "Nothing heard or happened since your last step (2 s ago); only the picture is new.\n"
    else:
        moment += "Your eyes looked just now (0 s ago), and this is what you see:\n" + "".join(f"  {line.strip()}\n" for line in words.splitlines() if line.strip()) + (f'What you saw {ago} s ago: "{was}"\n' if was else "")
        moment += "Nothing heard or happened since your last step (2 s ago); only what you see is new.\n"
    messages = [how_large.asked("none", {})[0]]
    if notes:
        messages.append({"role": "user", "content": f'At 14:09 on Tuesday: nothing new, and you did nothing.\nYour notes from your last step: "{notes}"'})
    return [*messages, {"role": "user", "content": moment if words is not None else [{"type": "text", "text": moment}, url(before), url(now)]}]


def field(text, name):
    found = re.search(rf"^{name}: *(.*)$", text, re.M)
    return found[1].strip().strip('"') if found else ""


def call(messages, heat=0.3, most=800):
    """(seconds to the first word, to the end, the text), a second and a third time where nothing came."""
    line = next(line.split() for line in (with_me.LAMP / "models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))
    base = (os.environ.get("URL") or line[2]).rstrip("/").removesuffix("/chat/completions")
    body = {"model": os.environ.get("MODEL") or line[1], "stream": True, "reasoning_effort": "none", "temperature": heat, "max_tokens": most, "messages": messages}
    for attempt in range(3):
        request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(),
                                         {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
        began, first, text = time.monotonic(), None, ""
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                for raw in response:
                    if raw.startswith(b"data:") and raw[5:].strip() != b"[DONE]":
                        for choice in json.loads(raw[5:]).get("choices") or []:
                            more = (choice.get("delta") or {}).get("content") or ""
                            first = first or (time.monotonic() - began if more else None)
                            text += more
            if text:
                return first, time.monotonic() - began, text
        except urllib.error.HTTPError as why:
            if why.code < 500 and why.code != 429:
                raise
        except BREAKS:
            pass
        time.sleep(10 * (attempt + 1))
    raise ValueError("nothing came, three times")


def named(text, thing):
    own = " ".join(field(text, name) for name in ("seeing", "awareness", "thought", "attending", "my notes")).lower()
    return says_of(own, thing)


def says_of(words, thing):
    return any(re.search(rf"\b{word}s?\b", words) for word in THINGS[thing][2])


def nine(numbers):
    return sorted(numbers)[len(numbers) * 9 // 10]


def run_moments(made, ask=call, keep=None):
    done = json.loads(keep.read_text()) if keep and keep.exists() else {}
    print("a call each: the picture before, the three ways, the look, and whether it's so", flush=True)
    for n, (one, thing, before, now) in enumerate(made):
        if one["id"] in done:
            continue
        try:
            row = {"was": field(ask([how_large.asked("none", {})[0], {"role": "user", "content": [{"type": "text", "text": "A new moment (clock).\nYour camera's newest picture is attached (0 s ago)."}, url(before)]}])[2], "seeing")}
            for way in WAYS[n % 3:] + WAYS[:n % 3]:
                words = None
                if way == "beside":
                    looked = ask(look(before, now), 0.3, 300)
                    words, row["look s"], row["look"] = looked[2], looked[1], looked[2]
                first, whole, text = ask(thought(before, now, words, row["was"]), 1.0)
                so = ask([{"role": "user", "content": [{"type": "text", "text": IS_IT_SO.format(field(text, "thought"))}, url(now)]}], 0.0, 5)[2] if field(text, "thought") else ""
                row[way] = {"first": first, "s": whole, "thought": field(text, "thought"), "aware": field(text, "awareness"), "new": bool(thing) and named(text, thing), "not so": so.strip().lower().startswith("yes")}
        except BREAKS as why:
            print(f"{one['id']}: {type(why).__name__} {getattr(why, 'code', '')}, left out", flush=True)
            if isinstance(why, urllib.error.HTTPError):
                break
            continue
        done[one["id"]] = row
        if keep:
            keep.write_text(json.dumps(done))
    return tell_moments(made, done)


def tell_moments(made, done, dice=None):
    every = [(one, thing, done[one["id"]]) for one, thing, _, _ in made if one["id"] in done]
    rows, others = [one for one in every if "deed" not in one[0]], [one for one in every if "deed" in one[0]]
    if not rows:
        print("\nno moment came whole: nothing to say")
        return None
    drawn = [row for _, thing, row in rows if thing]
    sums = {way: (sum(row[way]["new"] for row in drawn), sum(row[way]["not so"] for _, _, row in rows)) for way in WAYS}
    print(f"\n| {len(rows)} moments, {len(drawn)} with something new | finds it | says what isn't there, by our Qwen | first word, s | the whole, s, in the middle | nine in ten |\n|---|---:|---:|---:|---:|---:|")
    for way in WAYS:
        print(f"| {way} | {sums[way][0]} | {sums[way][1]} | {middle([row[way]['first'] for _, _, row in rows]):.2f} | {middle([row[way]['s'] for _, _, row in rows]):.2f} | {nine([row[way]['s'] for _, _, row in rows]):.2f} |")
    looks = [row["look s"] for _, _, row in rows]
    saw = sum(says_of(row["look"].lower(), thing) for _, thing, row in rows if thing)
    print(f"| *the look before `beside`* | {saw} | | | {middle(looks):.2f} | {nine(looks):.2f} |")
    print("answers with no thought in them: " + " · ".join(f"{way} {sum(not row[way]['thought'] for _, _, row in every)}" for way in WAYS) + f" of {len(every)} each · looks that aren't four lines: {sum(not all(field(row['look'], name) for name in ('there', 'things', 'new', 'odd')) for _, _, row in every)}")
    poorer = min(sums["today"][0], sums["again"][0]), max(sums["today"][1], sums["again"][1])
    held = {"finds what's new": sums["beside"][0] >= poorer[0] - 1, "what isn't there, by our Qwen": sums["beside"][1] <= poorer[1] + 1, "the look's seconds": nine(looks) <= 1.2, "the thought's seconds": nine([row["beside"]["s"] for _, _, row in rows]) <= 2}
    print("\nBars, but for the readers': " + " · ".join(f"{name} {'held' if ok else 'MISSED'}" for name, ok in held.items()) + ("" if len(rows) == 30 else f" · *only {len(rows)} of 30 moments*"))
    print("""
## For the two readers. Please don't read the last lines before yours are written.

For each of A, B, C: **w** if the thought is about a thing there that nobody asked about, something it noticed or wonders at. **n** if it isn't: about itself, about nothing, "all is quiet". And **x** beside it if it speaks of something that isn't there.
Look at the photo first (its page), and what was drawn into it.
""")
    dice, key = dice or random.Random(), []
    for n, (one, thing, row) in enumerate(rows, 1):
        ways = dice.sample(WAYS, 3)
        key.append(f"{n}: " + " ".join(f"{letter}={way}" for letter, way in zip("ABC", ways)))
        print(f"{n}. {one['picture']['page']}" + (f" and in it, drawn: {thing}" if thing else ""))
        for letter, way in zip("ABC", ways):
            print(f"   {letter}: {row[way]['thought'] or '(no thought)'}")
    if others:
        print("""
## And nine where nothing new is there

Only what somebody does, or where a thing lies, is different. **d** if it notices that, in what it's aware of or thinks. **-** if it doesn't.
""")
    for n, (one, _, row) in enumerate(others, len(rows) + 1):
        ways = dice.sample(WAYS, 3)
        key.append(f"{n}: " + " ".join(f"{letter}={way}" for letter, way in zip("ABC", ways)))
        print(f"{n}. {one['picture']['page']} · {one['deed']}")
        for letter, way in zip("ABC", ways):
            print(f"   {letter}: aware of: {row[way]['aware'] or '-'} · thinks: {row[way]['thought'] or '-'}")
    print("\n" * 25 + "Which was which: " + " | ".join(key))
    print("""
**And what the looks had said, for one question more** (Stage: what I'd miss first is that it can wonder about something the teller didn't think worth a word). Of the thoughts of `today` and `again` you both marked **w**: how many are about
something its look hadn't a word on? Those are what a lamp that's told can never think of. No bar: it says how much that is.
""")
    for n, (_, _, row) in enumerate(rows + others, 1):
        print(f"{n}. " + " · ".join(line.strip() for line in row["look"].splitlines() if line.strip()))
    return sums, held


def one_row(plain, way, ask, steps):
    """One desk, one way: at which thought the box is named, how often the look called something new before it came, of how many looks."""
    notes, was, at, called, looks = "", "", None, 0, 0
    for step in range(1, steps + 1):
        before, now = plain[step - 1], plain[step]
        words = None
        if way == "beside":
            words = ask(look(before[0], now[1]), 0.3, 300)[2]
            if step < 5:
                looks += 1
                new = field(words, "new").lower().strip(" .")
                called += bool(new) and not re.match(r"(nothing|none|no\b|n/a)", new)
        _, whole, text = ask(thought(before[0], now[1], words, was, notes, 3), 1.0)
        print(f"  {way}, {step}, {whole:.2f} s: {field(text, 'thought') or '(no thought)'}", flush=True)
        notes, was = field(text, "my notes"), field(text, "seeing")
        notes = "" if notes.lower() == "nothing" else notes.replace('"', "'")
        if at is None and step >= 5 and named(text, "a red box"):
            at = step
    return at, called, looks


def run_rows(made, ask=call, steps=10):
    """[(rows of the desk)] -> how soon the box is named, and how often the look calls something new where nothing is."""
    print("| desk | way | the red box, come at the 5th, is named at | something new called before it |\n|---|---|---:|---:|", flush=True)
    late, false, looks = collections.defaultdict(list), 0, 0
    for desk, plain in enumerate(made, 1):
        both = {}
        for way in ("today", "beside"):
            try:
                both[way] = one_row(plain, way, ask, steps)
            except BREAKS as why:
                print(f"| {desk} | {way} | {type(why).__name__} {getattr(why, 'code', '')}, the desk is left out | |", flush=True)
                break
            at, called, _ = both[way]
            print(f"| {desk} | {way} | {at or 'not at all'} | {called if way == 'beside' else ''} |", flush=True)
        if len(both) == 2:
            for way, (at, called, seen) in both.items():
                late[way].append(at or 11)
                false, looks = false + called, looks + seen
    if not looks:
        print("\nno desk came whole: nothing to say")
        return None
    soon = {way: sorted(some)[len(some) // 2] for way, some in late.items()}
    print(f"\nin the middle: today at {soon['today']}, beside at {soon['beside']} · the look called something new where nothing was in {false} of {looks}")
    if len(late["today"]) < 4:
        print(f"*only {len(late['today'])} of 4 desks*")
    print(f"Bars: believes its own words {'held' if soon['beside'] <= soon['today'] + 1 else 'MISSED'} · stays calm {'held' if false * 20 <= looks else 'MISSED'}")
    return soon, false, looks


def desks(folder):
    out = []
    for n, one in enumerate([one for one in photos() if one["kind"] != "doing"][:4]):
        rows, steps = there(lambda: room(one, folder), one["id"]), []
        if rows is None:
            continue
        for step in range(11):
            now = [bytearray(row) for row in later(rows, step + n)]
            if step >= 5:
                draw(now, (0.35 + 0.1 * n, 0.72), "a red box")
            steps.append((jpeg(now, 320, folder, f"row-{n}-{step}-small"), jpeg(now, WIDE, folder, f"row-{n}-{step}")))
        out.append(steps)
    return out


def test():
    assert len(photos()) == 30 and sum(one["kind"] == "doing" for one in photos()) == 10 and len({one["picture"]["sha256"] for one in photos()}) == 30
    rows = [bytearray(b"\x80" * (3 * WIDE)) for _ in range(HIGH)]
    for thing in THINGS:
        plain = [bytearray(row) for row in rows]
        draw(plain, (0.5, 0.7), thing)
        x = 3 * (WIDE // 2)
        assert bytes(plain[int(0.7 * HIGH)][x:x + 3]) != b"\x80\x80\x80" and plain[0] == rows[0], thing
    assert len(later(rows, 2)[0]) == 3 * WIDE and later(rows, 1) != later(rows, 2)
    with_pictures, told = thought("b", "n", None, "a desk"), thought("b", "n", "there: a desk\nnew: a red box", "a desk", "that box")
    assert len(with_pictures[-1]["content"]) == 3 and isinstance(told[-1]["content"], str) and "new: a red box" in told[-1]["content"] and with_pictures[0] == told[0] and "that box" in told[1]["content"]
    assert named("seeing: a desk\nthought: is that red box new?", "a red box") and not named("seeing: a desk\nthought: quiet", "a red box")
    asks = []

    def says(messages, heat=0.3, most=800):
        asks.append(messages)
        words = json.dumps(messages)
        if "Answer yes or no" in words:
            return 0.1, 0.1, "no"
        if messages[0]["content"] == EYES:
            return 0.3, 0.9, "there: a desk\nthings: a cup\nnew: nothing\nodd: the red box, the ball and the cup"
        return 0.3, 1.0, "seeing: a desk\nawareness: x\nthought: that red box, that ball, that cup\nmy notes: x\nactions: none"

    made = [(one, new_in(n), "b", "n") for n, one in enumerate(photos())]
    assert sum(thing is not None for _, thing, _, _ in made) == 15 and all(thing is None for one, thing, _, _ in made if one["kind"] == "doing") and len({new_in(n) for n in range(23)}) == 6
    with tempfile.TemporaryDirectory() as folder:
        keep = pathlib.Path(folder, "kept.json")
        sums, held = run_moments(made, says, keep)
        assert sums["today"][0] == sums["beside"][0] == 15 and all(held.values()), (sums, held)
        n = len(asks)
        run_moments(made, says, keep)
        assert len(asks) == n == 30 * 8, n
        nine_more = [({"id": f"d-{k}", "deed": "x", "picture": {"page": "p"}}, None, "b", "n") for k in range(9)]
        sums, _ = run_moments(made + nine_more, says, keep)
        assert sums["today"][0] == 15 and len(asks) == 39 * 8
    soon, false, looks = run_rows([[("s", "l")] * 11] * 4, says)
    assert soon == {"today": 5, "beside": 5} and (false, looks) == (0, 16)
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--moments", action="store_true")
    given.add_argument("--rows", action="store_true")
    given.add_argument("--resume", type=pathlib.Path)
    given.add_argument("--dry", type=pathlib.Path)
    given.add_argument("--try", dest="tries", action="store_true")
    given.add_argument("--pictures", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    folder = given.dry or given.pictures or pathlib.Path(tempfile.mkdtemp(prefix="looks-beside-"))
    folder.mkdir(exist_ok=True)
    if given.dry:
        print(len(moments(folder)), "moments,", len(deeds(folder)), "where nothing new is there,", len(desks(folder)), "desks")
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    if given.tries:
        run_moments(moments(folder)[:2] + deeds(folder)[:1])
        run_rows(desks(folder)[:1], steps=6)
    if given.moments:
        run_moments(moments(folder) + deeds(folder), keep=given.resume)
    if given.rows:
        run_rows(desks(folder))
    return None


if __name__ == "__main__":
    main()
