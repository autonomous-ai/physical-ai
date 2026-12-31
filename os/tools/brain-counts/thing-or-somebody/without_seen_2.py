#!/usr/bin/env python3
"""The look beside an older picture without its longest line, once more: two wordings that keep what somebody does. (`describe-again.md`; the PM on #13331, 31 December, 20:11)

`without_seen.py` (print 4694): nothing lost of what came, went or is new, but what somebody does was told 34 times and not 48. In each of those pairs the short page had said "changed: no" where only a mouth, the eyes or the hands
were different. `changed` stands before `seen` in the answer, so writing `seen` hadn't helped it: that line alone had told the model that a face and what they do count. So the page has to say that itself:

- **counts:** the four lines as they were, and "changed" is said to be yes also when it is only their face, their mouth, their hands or where they look
- **first:** `doing` is asked first, before `changed`, so that they are looked at before it's decided (the PM's). `describe::read` would have to read it there; here it's put in its place before it is read.

    URL=… KEY=… python3 -B without_seen_2.py        870 calls, four at once, on a Mac (`sips`); it ends at a refusal
    python3 -B without_seen_2.py --from PRINT
    python3 -B without_seen_2.py --page counts|first
    python3 -B without_seen_2.py --test

**Bars, before any call, for each wording by itself against `today` of the same run:** all those of `without_seen.py`, unchanged, and two more, as a page that says "yes" to everything would hold those:
- two pictures of the same (30 asks): "changed: yes" at most once more than today
- what somebody does, where they only moved: at most 8 more than today of 86. More would be news that nobody is told today, and thoughts begun by it.
Both hold: the one with fewer letters goes in. Neither: today's page stays, and there is no third try on these pairs, or one of them holds by chance."""
import argparse, os, pathlib, re, sys, tempfile  # noqa: E401

import without_seen
from apart import asked

NEW = ("counts", "first")
WHAT = "someone or something came, left, moved or does something new."
LINE = re.compile(r"^(pair · [a-z ]+ · \S+ · )(today|counts|first)( · .*)$")
YES = re.compile(r"^pair · same · \S+ · (\w+) · \d · .*? s · changed: yes")


def pages():
    both = without_seen.pages()
    short = both["short"]
    assert short.count(WHAT) == 1, "the page has changed"
    counts = short.replace(WHAT, WHAT[:-1] + ", also when it is only their face, their mouth, their hands or where they look.")
    doing = re.findall(r"^doing: .*\n", short, re.M)
    assert len(doing) == 1 and short.count("\nchanged: yes or no\n") == 1 and short.count("leave the other three lines empty") == 1, "the page has changed"
    first = short.replace(doing[0], "").replace("\nchanged: yes or no\n", "\n" + doing[0].replace("doing: what they do now", "doing: if somebody is there, what they do now") + "changed: yes or no\n")
    return {"today": both["today"], "counts": counts, "first": first.replace("leave the other three lines empty", "leave the two lines behind it empty")}


def in_place(text):
    """An answer that begins with `doing`, in the order the program reads."""
    lines = [line for line in text.strip().splitlines() if line.strip()]
    if lines and re.match(r"^\W*doing\W*?:", lines[0], re.I):
        lines = lines[1:] + lines[:1]
    return "\n".join(lines)


def marked(case, way, text):
    return without_seen.marks(case, "today", text) if way == "today" else without_seen.marks(case, "short", in_place(text) if way == "first" else text)


