#!/usr/bin/env python3
"""In 1,196 of 2,200 wishes something had just happened (`count.py`, 28 Dec). What was it, and has the wish anything to do with it (the PM's 8145907843, 3, #13038)?

    what_happened.py DAY...        # asks no model; prints numbers and the names of kinds alone, no words
    what_happened.py --test

DAY as in `count.py`. Three questions of each step in which something happened:

1. **Does it wish more often for it?** By the kind of thing that happened, how many of 100 steps wish for something, beside those in which nothing was new. A thing that calls for something shows there.
2. **Is the wish about it?** The nouns of what happened (a line's words, what is different in the picture) beside those of its thought and its wish. By chance some fall together too, so the same wish is laid beside what happened in
   another step of the same kind, taken by its place in the list and not drawn: that is how often it would seem so for nothing.
3. **Had it wished for that before?** Whether a wish of the ten minutes before shares a noun with it, beside the same for a wish from half the record away.

**Bars, before any run:** what happened calls for the wish if 1 is twice as often as with nothing new, or if 2 is twice as often as by chance. If neither, it wishes because it is asked, and what happens only stands beside it."""
import collections
import json
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import count  # noqa: E402

SMALL = set("""the and for with that this there here now not you they them their from was were are has have had been will would could should can may what when where who why how then than but out into onto over under just
again still only some any all one two its it's i'm i've i'd they're you're your mine our his her him she about around like very really much more most less look looks looking looked see seeing saw want wants wish keep let get
got going goes come comes came make made thing things something anything nothing someone somebody anyone nobody act talk light note warm bright brighter dimmer seconds ask tell say said says asked actions none thought since
before after while maybe also too other new old different same left right near far side ago minute minutes moment yes okay hey lamp""".split())
KINDS = ((re.compile(r"different there now"), "something is different in the picture"), (re.compile(r"^(someone|somebody|a) (arriv|came|came back)|^arrived|^known|^face_came|came into view|they are back|is back", re.I), "somebody came, or is known"),
         (re.compile(r"^left|\bleft\b|went out of view|face_gone", re.I), "somebody went"), (re.compile(r"^facing|turned to you|looked at you|facing_away|turned away", re.I), "somebody turned to it or away"),
         (re.compile(r"sudden|knock|laugh", re.I), "a sound"), (re.compile(r"touch|hand", re.I), "a hand"), (re.compile(r"^called|your name", re.I), "its name"), (re.compile(r"^talking|^paused|^conversation|speak", re.I), "somebody talks, or a talk"),
         (re.compile(r"^room|^air|^health|quiet_hours|slide|mute", re.I), "the room, the air, its own parts"))


def nouns(text):
    return {word.rstrip("s") for word in re.findall(r"[a-z']{3,}", text.lower())} - SMALL


def happenings(moment):
    """What is new in the moment by its own lists: each with its kind and its words."""
    found, part = [], None
    for line in moment.splitlines():
        if line.startswith("Events since the last moment:"):
            part = "event"
        elif line.startswith(("Heard since the last moment:", "A line you were told before")):
            part = "line"
        elif not line.startswith("  - "):
            part = None
        elif part == "event":
            words = re.sub(r"^  - .*? ago: ", "", line)
            found.append((next((kind for told, kind in KINDS if told.search(words)), "another event"), words))
        elif part == "line":
            words = re.search(r'"words": ?"((?:[^"\\]|\\.)*)"', line)
            to_it = re.search(r'"open": ?true', line)
            found.append(("a line to it" if to_it else "a line, to somebody else or not known yet", words[1] if words else ""))
    return found


def wish(text):
    """Its thought and what it wished for, a note left out."""
    thought = re.search(r"^thought: (.*)$", text, re.M)
    acts = [act for act in re.findall(r"^\s*- (.+)$", text.split("actions:", 1)[-1], re.M) if not act.lower().startswith(("note", "none"))]
    return f"{thought[1] if thought else ''} {' ; '.join(acts)}"


def steps(paths):
    texts = {}
    for row in count.rows(paths):
        inside = {**row, **(row.get("words") or {}), **(row.get("facts") or {})}
        if row.get("what") == "answered" and inside.get("text"):
            texts[row.get("id"), row.get("at_us", 0)] = inside["text"]
    for kind, at_us, messages, wished, _ in count.told(paths):
        yield kind, at_us, messages[-1]["content"], wished, texts


