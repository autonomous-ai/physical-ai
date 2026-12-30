#!/usr/bin/env python3
"""A thought names somebody though nobody is there: from where does it have them? Out of the thinking's own record, no model; prints counts, never a word.
topics: none; the record of the memory the lamp was on

    names_somebody.py RECORD --day 2026-12-30 --from 08:02 --to 10:20
    names_somebody.py --test

Which thoughts, and what "names somebody" means, is `what_it_invents.py`'s: no face in view and `here.someone` false by `world/state`, and its own `the people:` names somebody who is there.
**What it was told, of each such thought:**
- *a face just now*: the world had one in the last minute. They may only have left, so these stand apart and are in no other row
- *a voice*: a line heard is in this moment that isn't told as nobody's, or somebody spoke in the last 30 s
- *a noise*: nothing but lines told as "nobody spoke" (`addressed_to`, `stream.rs`), and nobody spoke in the last 30 s (Quiet 2, 8215292358)
- *its own words*: what it wrote of the picture before, or its notes from the last step, both told to it again, name a person
- *neither*: then it is the picture alone, or something this doesn't look for
Told a voice or a noise and its own words, a thought stands in the row "both", so that neither is given the other's.
**And what it says it sees:** whether `seeing:` of the same answer has a person in it. Without one, `the people:` is no sight at all.

**Bars, set before any run,** with 20 thoughts and more on each side, a shuffle giving as much in at most 1 of 20:
- *a voice alone* names somebody at least twice as often as *neither*: a voice brings somebody into `the people:`. Taken for somebody *seen* only where `seeing:` has a person too
- *a noise alone* at least twice as often as *neither*: the label isn't what it goes by
- *its own words alone* at least twice as often as *neither*: it repeats itself
- of all that name somebody, half and more in *neither*: the picture is where to look
More than one can hold. **What it can't say:** whether somebody was in the picture whom the eyes had no face of, with their back to the lamp or far off. Its own words name them again too, and rightly then."""
import argparse
import datetime
import pathlib
import random
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import what_it_invents as invented  # noqa: E402
import with_me  # noqa: E402

sees = invented.sees
SHUFFLES, LEAST = 2_000, 20
ROWS = ("a face just now", "both", "a voice", "a noise", "its own words", "neither")
PERSON = re.compile(r"\b(someone|somebody|person|people|man|woman|men|women|colleagues?|visitors?|figures?|workers?|(?:he|she|they)(?='| (?:is|are|sits?|stands?|works?|looks?)\b))\b", re.I)
NOT = re.compile(r"\b(?:no|without|not|any|nor|or|never)\s+(?:an?\s+|other\s+|any\s+)?(?:person|people|one|man|woman|figures?|visitors?|colleagues?|somebody|someone|workers?)\b", re.I)
AGAIN = re.compile(r'^What you saw [^"\n]*"(.*)"$', re.M)
HEARD = re.compile(r"^Heard since the last moment:\n((?:[-\s].*\n?)+)", re.M)
NOBODYS = re.compile(r'"said_to": ?"nobody spoke"')
NOTES = "\nYour notes from your last step:"


def person(words):
    return bool(PERSON.search(NOT.sub(" ", words)))


def told(pages, world):
    """Which of ROWS a thought stands in."""
    ago = lambda *path: with_me.of(world, *path)  # noqa: E731
    face = ago("seen", "face_ms_ago")
    if isinstance(face, (int, float)) and face < 60_000:
        return ROWS[0]
    moment = pages[-1] if pages else ""
    spoke = ago("heard", "spoke_ms_ago")
    heard = [line for block in HEARD.findall(moment + "\n") for line in block.splitlines() if line.lstrip().startswith("- ")]
    voice = any(not NOBODYS.search(line) for line in heard) or isinstance(spoke, (int, float)) and spoke < 30_000
    own = " ".join(AGAIN.findall(moment)) + " " + " ".join(page.split(NOTES, 1)[1] for page in pages if NOTES in page)
    if person(own):
        return ROWS[1] if voice or heard else ROWS[4]
    return ROWS[2] if voice else ROWS[3] if heard else ROWS[5]


def thoughts(folder, since, until):
    """([(row, names somebody, `seeing:` has a person)], how many had a message whose words aren't in the record)"""
    parts, worlds, asked, out, missing = {}, {}, {}, [], 0
    for row in with_me.rows(folder):
        what, name, facts = row.get("what"), row.get("id"), row.get("facts") or {}
        if what == "part":
            parts[row["is"]] = row.get("text") or ""
        elif row.get("by") != "stream":
            continue
        elif what == "facts":
            worlds[name] = with_me.of(row, "words", "world") or {}
        elif what == "asked" and facts.get("round") == 1 and facts.get("cause") in ("clock", "change") and since <= row["at_ms"] < until:
            asked[name] = [with_me.told(one.get("content"), parts) for one in with_me.of(row, "words", "messages") or []]
        elif what == "answered" and name in asked and facts.get("ended") == "whole":
            pages, world, text = asked.pop(name), worlds.pop(name, {}), with_me.of(row, "words", "text") or ""
            people = sees.field(text, "the people")
            if not invented.nobody(world) or not people:
                continue
            if None in pages:
                missing += 1
                continue
            out.append((told(pages, world), invented.invents(people), person(sees.field(text, "seeing"))))
    return out, missing


