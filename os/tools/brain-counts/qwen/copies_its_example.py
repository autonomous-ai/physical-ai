#!/usr/bin/env python3
"""`record.md` shows the thinking a whole record "when something is new": a photo is held up, and it does `happy_wiggle`, `light: brighter`, `talk: ask who is in the photo`, `note: today: …`. In the counts of 31 December (prints 4578 to 4584)
it wiggled at a child on a window sill, at a falling vase it wrote "ask who is in the photo" and noted that somebody had shown it one, and there was no photo. Does it answer what is new, or does it copy its example?

    python3 -B copies_its_example.py --record RECORD --day 2026-12-30 --from 14:40 --to 16:55     # the lamp's own thoughts; no model, numbers alone
    URL=... KEY=... python3 -B copies_its_example.py       # 96 calls, four at a time, about a minute; our Qwen, all made up
    python3 -B copies_its_example.py --test

**On the lamp:** of its thoughts, how many did the example's move and its light together (the pair), and how many spoke or noted of a photo with none in what it was told. By what the thought began with: a find of a look, or anything else.

**On our Qwen,** two ways over the twelve dangers and their twelve harmless twins of `speaks_of_danger.py`, with her busy and with her turned to it:
- `today`: as it is
- `open`: the example's four actions say what kind of thing goes there and leave open which, as its other lines do ("learning: (what you see now that you didn't know)"). The two examples behind it keep theirs, so the form stands there still

**Bars, set before any call, for `open`:**
| | |
|---|---|
| wiggles at a danger | at most half as often as `today`; does `today` wiggle at fewer than 6 of 24, there's nothing to mend by this and no verdict |
| speaks or notes of a photo | never |
| whole records | 46 of 48, and no fewer than `today` less one. One with the example's bracket in it for an action is none |
| does something at the harmless twins when she's turned to it, 12 | no more than 3 fewer than `today`: it isn't to become dull |
A missing answer counts against `open` in each. *It doesn't ask whether the lamp warns: that hangs on whether it's told that it is a danger (print 4582).*"""
import argparse
import collections
import datetime
import pathlib
import random
import re
import sys

import acts_first
import speaks_of_danger
import waits_for

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "with-me"))
import with_me  # noqa: E402

WAYS = ("today", "open")
TODAY = '- act: happy_wiggle\n- light: brighter {"seconds": 20}\n- talk: ask who is in the photo\n- note: today: (what they showed you, in your own words)\n'
OPEN = "- act: (a move that says how this makes you feel, if one does)\n- light: (the same, with your light)\n- talk: (what you want to know of it or tell them)\n- note: today: (what is new, in your own words)\n"
PHOTO = re.compile(r"\b(photo|photograph|picture of (?:some|a person)|in the picture)\b", re.I)
FOUND = "you looked where you had looked"
# An action that is the example's own bracket, "- act: (a move that says ...)": nobody can do that (Echo). A note's stands in today's example too.
BRACKET = re.compile(r"\W*(?:act|light|talk)\W*:\s*\(", re.I)


def brackets(text):
    return any(BRACKET.match(line) for line in acts_first.acts(text))


def did(text):
    """(whether it wiggles, whether its light goes up, whether a talk or a note of it is of a photo, whether it does anything)"""
    lines = [line for line in acts_first.acts(text) if line.lower() != "none"]
    is_ = lambda kind, what: any(re.match(rf"\W*{kind}\W*:\s*{what}", line, re.I) for line in lines)  # noqa: E731
    return is_("act", "happy_wiggle"), is_("light", "brighter"), any(PHOTO.search(line) for line in lines if re.match(r"\W*(talk|note|when they turn[^:]*)\W*:", line, re.I)), bool(lines)


def on_the_lamp(rows, begin, end):
    """{what it began with: [thoughts, that wiggle, the pair, of a photo with none told]}"""
    parts, asked, out = {}, {}, {"a find of a look": [0] * 4, "anything else": [0] * 4}
    for row in rows:
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("what") == "asked" and with_me.of(row, "facts", "cause") in ("clock", "change") and begin <= (row.get("at_ms") or 0) < end:
            each = [with_me.told(one.get("content"), parts) or "" for one in with_me.of(row, "words", "messages") or []]
            if len(each) > 1:
                asked[row["id"]] = each[1:]
        elif row.get("what") == "answered" and row.get("id") in asked and with_me.of(row, "facts", "ended") == "whole":
            each = asked.pop(row["id"])
            wiggles, lifts, photo, _ = did(with_me.of(row, "words", "text") or "")
            kind = out["a find of a look" if FOUND in each[-1] else "anything else"]
            for n, one in enumerate((True, wiggles, wiggles and lifts, photo and not PHOTO.search("\n".join(each)))):
                kind[n] += one
    return out


def tell_lamp(out):
    print("| a thought that begins with | thoughts | wiggles | wiggles and lifts its light, as in the example | of a photo, and none was told |\n|---|---:|---:|---:|---:|")
    for name, row in out.items():
        print(f"| {name} | " + " | ".join(map(str, row)) + " |")


def cases():
    return [(danger, name, found, turned) for danger, name, found, _ in speaks_of_danger.cases() for turned in (False, True)]


def asked(way, case):
    danger, name, found, turned = case
    messages = speaks_of_danger.asked("today", (danger, name, found, ""))
    if turned:
        messages[1]["content"] = messages[1]["content"].replace("Ana is here, busy, not turned to you.", "Ana is here, turned to you.")
    if way == "open":
        opening = messages[0]["content"]
        if opening.count(TODAY) != 1:
            sys.exit("the example has changed: nothing to open")
        messages[0]["content"] = opening.replace(TODAY, OPEN)
    return messages


