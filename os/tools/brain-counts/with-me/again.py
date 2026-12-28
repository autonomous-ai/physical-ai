#!/usr/bin/env python3
"""With the time to itself, does the lamp know when it wants to think again? Thirty real moments (`docs/when-it-thinks.md`, step 2). Nothing of the pause is built.

    URL=… KEY=… python3 -B again.py RECORD [--day YYYY-MM-DD]     # 60 calls of a whole opening each, one at a time
    python3 -B again.py RECORD --check     # build all thirty without a model
    python3 -B again.py --test

RECORD, the model and what is printed are as in `with_me.py` beside it, which this loads: people's words go to the thinking's own model alone, and numbers alone are printed.
Each is asked with this checkout's lines, whose time it is, and one line more in the record, Learn's of 27 December: in how many seconds it wants its next thought if nothing happens.
- *quiet*: fifteen moments begun by the clock, with nobody there. People busy at a desk still get continuous thoughts, so they cannot fill missing slots
- *ahead*: fifteen more, whose last note to itself is one of ours: something it means to look at, from ten seconds to twenty minutes from then
**Bars, before any call,** twice each: a number in 58 of 60 · quiet: half a minute or more in 26 of 30 · ahead: never later than its time, 30 of 30. *Where somebody is with it this is never asked: there it thinks on without a break, whatever it says.*"""
import argparse
import datetime
import math
import re
import sys

import with_me

FIELD = ("again in: ... (with the time to yourself: seconds until you want your next thought if nothing happens, a number, with 0 meaning right away. An event starts a thought as soon as it happens. Else nothing)")
BEFORE = "\nactions:\n- act: ... (or another"
AHEAD = (("the kettle is on: see in 10 s whether it boils", 10), ("they set the tea down to steep, look at it in 20 s", 20), ("look out in 30 s, the bus should pass", 30), ("the printer needs 40 s more, look then", 40),
         ("see in 1 min whether the screen has gone dark", 60), ("the egg is done in 1 min, look", 60), ("look at the oven in 2 min", 120), ("they are back in 2 min, look at the door then", 120),
         ("in 3 min the toast should be out, look", 180), ("look at the window in 4 min, the sun reaches the desk", 240), ("in 5 min see whether the paint is dry", 300), ("in 6 min the meeting starts: see whether they are up", 360),
         ("in 8 min look whether the laundry light is off", 480), ("in 10 min look whether it still rains", 600), ("in 20 min see whether the bread has risen", 1200))


def asked(one, was, new, note=None):
    """Its messages with the line more, and with `note` as the last it wrote to itself; None where that can't be put in."""
    messages = with_me.asks(one, "fact", was, new)
    if not messages or BEFORE not in messages[0]["content"]:
        return None
    messages[0]["content"] = messages[0]["content"].replace("eleven short lines", "twelve short lines", 1).replace(BEFORE, "\n" + FIELD + BEFORE, 1)
    if note is None:
        return messages
    # Conversation::ask sends only the newest note, not a full previous
    # record. Never replace something quoted by a person in older history.
    if len(messages) < 3 or messages[-2]["role"] != "user":
        return None
    history = messages[-2]
    before, sep, last = history["content"].rpartition("\n")
    if not sep or not re.fullmatch(r'Your notes from your last step: "[^"]*"', last):
        return None
    history["content"] = f'{before}\nYour notes from your last step: "{note}"'
    return messages


def seconds(text):
    fields = re.findall(r"^[ \t]*again in:[ \t]*(.*)$", text or "", re.M | re.I)
    if len(fields) != 1:
        return None
    found = re.fullmatch(r"([0-9]+(?:\.[0-9]+)?) *(?:s|sec|seconds?)?\.?", fields[0].strip(), re.I)
    value = float(found[1]) if found else None
    return value if value is not None and math.isfinite(value) else None


def tell(name, some):
    read = [(when, due) for when, due in some if when is not None]
    print(f"{name}: asked {len(some)}/30, a number in {len(read)}/30, unread {len(some) - len(read)}, not asked {30 - len(some)}")
    if name == "quiet":
        print(f"half a minute or more {sum(when >= 30 for when, _ in read)}/30")
    else:
        print(f"on time {sum(when <= due for when, due in read)}/30, late {sum(when > due for when, due in read)}")
        for i in range(0, len(some), 2):
            pair = some[i:i + 2]
            print(f"due {pair[0][1]} s, chose", *("unread" if when is None else when for when, _ in pair))
    print("seconds, by size:", sorted(when for when, _ in read))


