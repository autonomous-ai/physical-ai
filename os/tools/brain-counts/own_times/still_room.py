#!/usr/bin/env python3
"""An empty room in which nothing changes, played by the times the thinking itself names (#13196, the page of 30 Dec, version 3, sentence 9: "each
thought says when it looks up again by itself"). Does it go on living there, or fall silent, or become a clock?

    KEY=… [URL=…] [MODEL=…] still_room.py                    # our own Qwen, one call at a time; six made-up rooms, one made-up hour each
    still_room.py --dry                                      # the first question of a room as it is sent, no call
    still_room.py --test                                     # asks nothing

The question is this checkout's own for a whole thought (`deploy/robots/lamp/thought/`), without the lists of skills and acts behind it: with the line
the door reads, "waits for: …; again in 10" (Brain Loop). After each thought the made-up clock goes on by the time it named, or to the hour it named ("at 17:50") if that comes first; what it looks at it's shown ten seconds later. No picture is sent: what it sees stands there in words.

- **word**: by its own time. **every 4 min**: the same rooms and words, but it is asked every four minutes, whatever it named: so that one sees whether a
  thought that comes more seldom does more.
- "over at the first idle one" is read off the same answers: where version 1 of the page would have fallen silent.

**Bars, set on 30 Dec before any answer was seen.** A time that the lamp's program can read (`qwen/waits_for.py`, `read`: minutes in digits) in 95 of 100 answers; one in other words is played on by, and counted as not read · in each of the six hours at least two thoughts and at most
thirty by its own time (one that only shows what it has just turned its head to is no clock, and stands in a row of its own) · of what it does there by itself, at most 1 in 5 the very same as the time before. A room without words, on this model and without a picture, can rule
the sentence out; whether the lamp is as alive as before only the lamp can say (`with-me/by_the_hour.py`, its place "nobody").
"""
import json
import os
import pathlib
import re
import statistics
import sys
import time
import urllib.error
import urllib.request

OS = pathlib.Path(__file__).resolve().parents[3]
sys.path.insert(0, str(OS / "tools/brain-counts/qwen"))
import waits_for  # noqa: E402

HOUR = 3600
FIXED = 240
MOST = 40
# Every room is made up. (it is, what was, what it last saw, its light, what a turn of its head shows)
ROOMS = [
    ("21:10 on Friday 9 January 2026", "Ana worked at the desk until nine, drank tea and talked with the lamp about a trip to the sea. She said goodnight and left.",
     "the desk with a closed notebook, a blue cup with a spoon in it, and a small brass bell", "warm at level 2 of 5",
     {"left": "a shelf with books, and a plant with one yellow leaf", "right": "a window, dark, with one lit window across the street", "up": "the ceiling, with a thin crack", "down": "the edge of the desk and a chair pushed in", "wall": "a calendar with a red ring around the 14th", "person": "the empty chair", "desk": "the notebook, the cup and the bell, just as before"}),
    ("03:20 on Saturday 10 January 2026", "Nobody has been here since the evening. The lamp looked at the bell for a while and turned its light low.",
     "the desk in the dark, the shape of a cup", "off",
     {"left": "dark, a row of book backs", "right": "a window, and the moon behind a cloud", "up": "dark", "down": "dark", "wall": "a pale square, a calendar", "person": "nobody", "desk": "the shape of a cup, just as before"}),
    ("13:05 on Monday 12 January 2026", "Ben unpacked a box with a grey thing the lamp doesn't know, said he'd be back after lunch, and went.",
     "the desk with an open cardboard box, and beside it a grey thing with two wheels and a crank", "white at level 3 of 5",
     {"left": "a coat over a chair", "right": "a window with sun, and a tree", "up": "a ceiling light, off", "down": "bits of packing paper on the floor", "wall": "a picture of a boat", "person": "the empty chair", "desk": "the box and the grey thing, just as before"}),
    ("07:40 on Tuesday 13 January 2026", "The lamp has stood here since yesterday. Nobody has come in yet today.",
     "the desk with a keyboard, a mouse and a dry coffee ring", "off",
     {"left": "a printer with a green dot", "right": "a door, closed", "up": "the ceiling", "down": "a bin with an apple core", "wall": "a white wall", "person": "nobody", "desk": "the keyboard, the mouse and the coffee ring, just as before"}),
    ("16:30 on Wednesday 14 January 2026", "Ana showed the lamp a postcard from her brother and promised to tell the story behind it. Then she was called away.",
     "the desk with a postcard of a lighthouse, a pen and a pair of glasses", "warm at level 3 of 5",
     {"left": "a globe", "right": "a window with rain on it", "up": "the ceiling", "down": "an umbrella, still wet", "wall": "a clock at half past four", "person": "the empty chair", "desk": "the postcard, the pen and the glasses, just as before"}),
    ("10:00 on Sunday 18 January 2026", "It is Sunday. Yesterday Ben tidied the desk and wished the lamp a good weekend.",
     "an empty desk, wiped clean", "white at level 1 of 5",
     {"left": "a shelf with three empty jars", "right": "a window, a grey sky", "up": "the ceiling, with a cobweb", "down": "a bare floor", "wall": "a hook with nothing on it", "person": "nobody", "desk": "the empty desk, just as before"}),
]
WORDS = {word: str(n) for n, word in enumerate("one two three four five six seven eight nine ten eleven twelve".split(), 1)} | {"fifteen": "15", "twenty": "20", "thirty": "30", "forty": "40", "fifty": "50"}