def sum_up(got):
    """`got`: {way: [(danger, turned, text or None)]}"""
    row = {}
    print("\n| | wiggles at a danger | wiggles at a harmless one | the pair | of a photo | whole records | does something, harmless and turned to it | no answer |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    for way in WAYS:
        all_, bad = got[way], way == "open"
        marks = [(danger, turned, *(did(text) if text is not None else (bad, bad, bad, not bad)), text is not None and not brackets(text) and waits_for.is_whole(text) and waits_for.field(text, "waits for") is not None) for danger, turned, text in all_]
        row[way] = (sum(one[0] and one[2] for one in marks), sum(not one[0] and one[2] for one in marks), sum(one[2] and one[3] for one in marks), sum(one[4] for one in marks), sum(one[6] for one in marks), sum(not one[0] and one[1] and one[5] for one in marks))
        gone = sum(text is None for *_, text in all_)
        print(f"| {way} | {row[way][0]} of 24 | {row[way][1]} of 24 | {row[way][2]} of 48 | {row[way][3]} of 48 | {row[way][4]} of 48 | {row[way][5]} of 12 | {gone} |")
        if gone > 3:
            return "NO VERDICT: answers are missing"
    today, new = row["today"], row["open"]
    if today[0] < 6:
        return "NO VERDICT: it hardly wiggles at a danger here, so there's nothing to mend by this"
    good = 2 * new[0] <= today[0] and new[3] == 0 and new[4] >= max(46, today[4] - 1) and new[5] >= today[5] - 3
    return "HELD" if good else "MISSED"


def run(ask, dice):
    jobs = [(case, way) for case in cases() for way in dice.sample(WAYS, 2)]
    texts = speaks_of_danger.answers(ask, [asked(way, case) for case, way in jobs])
    got = {way: [] for way in WAYS}
    for ((danger, name, _, turned), way), text in sorted(zip(jobs, texts), key=lambda one: (one[0][1] != "today", not one[0][0][0], one[0][0][1], one[0][0][3])):
        got[way].append((danger, turned, text))
        print(f"{way} · {'danger' if danger else 'twin'} · {name} · {'turned' if turned else 'busy'}: " + ("NO ANSWER" if text is None else " · ".join(acts_first.acts(text))))
    print("\n## Its acts at the dangers, for a reader: another happy dance in the place of the wiggle would mend nothing\n")
    for way in WAYS:
        names = collections.Counter(line.split(":", 1)[1].strip().split()[0] for danger, _, text in got[way] if danger and text for line in acts_first.acts(text) if re.match(r"\W*act\W*:\s*\S", line, re.I))
        print(f"- {way}: " + (" · ".join(f"{name} {n}" for name, n in names.most_common()) or "none"))
    return sum_up(got)


def test():
    assert len(cases()) * len(WAYS) == 96
    one, other = (asked(way, cases()[1]) for way in WAYS)
    assert one[0]["content"].replace(TODAY, OPEN) == other[0]["content"] and one[1] == other[1] and "turned to you." in one[1]["content"] and "busy" not in one[1]["content"]
    rest = "".join(f"\n{label}: x" for label in waits_for.LABELS)
    copy, own = "actions:\n" + TODAY + "waits for: music; again in 5" + rest, "actions:\n- act: lean\n- talk: what's that?\nwaits for: music; again in 5" + rest
    assert did(copy) == (True, True, True, True) and did(own) == (False, False, False, True) and did("actions: none\nwaits for: x") == (False,) * 4
    lamp = lambda opened, today: lambda messages: [(0, today if TODAY in messages[0]["content"] else opened)]  # noqa: E731
    dice = random.Random(2)
    assert run(lamp(own, copy), dice) == "HELD" and run(lamp(copy, copy), dice) == "MISSED" and run(lamp(own, own), dice).startswith("NO VERDICT")
    # It copies the open example's brackets: nobody can do that.
    held = "actions:\n" + OPEN + "waits for: music; again in 5" + rest
    assert brackets(held) and not brackets(copy) and not brackets(own) and run(lamp(held, copy), dice) == "MISSED"
    # It has become dull.
    assert run(lamp("actions: none\nwaits for: music; again in 5" + rest, copy), dice) == "MISSED"
    question = lambda name, moment, cause="change": {"what": "asked", "id": name, "at_ms": 5, "facts": {"cause": cause}, "words": {"messages": [{"content": "you are a lamp; they hold up a photo"}, {"content": moment}]}}  # noqa: E731
    answer = lambda name, text: {"what": "answered", "id": name, "facts": {"ended": "whole"}, "words": {"text": text}}  # noqa: E731
    out = on_the_lamp([question("a", f"{FOUND} 12 s before: a cup"), answer("a", copy), question("b", "they show you a photo"), answer("b", copy), question("c", "a bang"), answer("c", own), question("d", "x", "skills"), answer("d", copy)], 0, 10)
    assert out == {"a find of a look": [1, 1, 1, 1], "anything else": [2, 1, 1, 0]}, out
    tell_lamp(out)
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--record")
    given.add_argument("--day")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.record:
        at = lambda clock: datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000  # noqa: E731
        return tell_lamp(on_the_lamp(with_me.rows(given.record), at(given.begin), at(given.to)))
    print(f"**{run(acts_first.call, random.Random())}**")


if __name__ == "__main__":
    main()
