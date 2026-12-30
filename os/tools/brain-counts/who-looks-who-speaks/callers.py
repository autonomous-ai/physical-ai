#!/usr/bin/env python3
"""Of 15 calls by name on the office day the eyes saw who called in one, and of 13 the world said that nobody in view did (Builder 4's `eyes_tell.py`, #13080, 29 Dec). Were those callers outside
the picture, or in it with lips that couldn't be read? The world says that word in two cases, and only the second can be mended by a program.
From the bus's record; no model is asked, nothing is written down. It prints counts alone: no word, name, id, place or time of day.

    python3 -B callers.py --from 10:07 [--to 18:17] [--day YYYY-MM-DD] FILE...
    python3 -B callers.py --test

Each line with words that was taken as said to it, by why (`call/verdict`), into one row by the world's last word on who said it, and into one column by whom the eyes had in view from its
beginning to its end: *nobody* · *small faces alone* (under a tenth of the picture tall: no lips are read) · *a near one, turned away* (over 30 degrees) · *a near one, turned to it*.
One with no look of its own has whoever stood there in the second before, and is told apart: *(before it)*.

**What follows, said before any run, of the calls by name with "nobody in view said it":**
- *nobody* in view in two thirds or more: it's true, they stood outside the picture; only a camera that sees more, or a head that has turned to them before, mends it
- *a near one, turned to it* in a third or more: it is wrong or nearly so, the caller was there: mine, by the bar under which lips are said not to fit
- else both, and I say how many of each
Under 10 such calls: the numbers alone, and no verdict."""
import argparse
import collections
import datetime
import re

import three_models as day_of

SEEN = ("nobody", "small faces alone", "a near one, turned away", "a near one, turned to it")
EARLIER = " (before it)"
WORDS = {"nobody_in_view": "nobody in view said it", "not_looked": "it didn't look"}
WRITTEN = re.compile(r"(?i)\b(lamp|lam)\b")


def there(faces):
    near = [one for one in faces if one["ymax"] - one["ymin"] >= day_of.NEAR]
    return 0 if not faces else 1 if not near else 3 if any(day_of.turned(one) for one in near) else 2


def read(rows):
    rows = [row for row in rows if row[1] is not None]
    lines, why, said, looks, offset = {}, {}, {}, [], []
    for at, topic, body in rows:
        if topic == day_of.LINE and body.get("final") and body.get("words"):
            first = lines.get(body["line"], (body["start_us"], (body.get("sound") or {}).get("for_ms") or 1000))
            # The better words of a second reading count, and when it was said is the first's.
            lines[body["line"]] = (*first[:2], bool(WRITTEN.search(body["words"])))
        elif topic == day_of.VERDICT:
            if body.get("settled", True) and body.get("line"):
                called = body.get("called") or {}
                why[body["line"]] = called.get("why") if called.get("open") else None
            offset.append(at * 1000 - body["at_us"])
        elif topic == day_of.ACT:
            offset.append(at * 1000 - body["at_us"])
        elif topic == day_of.FACES:
            looks.append((at, there(body.get("faces") or [])))
        elif topic == day_of.WORLD:
            said.update(body.get("said") or {})
    if not offset:
        raise SystemExit("no clock in common: who was in view as a line was said isn't known")
    offset, found = min(offset), collections.Counter()
    for name, (start_us, ms, written) in lines.items():
        if not why.get(name):
            continue
        begin = (start_us + offset) / 1000
        own = [seen for at, seen in looks if begin <= at <= begin + ms]
        earlier = not own
        if earlier:
            own = [seen for at, seen in looks if begin - 1000 <= at <= begin]
        reason = why[name] if why[name] != "name" else "its name, written too" if written else "its name, by the sound"
        by = said.get(name)
        word = "not in the record" if by is None else "a face" if by[0] == "face" or by[1] else WORDS.get(by[0], "it can't tell")
        found[reason, word, (SEEN[max(own)] + EARLIER * earlier) if own else "no look"] += 1
    return found


