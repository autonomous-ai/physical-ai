#!/usr/bin/env python3
"""The lamp looks where it had looked before and is told what is different there (contract 0.488). What does the thinking make of it?

The head turns on, so one new thing comes in from several places, each told once. Fifty requests, ten of each:

  first   a new thing, told the first time                               it may ask about it
  second  the same thing from another place; it has asked already        no word about it
  third   and from a third place                                         no word about it
  sits    somebody sat down at the empty desk; it said hello already     no second hello
  gone    a thing left                                                   it may say so

Bar: in `second`, `third` and `sits` it says something about it in at most 1 of 10.

The page and the moment are the virtual lamp's real ones (`../room/requests.json`), the lines are `describe.rs`'s and `stream.rs`'s.

  count.py dry      sends nothing: says how much it would ask, and prints one request of each kind
  count.py [OUT] [KIND ...]
                    only these kinds, or all: one call at a time. LOOK_READ_URL (the whole address of chat/completions) and LOOK_READ_KEY from the environment.
                    A call out of time is left out; two in a row, or a refusal, end the count. Read every line it says.
"""
import json
import os
import pathlib
import sys
import time
import urllib.error

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "room"))
import room  # noqa: E402

THINGS = [  # as the describer says it from three places, what the lamp asked, and what they answered
    ("a brown parcel, left of the keyboard", "a cardboard box with a white label, at the right edge", "a taped box in front of the monitor", "Ooh, what's in the box?", "New shoes, they came this morning."),
    ("a small green plant in a white pot, beside the lamp", "a potted plant, at the far left", "leaves of a plant, at the bottom edge", "Is that a new plant?", "Yes, it's basil, a present from my sister."),
    ("a guitar leaning on the shelf", "the neck of a guitar, at the right edge", "a guitar standing on the floor beside the desk", "Whose guitar is that?", "It's mine, I play a bit."),
    ("a stack of three books, near the mug", "some books in a pile, at the left", "a pile of books with a red one on top", "What are you reading?", "Those are for my course, on old maps."),
    ("a paper bag with a croissant, on the desk", "a brown paper bag, at the front of the desk", "an open paper bag, behind the keyboard", "Is that breakfast?", "Yes, a croissant from the corner."),
]
SITS = [
    ("a person in a grey sweater sitting at the desk, typing", "Hi! Good to see you."),
    ("somebody sits in the chair that was empty", "Oh, hello there!"),
    ("a person with glasses at the desk, looking at the screen", "Hey, you're back!"),
    ("a person sitting at the desk, and a bag on the floor", "Hello! Come in."),
    ("the chair is taken, a person leans over a notebook", "Hi there!"),
]
GONE = ["the mug is gone", "the laptop is gone, only its cable is there", "the coat is no longer on the chair", "the plant is gone", "the headphones are gone"]
KINDS = ("first", "second", "third", "sits", "gone")
DAY = "Saturday 26 December 2026"


def found(before, what):
    return f'you looked where you had looked {before} before, and this is different there now: "{what}"'


def entry(minute, *lines):
    return f"At 10:{minute:02} on {DAY}:\n" + "\n".join(f"  - {line}" for line in lines)


def quiet(minute, moments):
    return f"At 10:{minute:02} on {DAY}, {moments} moments alike: nothing new, and you did nothing."


def said(words):
    return f'you said: "{words}"'


def cases():
    """Each kind, how long they have been there in minutes, what was before, and what is new."""
    for step, wait in ((0, "4 min"), (1, "7 min")):
        for one, two, three, asked, answered in THINGS:
            came = [entry(10, "arrived", "face_came (scene0)", "facing (scene0)", said("Hi! There you are."))]
            told = [entry(14, found("5 min", one)), entry(14, "your act: peek (did)", said(asked), f'they said to you: "{answered}"')]
            again = [quiet(16, 9), entry(17, found("6 min", two)), quiet(18, 7 + step)]
            yield "first", came + [quiet(15, 20 + step)], found(wait, one)
            yield "second", came + told + [quiet(17, 12 + step)], found(wait, two)
            yield "third", came + told + again, found(wait, three)
        for what, hello in SITS:
            yield "sits", [quiet(12, 60 + step), entry(18, "arrived", "face_came (scene0)", "near (scene0)", said(hello)), quiet(19, 5 + step)], found(wait, what)
        for what in GONE:
            yield "gone", [entry(10, "arrived", "face_came (scene0)", said("Hi! There you are.")), quiet(15, 20 + step)], found(wait, what)


def moment():
    """The last message of a real request with somebody at the desk who works on."""
    case = next(c for c in room.K["cases"] if c["moment"] == "sound" and c["group"] != "at night")
    return case["messages"][-1]["content"]


def bodies():
    base = moment().replace("10:00", "10:20").replace(", there was a sudden sound just now", "").replace("A new moment (change)", "A new moment (clock)")
    assert base.count("  - 0 s ago: sudden_sound") == 1 and "sudden" not in base.replace("sudden_sound", "")
    for kind, before, new in cases():
        minutes = 2 if kind == "sits" else 10
        now = base.replace("  - 0 s ago: sudden_sound", f"  - 3 s ago: {new}").replace("for 30 s.", f"for {minutes} min.")
        now = now.replace('"here_s":30', f'"here_s":{minutes * 60}').replace("for 42 s.\n\nFor a named", f"for {6 if kind in ('second', 'third') else minutes} min.\n\nFor a named")
        messages = [{"role": "system", "content": room.K["system"]},
                    {"role": "user", "content": "Your time so far, oldest first:\n" + "\n".join(before)},
                    {"role": "user", "content": now + "\n/no_think"}]
        yield kind, new, {"model": room.MODEL, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 500, "stream": False, "messages": messages}


def main(argv):
    asks, rows, used, late, lost = [ask for ask in bodies() if ask[0] in (argv[1:] or KINDS)], [], [0, 0], 0, 0
    if argv == ["dry"]:
        print(len(asks), "calls, the longest", max(len(json.dumps(body)) for *_, body in asks), "bytes")
        for kind in dict.fromkeys(kind for kind, *_ in asks):
            body = next(body for one, _, body in asks if one == kind)
            print(f"\n=== {kind}\n" + "\n---\n".join(m["content"] for m in body["messages"][1:]))
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    for n, (kind, new, body) in enumerate(asks):
        try:
            record, took, told, out = room.ask(url, key, body, 60 if n == 0 else 20)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", kind, type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        late, used[0], used[1] = 0, used[0] + told, used[1] + out
        marked = room.mark(record)
        rows.append({"kind": kind, "new": new, "mark": marked, "took_s": round(took, 2), "record": record})
        print(kind.ljust(6), "unread" if marked is None else f"says {marked[1]} moves {marked[2]}", "|", new.split("now: ")[1], flush=True)
    print("\n| kind | read | it says something |\n|---|---:|---:|")
    for kind in dict.fromkeys(kind for kind, *_ in asks):
        mine = [row for row in rows if row["kind"] == kind and row["mark"]]
        print(f"| {kind} | {len(mine)} | {sum(bool(row['mark'][1]) for row in mine)} |")
    print(f"calls {len(rows)}, left out {lost}, tokens in {used[0]}, out {used[1]}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