def verdict(lines, asked_of=870):
    held = {}
    for way in NEW:
        print(f"\n## {way}")
        own = [found[1] + ("short" if found[2] == way else "today") + found[3] for line in lines if (found := LINE.match(line)) and found[2] in (way, "today")]
        misses = without_seen.verdict(own, asked_of * 2 // 3)
        yes = {one: sum((found := YES.match(line)) is not None and found[1] == one for line in lines) for one in ("today", way)}
        does = {one: sum(line.startswith("pair · moved · ") and f" · {one} · " in line and " · does · " in line for line in lines) for one in ("today", way)}
        print(f"two pictures of the same, \"changed: yes\": today {yes['today']}, {way} {yes[way]}")
        if not (misses and misses[0].startswith("no verdict")):
            misses += [what for what, missed in ((f"{yes[way] - yes['today']} more changed where nothing was", yes[way] > yes["today"] + 1), (f"{does[way] - does['today']} more say what somebody does", does[way] > does["today"] + 8)) if missed]
        held[way] = misses
        print(f"**{way}: {'HELD, with the two more' if not misses else '; '.join(misses)}**")
    return held


def test():
    page = pages()
    assert all("\nseen: " not in page[way] and page[way].count("\ndoing: ") == 1 for way in NEW) and "where they look" in page["counts"] and page["first"].index("\ndoing: ") < page["first"].index("\nchanged: ")
    turned = "doing: they type\nchanged: yes\nthing: gone, a red box\nwho: no"
    assert marked("gone", "first", turned) == ("YES", "does") and marked("moved", "first", "doing: they type\nchanged: no\nthing:\nwho:") == ("no", "–")
    assert marked("gone", "counts", "changed: yes\nthing: gone, a red box\nwho: no\ndoing: they type") == ("YES", "does")
    fields = without_seen.in_fields
    shown = [(str(n), n, [case for case in fields.CASES if case not in fields.WHO and fields.wanted(n, case)], {name: name for two in fields.CASES.values() for name in two}) for n in range(1, 46)]
    shown += [(f"w{n}", None, list(fields.WHO), {name: name for name in ("with", "without")}) for n in range(6)]
    names = {two: case for case, two in fields.CASES.items()}

    def lamp(fault=""):
        turn = []

        def ask(prompt, *two):
            case = names[tuple(two)]
            way = "today" if "\nseen: " in prompt else "counts" if "where they look" in prompt else "first"
            bad = way == "counts" and fault
            turn.append(way)
            thing = {"came": "new, a red box", "gone": "gone, a red box", "shifted": "moved, a red box", "lit": "changed, the screen"}.get(case, "no")
            who = {"somebody came": "came, somebody", "somebody went": "left, somebody"}.get(case, "no")
            quiet = case == "same" and bad != "eager" or case == "moved" and (bad == "blind" or bad != "eager" and turn.count(way) % 2)
            if bad == "lost" and case == "came":
                thing = "no"
            doing = "doing: they type"
            if quiet:
                return (doing + "\n" if way == "first" else "") + "changed: no\nthing:\nwho:" + ("" if way == "first" else "\ndoing:") + ("\nseen: " + "A desk. " * 40 if way == "today" else "")
            body = f"changed: yes\nthing: {thing}\nwho: {who}"
            return doing + "\n" + body if way == "first" else body + "\n" + doing + ("\nseen: " + "A desk. " * 60 if way == "today" else "")
        return ask
    without_seen.AT_ONCE = 1
    for fault, word in (("", None), ("lost", "lost"), ("blind", "fewer say what somebody does"), ("eager", "more changed where nothing was")):
        lines, many = without_seen.run(shown, lamp(fault), page, marked)
        held = verdict(lines, many)
        assert many == 870 and not held["first"] and (not held["counts"] if word is None else any(word in miss for miss in held["counts"])), (fault, many, held)
    assert all(misses[0].startswith("no verdict") for misses in verdict(lines[:500]).values())
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--page", choices=NEW)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.page:
        return print(pages()[given.page])
    if given.printed:
        return verdict(given.printed.read_text(encoding="utf-8").splitlines())
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    with tempfile.TemporaryDirectory() as made:
        verdict(*without_seen.run(without_seen.in_fields.rooms(pathlib.Path(made)), asked, pages(), marked))


if __name__ == "__main__":
    main()