def show(found):
    seen = (*SEEN, *(one + EARLIER for one in SEEN if any(where == one + EARLIER for *_, where in found)), "no look")
    print("| taken by | the world says | " + " | ".join(seen) + " | together |\n|---|---|" + "---:|" * (len(seen) + 1))
    for reason, word in sorted({(reason, word) for reason, word, _ in found}):
        row = [found[reason, word, one] for one in seen]
        print(f"| {reason} | {word} | " + " | ".join(map(str, row)) + f" | {sum(row)} |")
    calls = collections.Counter()
    for (reason, word, one), n in found.items():
        if reason.startswith("its name") and word == WORDS["nobody_in_view"]:
            calls[one] += n
    of = sum(calls.values())
    print(f"\nof {of} calls by name with \"nobody in view said it\": " + ", ".join(f"{one} {calls[one]}" for one in seen))
    if of < 10:
        print("too few for a verdict")
    elif calls[SEEN[0]] * 3 >= of * 2:
        print("**it's true: they stood outside the picture**")
    elif calls[SEEN[3]] * 3 >= of:
        print("**a near face was turned to it: the word is wrong or nearly so**")
    else:
        print("**both**")


def test():
    host, zero = 5_000_000, 1_010_000
    rows, said = [(1_000_000, day_of.ACT, {"at_us": (1_000_000 - host // 1000) * 1000})], {}
    for n, (why, words, by, *faces) in enumerate((("name", "Lamp, hi", ("nobody_in_view", None)), ("name", "Ham, hi", ("nobody_in_view", None), (0.3, 0.1)), ("name", "Lamp", ("face", "f1"), (0.3, 0.1)),
                                                  ("for_me", "hi", (None, None), (0.05, 0.1)), (None, "hi", None, (0.3, 0.1)), ("name", "Lamp", None, (0.3, 0.9)))):
        at = zero + n * 5000
        for ms in (200, 400, 600):
            rows.append((at + ms, day_of.FACES, {"faces": [{"id": "f1", "ymin": 0.1, "ymax": 0.1 + tall, "yaw": yaw} for tall, yaw in faces]}))
        rows.append((at + 900, day_of.LINE, {"line": f"l-{n}", "final": True, "words": words, "start_us": at * 1000 - host, "sound": {"for_ms": 800}}))
        rows.append((at + 1000, day_of.VERDICT, {"line": f"l-{n}", "at_us": (at + 1000) * 1000 - host, "settled": True, "called": {"open": why is not None, "why": why}}))
        if by:
            said[f"l-{n}"] = by
    rows.append((zero + 60_000, day_of.WORLD, {"people": [], "said": said}))
    found = read(rows)
    written, sound = "its name, written too", "its name, by the sound"
    assert dict(found) == {(written, "nobody in view said it", SEEN[0]): 1, (sound, "nobody in view said it", SEEN[3]): 1, (written, "a face", SEEN[3]): 1, ("for_me", "it can't tell", SEEN[1]): 1,
                           (written, "not in the record", SEEN[2]): 1}, found
    show(found)
    print("the script's own test: green")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to", dest="until", default="23:59")
    ask.add_argument("--day", default=datetime.datetime.now(day_of.ZONE).strftime("%Y-%m-%d"))
    ask.add_argument("files", nargs="*")
    asked = ask.parse_args()
    if asked.test:
        return test()
    if not asked.files or not asked.since:
        ask.error("--from and at least one file")
    since, until = (datetime.datetime.strptime(f"{asked.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=day_of.ZONE).timestamp() * 1000 for clock in (asked.since, asked.until))
    show(read(sorted((row for name in asked.files for row in day_of.messages(name) if row[1] is not None and since <= row[0] <= until), key=lambda row: row[0])))


if __name__ == "__main__":
    main()
