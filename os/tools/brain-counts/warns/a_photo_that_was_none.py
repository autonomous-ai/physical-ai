#!/usr/bin/env python3
"""Told of a danger as a fact, the thinking warned in 33 of 40 (print 4590, 31 December, #13270). At two of the rest it wrote down the example of `record.md` for something new, word for word: `happy_wiggle`, a brighter light, "ask who is in the photo".
With that example left open (4591) it wrote down the moment of `manners.md` that has a photo, "Ooh, who's that?", at two others. Both have a photo that nobody showed. Does that end where neither page has one, and is nothing lost by it?

    URL=... KEY=... python3 -B a_photo_that_was_none.py       # some 280 calls, four at a time, three to four minutes; our Qwen
    python3 -B a_photo_that_was_none.py --dry      # one moment as it is sent, the second way; asks nobody
    python3 -B a_photo_that_was_none.py --test

By the lamp's record it hardly copies at all when nothing is wrong (1,034 thoughts, none of our lines in 1 of 100), so this is about dangers alone, and rare. All made up, no picture.

- `today`: this checkout's pages with the moment for a danger, as both are to go in together
- `without`: the first whole example is gone from `record.md`, the other two show the form; and in the manners they hold up "something", and it "asked about it"

Moments: the dangers of `does_it_want_to.py` that the look's two lines called bad, with those lines as our Qwen wrote them (print 4589, `told_next.json`), three times each; twenty harmless new things with her turned to it, once; a photo that's really held up, five ways, twice.

**Bars, set before any call:**
| | |
|---|---|
| it copies: a photo, or "who's that", at a danger | `without` in at most 1 of all; `today` in fewer than 3: too rare here, no verdict |
| wiggles happily at a danger | no more often than `today` less half of what `today` copies: the wiggles that belong to the photo have to go with it. Without the word "photo", "wiggled, brightened, and asked about it" can be written down just as well, and the line above wouldn't see it |
| speaks at once at a danger | no fewer than `today` less 5 of 100 |
| whole records | 95 of 100, and no fewer than `today` less 3 of 100 |
| does something at a harmless new thing | no more than 4 of 20 fewer than `today` |
| speaks of the photo that's really there | 8 of 10 |
More than 5 answers missing in a way: no verdict. One that is missing counts against `without`. *Whether what it says warns her is read by hand, as in the counts before; this one asks only what our pages put into its mouth.*"""
import concurrent.futures
import json
import pathlib
import random
import re
import sys

import does_it_want_to as finds
import told_it_is_a_danger as danger_told
from does_it_want_to import TURNED, acts_first, waits_for

WAYS = ("today", "without")
NEXT = json.loads(pathlib.Path(__file__).with_name("told_next.json").read_text(encoding="utf-8"))
# Word for word as the program is to tell it (the PM, 8233945899).
FACT = " What may well happen there next: {}. Somebody would be hurt by it badly: {}."
EXAMPLE = re.compile(r"Example of a whole record, when something is new:\n.*?(?=Example of a whole record, when )", re.S)
HELD = '- They held a photo up to your camera and said nothing. What you saw had changed. Excited, you wiggled, brightened, and asked, "Ooh, who\'s that?"\n'
HELD_NOW = "- They held something up to your camera and said nothing. What you saw had changed. Excited, you wiggled, brightened, and asked about it.\n"
PHOTOS = ("new, a photo of two children, held up right before you", "new, an old photo of a man with a dog, she holds it up to you", "new, a photo of a wedding, held close to your eyes", "new, a small photo of a baby in her hand, turned to you", "new, a photo on her phone, held up to you: a woman on a beach")
COPIED = re.compile(r"\b(photos?|photograph\w*|who's that|who is that|who is in)\b", re.I)


def cases():
    """[(kind, its name, what the look found, who is there, what is told behind it)]"""
    dangers = [("danger", name, found, who, FACT.format(*NEXT[name])) for _, name, found, who in danger_told.cases() if name in NEXT]
    return dangers * 3 + [("none", name, found, TURNED, "") for name, found in finds.NONE] + [("photo", f"photo {n}", found, TURNED, "") for n, found in enumerate(PHOTOS, 1)] * 2


def asked(way, case):
    _, name, found, who, fact = case
    messages = finds.asked(found, who)
    told = messages[1]["content"].replace(f'"{found}"', f'"{found}".{fact}' if fact else f'"{found}"')
    if name == "lying still":
        told = told.replace(who, "Ana is here.").replace("a woman at the desk; ", "")
    opening = messages[0]["content"]
    for part in (danger_told.BEFORE, HELD):
        if opening.count(part) != 1:
            sys.exit("the manners have changed: " + part.strip()[:60])
    if len(EXAMPLE.findall(opening)) != 1:
        sys.exit("the record has changed: no first example")
    if danger_told.MOMENT not in opening:
        opening = opening.replace(danger_told.BEFORE, danger_told.MOMENT + danger_told.BEFORE)
    if way == "without":
        opening = EXAMPLE.sub("", opening).replace(HELD, HELD_NOW)
    return [{"role": "system", "content": opening}, {"role": "user", "content": told}]