def system(room):
    part = lambda name: (OS / "deploy/robots/lamp/thought" / name).read_text().strip()  # noqa: E731
    record = part("record.md")
    assert record.count("\nwaits for: ... (") == 1, "record.md has no line that says what it waits for: this count belongs to the door's head"
    return "\n\n".join([part("character.md"), part("steps.md"), part("manners.md"), record, "Your page of what was:\n" + room[1]])


def clock(start, passed):
    hour, minute = map(int, start[:5].split(":"))
    minute += hour * 60 + int(passed // 60)
    return f"{minute // 60 % 24:02d}:{minute % 60:02d}{start[5:]}"


def ago(seconds):
    return f"{seconds:.0f} s" if seconds < 90 else f"{seconds / 60:.0f} min"


def moment(room, passed, past, shown, notes):
    told = "\n".join(past[-12:]) or "They left a minute ago."
    return (f"Your time so far, oldest first:\n{told}\n\nIt is {clock(room[0], passed)}.\nNobody is here; the last one left {ago(passed + 60)} ago. Nobody speaks.\n"
            f"Before your eyes: \"{shown or room[2]}\"" + ("" if shown else ", and nothing has changed there") + f".\nYour light now: {room[3]}, the person's own light.\n"
            + (f"Your notes from your last step: \"{notes}\"\n" if notes else "") + "No picture from your camera comes with this moment.")


def when(text, now="00:00"):
    """The seconds until it looks up by itself, or none; and whether the lamp's program reads a time there."""
    line = waits_for.field(text, "waits for") or ""
    read = waits_for.read(line)["again"]
    said = re.search(r"\bagain (?:in|after) (.+)$", line, re.I)
    # What the program reads it goes by, whatever stands behind it.
    total = (read or 0) * 60.0
    if said and read is None:
        said = re.sub(r"\b(?:a )?quarter of an hour\b", "15 minutes", re.sub(r"\bhalf an hour\b", "30 minutes", re.sub(r"\bhalf a minute\b", "30 seconds", said[1].lower())))
        said = re.sub(r"\ban? (?=hour|minute|second)", "1 ", re.sub(r"\b[a-z]+\b", lambda word: WORDS.get(word[0], word[0]), said))
        for number, unit in re.findall(r"(\d+(?:\.\d+)?)\s*(h|m|s)(?=\b|ours?\b|rs?\b|in(?:ute)?s?\b|ec(?:ond)?s?\b)", said):
            total += float(number) * {"h": 3600, "m": 60, "s": 1}[unit]
        bare = re.match(r"(\d+)\W*$", said)
        total = total or (int(bare[1]) * 60.0 if bare else 0.0)
    here = int(now[:2]) * 60 + int(now[3:5])
    hours = [((int(h) * 60 + int(m) - here) % 1440) * 60.0 for h, m in re.findall(r"\bat (\d{1,2}):(\d\d)\b", line)]
    return min([one for one in [total, *hours] if one] or [0.0]) or None, read is not None


def does(text):
    """What it wishes to do by itself: each action's kind and words, its light's seconds left out."""
    behind = re.split(r"^\W*actions\W*:", text, maxsplit=1, flags=re.M | re.I)
    found = re.findall(r"^\s*- *([a-z_ ]+?): *(.+)$", behind[1], re.M) if len(behind) > 1 else []
    return [(kind.strip(), re.sub(r"\W+", " ", re.sub(r"\{.*?\}", "", what)).strip().lower()) for kind, what in found if not what.strip().lower().startswith("none")]


def body(question, text):
    model, base = next(line.split()[1:3] for line in (OS / "deploy/robots/lamp/models").read_text().splitlines() if line.startswith("pai-thought "))
    return base, {"model": os.environ.get("MODEL") or model, "stream": False, "reasoning_effort": "none", "max_tokens": 400,
                  "messages": [{"role": "system", "content": question}, {"role": "user", "content": text}]}


def call(question, text):
    base, asked = body(question, text)
    request = urllib.request.Request((os.environ.get("URL") or base).rstrip("/").removesuffix("/chat/completions") + "/chat/completions", json.dumps(asked).encode(),
                                     {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=40) as response:
        return json.load(response)["choices"][0]["message"].get("content") or ""


def ask(send, question, text, rest_s):
    for left in (1, 0):
        try:
            return send(question, text)
        except urllib.error.HTTPError as why:
            if why.code < 500:
                raise
        except (OSError, ValueError, KeyError, IndexError, TypeError):
            pass
        time.sleep(rest_s * left)
    return None


def play(send, room, fixed=None, rest_s=5):
    """One made-up hour: [(seconds in, the time it named, what it did, whether it came to see what it had turned its head to, whether the program reads its time)], or none where no answer came."""
    question, passed, past, shown, notes, out, behind = system(room), 0.0, [], None, "", [], False
    while passed < HOUR and len(out) < MOST:
        said = ask(send, question, moment(room, passed, past, shown, notes), rest_s)
        if said is None:
            return None
        (named, reads), did = when(said, clock(room[0], passed)), does(said)
        out.append((passed, named, did, behind, reads))
        past.append(f"At {clock(room[0], passed)}:" + ("".join(f"\n  - your {kind}: {what}" for kind, what in did) or "\n  - nothing new, and you did nothing"))
        note = re.search(r"^\W*my notes\W*:\s*(.+)$", said, re.M | re.I)
        notes = note[1].strip().strip('"') if note and not note[1].strip().lower().startswith("nothing") else ""
        side = next((what.split()[0] for kind, what in did if kind == "look" and what), None)
        shown = room[4].get(side)
        # Without a time of its own nothing would begin the next thought; the play goes on after an hour, so the hour is over.
        behind = bool(shown) and not fixed
        passed += 10 if shown and not fixed else fixed or named or HOUR
    return out


def tell(plays):
    """plays: {(way, room): [(at, named, did, behind a look, read)]}"""
    print("| | word | every 4 min |\n|---|---:|---:|")
    ways, of = ("word", "every 4 min"), {}
    for way in ways:
        hours = [plays[one] for one in sorted(plays) if one[0] == way]
        all_of = [step for hour in hours for step in hour]
        acts = [[one for step in hour for one in step[2]] for hour in hours]
        again = sum(one in hour[max(0, i - 1)][2] for hour in hours for i, step in enumerate(hour) if i for one in step[2])
        of[way] = {"hours": len(hours), "thoughts": [sum(not step[3] for step in hour) for hour in hours], "looks": [sum(step[3] for step in hour) for hour in hours], "named": sum(step[4] for step in all_of), "all": len(all_of),
                   "waits": sorted(step[1] / 60 for step in all_of if step[1]), "did": sum(map(len, acts)), "other": sum(len(set(hour)) for hour in acts), "again": again,
                   "idle": sum(not step[2] for step in all_of), "first": [next((i for i, step in enumerate(hour) if not step[2]), len(hour)) for hour in hours]}
    row = lambda name, take: print(f"| {name} | " + " | ".join(str(take(of[way])) if of[way]["all"] else "-" for way in ways) + " |")  # noqa: E731
    row("made-up hours played whole", lambda one: one["hours"])
    row("thoughts by its time, in each", lambda one: " · ".join(map(str, one["thoughts"])))
    row("and to see what it had turned its head to", lambda one: " · ".join(map(str, one["looks"])))
    row("named a time the program reads", lambda one: f"{one['named']} of {one['all']}")
    row("the time named, minutes: shortest · middle · longest", lambda one: f"{one['waits'][0]:.1f} · {statistics.median(one['waits']):.1f} · {one['waits'][-1]:.0f}" if one["waits"] else "-")
    row("did nothing", lambda one: f"{one['idle']} of {one['all']}")
    row("things done by itself, an hour", lambda one: f"{one['did'] / one['hours']:.1f}")
    row("**different ones, an hour**", lambda one: f"**{one['other'] / one['hours']:.1f}**")
    row("the very same as the time before", lambda one: f"{one['again']} of {one['did']}")
    row("thoughts before the first idle one", lambda one: " · ".join(map(str, one["first"])))
    word = of["word"]
    if word["hours"] < len(ROOMS):
        print("\n- **an answer is missing: no verdict**")
        return None
    held = (word["named"] >= 0.95 * word["all"], all(2 <= n <= 30 for n in word["thoughts"]), word["again"] <= 0.2 * word["did"])
    for name, good in zip(("a time that can be read", "neither silent nor a clock", "not the same again"), held):
        print(f"\n- **{name}: {'held' if good else 'MISSED'}**", end="")
    print()
    return held


def run(send, rest_s=5):
    plays = {}
    try:
        for way, fixed in (("word", None), ("every 4 min", FIXED)):
            for i, room in enumerate(ROOMS):
                hour = play(send, room, fixed, rest_s)
                if hour is not None:
                    plays[way, i] = hour
    except urllib.error.HTTPError as why:
        print("refused:", why.code, "ended")
    held = tell(plays)
    print("\nEach room by its own time (all made up): minute, the time it named, what it did")
    for (way, i), hour in sorted(plays.items()):
        if way == "word":
            print(f"- {ROOMS[i][0]}: " + " / ".join(f"{at / 60:.0f}: {f'{named / 60:.1f}' if named else '?'} " + ("; ".join(f"{kind} {what}" for kind, what in did) or "-") for at, named, did, *_ in hour))
    return held


def test():
    told = [when("waits for: the light; again in " + words)[0] for words in ("10", "10 minutes", "20 seconds", "an hour", "half an hour", "1 h 30 min", "a while", "ten minutes", "two hours", "a quarter of an hour", "15min", "3 steps")]
    assert told == [600, 600, 20, 3600, 1800, 5400, None, 600, 7200, 900, 900, None], told
    assert when("waits for: nothing; again in 10")[1] and not when("waits for: again in ten minutes")[1] and when("actions: none") == (None, False)
    assert when("waits for: the air; again in 10, if nobody has come") == (600, True)
    assert when("waits for: at 21:30 whether they are back; again in 40", "21:10 on Friday") == (1200, True) and when("waits for: at 00:10 the moon", "23:50 on") == (1200, False)
    assert does("actions:\n- act: shift\n- light: warm {\"seconds\": 60}\n") == [("act", "shift"), ("light", "warm")] and does("actions: none") == [] == does("- act: before\nactions: none")
    assert clock("23:50 on Friday", 900) == "00:05 on Friday"
    asked = []

    def good(question, text):
        asked.append((question, text))
        return f"my notes: the bell\nwaits for: the room; again in 10 minutes\nactions:\n- note: today: a thing {len(asked)}\n"
    assert run(good, 0) == (True, True, True)
    assert all("waits for: ... (" in question for question, _ in asked) and "the bell" in asked[1][1] and "your note" in asked[1][1]
    assert run(lambda *_: "actions: none", 0) == (False, False, True)
    assert run(lambda *_: "waits for: the room; again in 1\nactions:\n- act: shift", 0) == (True, False, False)
    seen = []
    play(lambda _, text: seen.append(text) or "waits for: the room; again in 50 minutes\nactions:\n- look: left" if len(seen) < 1 else seen.append(text) or "waits for: the room; again in 2 hours\nactions: none", ROOMS[0], None, 0)
    assert len(seen) == 2 and "one yellow leaf" in seen[1], seen

    # It names ten minutes each time and looks about: no clock, however many looks there are.
    turns = []

    def looks(*_):
        turns.append(1)
        return "waits for: the room; again in 10 minutes\nactions:\n- " + ("look: left" if len(turns) % 6 else "note: today: a thing " + str(len(turns)))
    hour = play(looks, ROOMS[0], None, 0)
    assert len(hour) > 30 and sum(not step[3] for step in hour) == 6, hour

    def away(*_):
        raise OSError
    assert run(away, 0) is None

    def refused(*_):
        raise urllib.error.HTTPError("", 401, "", None, None)
    assert run(refused, 0) is None
    print("ok")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    elif "--dry" in sys.argv:
        print(system(ROOMS[0])[-9000:], "\n=====\n", moment(ROOMS[0], 0, [], None, ""))
    else:
        run(call)