def share(some, many):
    return f"{some:4} of {many:4} ({100 * some / many:3.0f} of 100)" if many else "   -"


def page(every):
    """every: (kind of step, at_us, moment, wished, its text)."""
    quiet = [bool(wished) for kind, _, _, wished, _ in every if kind == "nothing new"]
    print(f"nothing new: wished for something {share(sum(quiet), len(quiet))}")
    by = collections.defaultdict(list)
    wishes = [(at_us, nouns(wish(text))) for _, at_us, _, wished, text in every if wished]
    for kind, at_us, moment, wished, text in every:
        if kind == "something happened":
            # A step in which more than one kind of thing happened stands under each.
            some = collections.defaultdict(list)
            for of, words in happenings(moment):
                some[of].append(words)
            for of, words in some.items():
                by[of].append((at_us, bool(wished), "talk" in wished, nouns(" ".join(words)), nouns(wish(text)) if wished else set()))
    all_own = all_other = all_many = 0
    print(f"\n{'what happened':44} {'steps':>5}  {'wished for something':>24}  {'to say something':>16}   about it, by a noun · by chance")
    for of, some in sorted(by.items(), key=lambda one: -len(one[1])):
        wished = [one for one in some if one[1]]
        # Only where both have a noun can they share one.
        both = [one for one in wished if one[3] and one[4]]
        own = sum(bool(one[3] & one[4]) for one in both)
        half = len(both) // 2
        other = sum(bool(both[(n + max(half, 1)) % len(both)][3] & one[4]) for n, one in enumerate(both))
        all_own, all_other, all_many = all_own + own, all_other + other, all_many + len(both)
        print(f"{of:44} {len(some):5}  {share(len(wished), len(some))}  {sum(one[2] for one in some):16}   {share(own, len(both))} · {share(other, len(both))}")
    print(f"{'all of them':44} {'':5}  {'':24}  {'':16}   {share(all_own, all_many)} · {share(all_other, all_many)}")
    before = chance = many = 0
    for n, (at_us, words) in enumerate(wishes):
        lately = [other for then, other in wishes[max(0, n - 400):n] if at_us - then <= 600_000_000]
        if words and lately:
            many += 1
            before += any(words & other for other in lately)
            start = (n + len(wishes) // 2) % len(wishes)
            chance += any(words & other for _, other in (wishes[start:] + wishes[:start])[:len(lately)])
    print(f"\nof all its wishes: it had wished for something with the same noun in the ten minutes before {share(before, many)} · in as many from half the record away {share(chance, many)}")


def test():
    moment = ('A new moment (change).\nEvents since the last moment:\n  - 1 s ago: you looked where you had looked 3 min before, and this is different there now: "a red cup"\n  - 0 s ago: sudden_sound\n'
              'Heard since the last moment:\n  - 2 s ago: {"line":"l-1","called":{"open":false},"words":"the \\"blue\\" folder"}\nNothing.\n')
    assert happenings(moment) == [("something is different in the picture", 'you looked where you had looked 3 min before, and this is different there now: "a red cup"'), ("a sound", "sudden_sound"),
                                  ("a line, to somebody else or not known yet", 'the \\"blue\\" folder')], happenings(moment)
    text = "seeing: x\nthought: that cup is new\nactions:\n- talk: ask about the red cup\n- note: today: y"
    assert wish(text) == "that cup is new talk: ask about the red cup" and {"cup", "red"} <= nouns(wish(text)) and "note" not in nouns(wish(text))
    every = [("nothing new", 1, "", set(), ""), ("something happened", 2, moment, {"talk"}, text), ("something happened", 3, moment.replace("a red cup", "a tall plant"), {"act"}, "thought: the plant\nactions:\n- act: look")]
    page(every)
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    every = []
    for kind, at_us, moment, wished, texts in steps(sys.argv[1:]):
        every.append((kind, at_us, moment, wished, texts))
    # The answer's own words: `count.told` gives when it was answered.
    by_time = {at: text for (_, at), text in (every[0][4] if every else {}).items()}
    page([(kind, at_us, moment, wished, by_time.get(at_us, "")) for kind, at_us, moment, wished, _ in every])


if __name__ == "__main__":
    main()
