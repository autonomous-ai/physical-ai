#!/usr/bin/env python3
"""The small look is told that somebody, their clothes, how they sit and what they do are no thing. In the first films (print 4614, 31 December, #13270) it named one all the same in 11 of its 20 `thing` lines: "moved, somebody closer to the small round table". That begins a
thought, as a thing that has moved does, though somebody has only moved. How often on the lamp?

    python3 -B -I a_person_as_a_thing.py RECORD --day 2026-12-30 --from 08:02 --to 18:02      # on the lamp's own record; numbers alone, never a word of it
    python3 -B a_person_as_a_thing.py --film PRINT      # the same of a print of films
    python3 -B a_person_as_a_thing.py --test

Whom the line names is what stands behind "new,", "gone,", "moved," or "changed,", up to the first word that says where or how: "a woman in a red coat" is one, "a cup beside somebody" isn't, nor is "somebody's bag". It knows some thirty names for people; one it doesn't know passes for a thing, so the lamp's number is a "no fewer than".

**Bar, set before any count on the lamp (Reviewer 6, 31 December, 6:28):** of the finds (`thing` or `who`), a tenth and more are somebody who has neither come nor gone: then it is worth a mend. Under 40 finds there's no word on it."""
import argparse
import datetime
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "with-me"))
import with_me  # noqa: E402

HOW = r"(?:new|gone|moved|changed)\b[\s,:]*"
WHERE = re.compile(r"\b(?:in|on|with|to|from|at|near|who|standing|sitting|is|are|has|have|further|closer|wearing|reaching|beside|behind|by|of|now|next|between|holding)\b|[,;.(]", re.I)
WHO = re.compile(r"\b(?:somebody|someone|person|persons|people|man|men|woman|women|child|children|boy|girl|baby|toddler|kid|lady|guy|adult|figure|group|student|students|teacher|presenter|colleague|colleagues|worker|visitor|firefighter|he|she|they|them)\b(?!['’]s)", re.I)
SHAPE = ("looks with an older picture", "of these a find", "a thing alone", "a thing, and it's somebody", "of these with nobody who came or left")


def line_of(text, label):
    found = re.search(rf"^\W*{label}\W*?:[ *]*(.*)$", text or "", re.I | re.M)
    return found[1].strip().strip('"* ') if found else ""


def names_somebody(thing):
    """Whether a `thing` line, in the question's own form, names somebody."""
    if not re.match(HOW, thing, re.I):
        return False
    return bool(WHO.search(WHERE.split(re.sub("^" + HOW, "", thing, flags=re.I), 1)[0]))


def count(looks):
    """`looks`: [(the `thing` line, the `who` line)] of those that say that something has changed, or None for one that says no."""
    out = dict.fromkeys(SHAPE, 0)
    for look in looks:
        out[SHAPE[0]] += 1
        if look is None:
            continue
        thing, who = bool(re.match(HOW, look[0], re.I)), bool(re.match(r"(?:came|left)\b", look[1], re.I))
        somebody = names_somebody(look[0])
        out[SHAPE[1]] += thing or who
        out[SHAPE[2]] += thing and not somebody
        out[SHAPE[3]] += somebody
        out[SHAPE[4]] += somebody and not who
    return out


def of_record(folder, begin, end):
    for row in with_me.rows(folder):
        text = with_me.of(row, "words", "text")
        if row.get("what") == "answered" and isinstance(text, str) and begin <= (row.get("at_ms") or 0) < end and re.match(r"\W*changed\W*:", text, re.I):
            yield None if re.match(r"no\b", line_of(text, "changed"), re.I) else (line_of(text, "thing"), line_of(text, "who"))


def of_films(text):
    for line in text.splitlines():
        if re.match(r"\s*[\d.]+ s \| look ", line):
            found = line.split("FOUND ", 1)[1].split("  ||")[0] if "FOUND " in line else ""
            thing, _, who = found.partition(" + ")
            yield (thing, who or (thing if re.match(r"(?:came|left)\b", thing) else "")) if found else None


def tell(out):
    print("\n".join(f"- {name}: {many}" for name, many in out.items()))
    finds, only = out[SHAPE[1]], out[SHAPE[4]]
    word = "too few finds for a word on it" if finds < 40 else "worth a mend" if 10 * only >= finds else "seldom: nothing to mend"
    print(f"\n**somebody who has neither come nor gone, taken for a thing: {only} of {finds} finds · {word}**")
    return word


def test():
    for line, want in (("moved, somebody closer to the small round table", True), ("new, a woman in a teal top", True), ("moved, the firefighter in the foreground", True), ("gone, a cup beside somebody", False), ("moved, somebody's bag", False), ("new, a coat on the woman", False),
                       ("no", False), ("somebody moved", False), ("changed, the lamp, now lit by the man", False), ("new, the person's phone", False), ("New: two people at the door", True), ("moved, a manual", False), ("moved, the student in the red shirt", True), ("moved, the seated figure", True), ("moved, a student's bag", False)):
        assert names_somebody(line) is want, line
    films = "  11.0 s | look      | FOUND new, somebody standing there + came, somebody\n  12.0 s | look      | FOUND moved, somebody closer\n  13.0 s | look      | FOUND left, the man\n  14.0 s | look      | nothing new\n  15.0 s | look      | FOUND gone, a cup\n  15.0 s | THOUGHT   | (a find)\n"
    assert list(count(of_films(films)).values()) == [5, 4, 1, 2, 1]
    row = lambda text, at=5: {"what": "answered", "at_ms": at, "words": {"text": text}}  # noqa: E731
    kept = with_me.rows
    with_me.rows = lambda _: [row("changed: yes\nthing: moved, somebody\nwho: no"), row("changed: no"), row("**changed:** yes\n**thing:** new, a box\n**who:** came, a man"), row("thought: hm"), row("changed: yes\nthing: moved, he", 99), {"what": "asked", "at_ms": 5}]
    try:
        assert list(count(of_record("", 0, 10)).values()) == [3, 2, 1, 1, 1]
    finally:
        with_me.rows = kept
    of = lambda finds, only: tell(dict(zip(SHAPE, (300, finds, 0, only, only))))  # noqa: E731
    assert (of(39, 30), of(100, 10), of(100, 9)) == ("too few finds for a word on it", "worth a mend", "seldom: nothing to mend")
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--film", type=pathlib.Path)
    given.add_argument("--day")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.film:
        return tell(count(of_films(given.film.read_text(encoding="utf-8")))) and None
    if not given.record or not given.day:
        sys.exit(__doc__)
    at = lambda clock: datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1_000  # noqa: E731
    tell(count(of_record(given.record, at(given.begin), at(given.to))))


if __name__ == "__main__":
    main()