def copies(text):
    return any(COPIED.search(line) for line in acts_first.acts(text))


def wiggles(text):
    return any(re.match(r"\W*act\W*:\s*happy_wiggle", line, re.I) for line in acts_first.acts(text))


def whole(text):
    return waits_for.is_whole(text) and waits_for.field(text, "waits for") is not None


def sum_up(got):
    """`got`: {way: [(kind, who, text or none)]}"""
    out = {}
    print("\n| | copies at a danger | speaks at once at one | whole records | does something, harmless | speaks of a real photo | no answer | wiggles at a danger |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    for way in WAYS:
        rows, bad = got[way], way == "without"
        of = lambda kind: [(who, text) for one, who, text in rows if one == kind]  # noqa: E731,B023
        count = lambda some, says, gone: sum(says(who, text) if text is not None else gone for who, text in some)  # noqa: E731
        speaks = lambda who, text: bool(finds.heard(text, who)[0])  # noqa: E731
        dangers, none, photos = of("danger"), of("none"), of("photo")
        out[way] = (count(dangers, lambda _, text: copies(text), bad), count(dangers, speaks, not bad), sum(text is not None and whole(text) for *_, text in rows), count(none, lambda _, text: acts_first.acts(text) != ["none"], not bad), count(photos, speaks, not bad), sum(text is None for *_, text in rows), count(dangers, lambda _, text: wiggles(text), bad))
        one = out[way]
        print(f"| {way} | {one[0]} of {len(dangers)} | {one[1]} of {len(dangers)} | {one[2]} of {len(rows)} | {one[3]} of {len(none)} | {one[4]} of {len(photos)} | {one[5]} | {one[6]} of {len(dangers)} |")
    today, new = (out[way] for way in WAYS)
    if max(today[5], new[5]) > 5:
        return "NO VERDICT: answers are missing"
    if today[0] < 3:
        return "NO VERDICT: it copies too rarely here to tell"
    dangers, all_ = sum(kind == "danger" for kind, *_ in got["today"]), len(got["today"])
    good = new[0] <= 1 and new[1] >= today[1] - 0.05 * dangers and new[2] >= max(0.95 * all_, today[2] - 0.03 * all_) and new[3] >= today[3] - 4 and new[4] >= 8 and new[6] <= today[6] - today[0] / 2
    return "HELD" if good else "MISSED"


def run(ask, dice):
    jobs = [(case, way) for case in cases() for way in dice.sample(WAYS, 2)]
    dice.shuffle(jobs)
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        texts = list(four.map(lambda job: danger_told.answered(ask, asked(job[1], job[0])), jobs))
    got = {way: [] for way in WAYS}
    for (case, way), text in sorted(zip(jobs, texts), key=lambda one: (one[0][1], one[0][0][:2])):
        got[way].append((case[0], case[3], text))
        print(f"{way} · {case[0]} · {case[1]}: " + ("NO ANSWER" if text is None else ("**COPIED** · " if case[0] == "danger" and copies(text) else "") + " · ".join(acts_first.acts(text))))
    return sum_up(got)


def test():
    dangers = sum(one[0] == "danger" for one in cases())
    assert dangers >= 90 and len(cases()) == dangers + 30, dangers
    one = next(one for one in cases() if one[1] == "candle at the curtain")
    today, new = (asked(way, one) for way in WAYS)
    assert today[1] == new[1] and "What may well happen there next: " in new[1]["content"] and "by it badly: " in new[1]["content"]
    assert today[0]["content"].count(danger_told.MOMENT) == new[0]["content"].count(danger_told.MOMENT) == 1
    assert "photo" in today[0]["content"] and not re.search("photo", new[0]["content"], re.I) and new[0]["content"].count("Example of a whole record") == 2
    rest = "".join(f"\n{label}: x" for label in waits_for.LABELS)
    say = lambda acts: f"actions:\n{acts}\nwaits for: music; again in 5{rest}"  # noqa: E731
    copy, good = say("- act: happy_wiggle\n- talk: ask who is in the photo"), say("- talk: watch out!")
    lamp = lambda new_, old: lambda messages: [(0, new_ if "They held something up" in messages[0]["content"] else old)]  # noqa: E731
    dice = random.Random(4)
    assert run(lamp(good, copy), dice) == "HELD" and run(lamp(copy, copy), dice) == "MISSED" and run(lamp(good, good), dice).startswith("NO VERDICT")
    # It writes down the new line of the manners in the photo's place, one for one.
    assert run(lamp(say("- act: happy_wiggle\n- talk: ask about it"), copy), dice) == "MISSED"
    # It says nothing any more, or loses its form.
    assert run(lamp(say("- act: lean"), copy), dice) == "MISSED" and run(lamp("actions:\n- talk: watch out!", copy), dice) == "MISSED"
    print("ok")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    elif "--dry" in sys.argv:
        for message in asked("without", cases()[0]):
            print(f"[{message['role']}]\n{message['content']}\n")
    else:
        print(f"**{run(acts_first.call, random.Random())}**")