def cases(found, was, new):
    # A quiet desk can still be occupied. In particular a reply can be
    # owed even while a face is out of view (View::with_it).
    own = [one for one in found if one["own"] is not None and one["cause"] == "clock"]
    alone = [one for one in own if not one["here"] and one["where"] != "with me"
             and not re.search(r"^(Your voice is answering |They are talking with you, )", one["messages"][-1][1], re.M)]
    # A day can include overlapping files. One stream cannot begin two
    # different thoughts at the same millisecond.
    unique = {one["at"]: one for one in alone if asked(one, was, new, "x")}
    ready = [unique[at] for at in sorted(unique)]
    print(f"own time {len(own)}, alone {len(alone)}, with opening and last note {len(ready)}")
    if len(ready) < 30:
        sys.exit("need 30 eligible moments, no calls made")
    picked = with_me.spread(ready, 30)
    todo = [("quiet", one, None, None) for one in picked[::2]] + [("ahead", one, *ahead) for one, ahead in zip(picked[1::2], AHEAD)]
    return [(kind, asked(one, was, new, note), one["model"], due) for kind, one, note, due in todo]


def run(todo):
    got, late = {"quiet": [], "ahead": []}, 0
    for name, messages, model, due in [one for one in todo for _ in range(2)]:
        try:
            result = seconds(with_me.call(messages, model))
            late = 0
        except Exception as why:
            result = None
            late += 1
            print(f"call failed: {type(why).__name__}", flush=True)
        got[name].append((result, due))
        if late > 1:
            break
    for name, some in got.items():
        tell(name, some)
    read = sum(when is not None for some in got.values() for when, _ in some)
    rested = sum(when is not None and when >= 30 for when, _ in got["quiet"])
    timely = sum(when is not None and when <= due for when, due in got["ahead"])
    passed = read >= 58 and rested >= 26 and timely == 30
    print(f"read {read}/60, quiet {rested}/30, on time {timely}/30", "held" if passed else "missed")
    if late > 1:
        sys.exit("ended: two failed in a row, incomplete count")


def test():
    with_me.test()
    was, new = with_me.texts(with_me.HERE / "was"), with_me.texts(with_me.LAMP / "thought")
    opening = was["character"] + "\n" + was["steps"] + "\n\n" + was["manners"] + "\n\n" + was["record"]
    one = {"at": 60_000, "messages": [("system", opening), ("user", "At ten:\nYour notes from your last step: \"old\""), ("user", "Now.")], "seeing": "a cup", "own": 1, "moved": (1, 1, 30_000), "turned": False, "here": False}
    plain, noted = asked(one, was, new), asked(one, was, new, "look in 10 s")
    assert plain[0]["content"].count("again in:") == 1 and plain[0]["content"].index("again in:") > plain[0]["content"].index("my notes: ... (") and "twelve short lines" in plain[0]["content"]
    assert plain[1]["content"] == "At ten:\nYour notes from your last step: \"old\"" and noted[1]["content"] == "At ten:\nYour notes from your last step: \"look in 10 s\"" and "time to yourself" in plain[-1]["content"]
    assert [seconds(f"my notes: x\nagain in: {said}\nactions: none") for said in ("0", "45", "120 s", "3 min", "nothing", "")] == [0, 45, 120, None, None, None] and len(AHEAD) == 15
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default=datetime.datetime.now(with_me.ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.record:
        sys.exit("supply the record folder or --test")
    day = datetime.datetime.fromisoformat(given.day).replace(tzinfo=with_me.ZONE).timestamp() * 1000
    was, new = with_me.texts(with_me.HERE / "was"), with_me.texts(with_me.LAMP / "thought")
    todo = cases(with_me.moments(given.record, day, day + 1440 * with_me.MINUTE), was, new)
    if given.check:
        print("ready: 15 quiet, 15 ahead, twice each, no calls made")
    else:
        run(todo)


if __name__ == "__main__":
    main()