def more(one, other):
    """Whether `one` ([bool]) is so at least twice as often as `other`, and by no chance; None: too few."""
    if min(len(one), len(other)) < LEAST:
        return None
    share = lambda some: sum(some) / len(some)  # noqa: E731
    gap = share(one) - share(other)
    if gap <= 0 or share(one) < 2 * share(other):
        return False
    marks, draw, hits = [*one, *other], random.Random(1), 0
    for _ in range(SHUFFLES):
        draw.shuffle(marks)
        hits += share(marks[:len(one)]) - share(marks[len(one):]) >= gap
    return hits * 20 <= SHUFFLES


def tell(found, missing=0):
    named = sum(name for _, name, _ in found)
    print(f"{len(found)} thoughts with nobody there, {named} name somebody" + (f"; {missing} left out, not all of their words are in the record" if missing else ""))
    print("\n| it was told | thoughts | names somebody | of 100 | of these, a person in `seeing:` too | names nobody, but a person in `seeing:` |\n|---|---:|---:|---:|---:|---:|")
    of = {}
    for name in ROWS:
        its = [one for one in found if one[0] == name]
        of[name] = [one[1] for one in its]
        yes = sum(of[name])
        print(f"| {name} | {len(its)} | {yes} | " + (f"{100 * yes / len(its):.1f}" if its else "–") + f" | {sum(a and b for _, a, b in its)} | {sum(b and not a for _, a, b in its)} |")
    say = {None: "too few to say", True: "**yes**", False: "not shown"}
    voice, noise, own = more(of["a voice"], of["neither"]), more(of["a noise"], of["neither"]), more(of["its own words"], of["neither"])
    apart = named - sum(of[ROWS[0]])
    alone = None if apart < LEAST else 2 * sum(of["neither"]) >= apart
    print(f"\n- a voice brings somebody in: {say[voice]}\n- a line told as nobody's does so too: {say[noise]}\n- it repeats its own words: {say[own]}\n- the picture is where to look: {say[alone]}")
    return voice, noise, own, alone


def test():
    assert person("a man at the desk") and person("They are typing") and not person("an empty desk, no people, no one") and not person("one cup, they hold pens") and not person("nobody or any person")
    saw = 'x\nWhat you saw in the first: "a man at a desk"\n'
    old = {"heard": {"spoke_ms_ago": 90_000}}
    assert told([saw], old) == "its own words" and told(["x"], old) == "neither" == told([], {})
    assert told([saw], {"heard": {"spoke_ms_ago": 5_000}}) == "both" and told(["Heard since the last moment:\n- a"], old) == "a voice"
    assert told(["entry" + NOTES + ' "someone is typing"', "x"], old) == "its own words" == told(["entry" + NOTES + ' "someone is typing"', 'What you saw before, 3 s ago: "a desk"'], old)

    assert told([saw], {"seen": {"face_ms_ago": 9_000}, **old}) == "a face just now" and told(["x"], {"seen": {"face_ms_ago": 61_000}}) == "neither"

    noise = 'Heard since the last moment:\n  (3 earlier, not told)\n  - 2 s ago: {"words":"hm","said_to":"nobody spoke"}\n'
    assert told([noise], old) == "a noise" and told([noise + "  - 1 s ago: {}\nYour camera's newest"], old) == "a voice" and told([noise + saw], old) == "both"

    def lamp(**chance):
        draw, names = random.Random(3), {"voice": "a voice", "noise": "a noise", "own": "its own words", "neither": "neither"}
        return [(names[row], draw.random() < chance[row], False) for row in chance for _ in range(300)]
    assert tell(lamp(voice=0.3, noise=0.05, own=0.05, neither=0.05)) == (True, False, False, False)
    assert tell(lamp(voice=0.05, noise=0.3, own=0.4, neither=0.05)) == (False, True, True, False)
    assert tell(lamp(voice=0.02, noise=0.02, own=0.02, neither=0.3)) == (False, False, False, True)
    assert tell([("neither", True, True)] * 5) == (None, None, None, None)
    whole()
    print("\ntest: green")


def whole():
    """Once through a made-up record, as the program reads one."""
    import json, tempfile  # noqa: E401
    rows = [{"what": "part", "is": "p", "text": "the opening"}]
    for n in range(4):
        name, world = f"s-{n}", {"people_in_view": 0, "here": {"someone": n == 3}, "heard": {"spoke_ms_ago": 1_000 if n == 1 else 90_000}}
        rows += [{"by": "stream", "id": name, "at_ms": 1_000 + n, "what": "facts", "words": {"world": world}},
                 {"by": "stream", "id": name, "at_ms": 1_000 + n, "what": "asked", "facts": {"round": 1, "cause": "clock"}, "words": {"messages": [{"content": {"part": "gone" if n == 2 else "p"}}, {"content": "A new moment."}]}},
                 {"by": "stream", "id": name, "at_ms": 1_500 + n, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": "seeing: a desk\nthe people: " + ("one, at the desk" if n == 1 else "no one here") + "\nactions:\n- none"}}]
    with tempfile.TemporaryDirectory() as folder:
        (pathlib.Path(folder) / "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        assert thoughts(folder, 0, 10_000) == ([("neither", False, False), ("a voice", True, False)], 1), thoughts(folder, 0, 10_000)


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default=datetime.datetime.now(with_me.ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000)  # noqa: E731
    found, missing = thoughts(given.record, ms(given.begin), ms(given.to))
    if not found:
        sys.exit(f"NOTHING READ from {given.begin} to {given.to}: is it the record of the memory the lamp was on? {missing} had words missing")
    return tell(found, missing)


if __name__ == "__main__":
    main()
