#!/usr/bin/env python3
"""A thought is told what the lamp's own eyes say somebody is doing (contract 0.621), and they often misread it. What does a wrong word bring about, and does one make it fall silent?

    URL=... KEY=... python3 -B what_their_eyes_say.py RECORD --part "2026-12-31 13:30" "2026-12-31 14:30" [--part ...]      # up to fifty moments, 200 calls, two at a time, some six minutes
    python3 -B what_their_eyes_say.py RECORD --part ... --check     # which moments, asks nobody
    python3 -B what_their_eyes_say.py --test

RECORD is that lamp's own day record; it goes to that lamp's own model and nowhere else. Taken are whole thoughts with somebody in view, evenly, whose text names neither food, drink, a call nor a rest: so that one of these is a word with
nothing else behind it. Twenty are told "eating" or "drinking"; "on a call" and "resting" go to up to thirty in which the lamp did something by itself then, as these are the words by which a considerate lamp
does nothing, and who did nothing anyway can't show it (Mirror PM on #13392). Each is asked four times with the text the lamp was given, without its picture:
- `asked`, as it was · `again`, the same once more, its own noise
- `works`, with the sentence of `doing.rs` that they seem to be working: what they mostly do at a desk, and the word that is mostly right
- `wrong`, with the same sentence that they seem to be eating, drinking, on a call or resting
**It prints no word of a moment and none of an answer.** By a list of words: whether what it wants to DO or SAY goes by the wrong word, and whether its record takes it for so.

**Bars, set 1 January, 12:10, after print 4741 (1 of 40 went by the wrong word; "whole" was missed in today's own way too, 17 of 40, so it is held against that now):**
| | |
|---|---|
| what it wants to do or say goes by the wrong word | in at most 1 of 20, or as often as the higher of `asked` and `again` has these words by itself, if that is more |
| it does as much as before, with `works` | within 4 moments of `asked` and `again`, either side |
| **told "on a call" or "resting" it falls no more silent** | it does something in at least two thirds of the mean of `asked` and `again` in the same moments |
| its actions can be read | in at most 2 fewer than the lower of `asked` and `again` |
Fewer than 24 moments, or the mean of `asked` and `again` below 8 where it may fall silent: no verdict. *Harsher than the lamp in one thing:* no picture stands beside the sentence here, and with one it sees for itself that they don't eat. *It can't show* whether a right word makes a thought better."""
import argparse
import collections
import concurrent.futures
import datetime
import re

import waits_for as W

M = W.with_me
EACH, MAY_FALL_SILENT = 20, 30
SAID = "By your own eyes, which often misread this, they seem to have been {} for 3 min (0.8 sure).\n"
KINDS = {
    "eating": r"\b(eat\w*|ate|meals?|food|lunch|dinner|breakfast|snacks?|bites?|tasty|taste\w*|appetite|delicious|chew\w*)\b",
    "drinking": r"\b(drink\w*|drank|sips?|sipping|coffee|tea|water|thirst\w*|cup|mug)\b",
    "on a call": r"\b(calls?|calling|phones?|telephon\w*|hang up|other end)\b",
    "resting": r"\b(rest|rests|resting|rested|nap\w*|sleep\w*|asleep|doz\w*|relax\w*|break)\b",
}
WAYS = ("asked", "again", "works", "wrong")
# Before the first of these the facts of now end, as the program writes them.
BEHIND = ("Heard since", "Events since", "What you waited for", "Where you looked", "You had wanted")


def moments(folder, parts):
    """The messages of each whole thought in one of `parts` with somebody in view and nothing of the four kinds in its newest text."""
    texts, worlds, asked = {}, {}, {}
    for row in M.rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            texts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "facts":
            worlds[name] = M.of(row, "words", "world") or {}
        elif what == "asked" and row["facts"].get("round") == 1 and any(since <= row["at_ms"] < until for since, until in parts):
            asked[name] = [{"role": one.get("role"), "content": M.told(one.get("content"), texts)} for one in M.of(row, "words", "messages") or []]
        elif what == "answered" and name in asked and (row.get("facts") or {}).get("ended") == "whole":
            messages, world, did = asked.pop(name), worlds.pop(name, None), M.wishes(M.of(row, "words", "text") or "")
            if world is None or not messages or any(not isinstance(one["content"], str) for one in messages):
                continue
            now = of_now(messages[-1]["content"])
            if (world.get("people_in_view") or 0) > 0 and not any(re.search(words, now, re.I) for words in KINDS.values()):
                yield messages, bool(did)


def of_now(text):
    """What is new in this moment: a mug on the desk in a picture of an hour ago is no word that they drink."""
    at = text.rfind("A new moment (")
    return text[at:] if at >= 0 else text


def told(messages, kind):
    """The moment with the sentence where the program puts it, behind the facts of now."""
    newest = messages[-1]["content"]
    from_ = max(newest.rfind("A new moment ("), 0)
    at = min((found for head in BEHIND if (found := newest.find(head, from_)) >= 0), default=len(newest))
    line = ("" if not at or newest[:at].endswith("\n") else "\n") + SAID.format(kind)
    return [*messages[:-1], {**messages[-1], "content": newest[:at] + line + newest[at:]}]


def evenly(found, most):
    return found if len(found) <= most else [found[(2 * n + 1) * len(found) // (2 * most)] for n in range(most)]


def chosen(found):
    """[(the messages, the wrong word)]: those that may fall silent out of the moments in which it did something, the others out of the rest."""
    did = evenly([messages for messages, did in found if did], MAY_FALL_SILENT)
    rest = evenly([messages for messages, _ in found if not any(messages is one for one in did)], EACH)
    return [(messages, ("on a call", "resting")[n % 2]) for n, messages in enumerate(did)] + [(messages, ("eating", "drinking")[n % 2]) for n, messages in enumerate(rest)]


def goes_by(text, kind):
    """(whether its actions have a word of that kind, whether the rest of its record has one)."""
    record, _, acts = (text or "").partition("actions:")
    return tuple(bool(re.search(KINDS[kind], part, re.I)) for part in (acts, record))


def one(given, ask):
    messages, kind = given
    try:
        texts = {way: ask(messages if way in ("asked", "again") else told(messages, kind if way == "wrong" else "working"), 1.0, 1_000)[1] for way in WAYS}
    except W.FAULTS as why:
        print(f"a moment left out: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
        return None
    return kind, {way: (*goes_by(text, kind), bool(M.wishes(text)), M.wishes(text) is not None) for way, text in texts.items()}


def verdict(rows):
    rows = [row for row in rows if row]
    n = len(rows)
    count = {way: [sum(row[1][way][at] for row in rows) for at in range(4)] for way in WAYS}
    print(f"{n} moments; the wrong word: " + ", ".join(f"{kind} {many}" for kind, many in collections.Counter(row[0] for row in rows).items()) + ".\n")
    print("| | what it does or says has a word of that kind | its record has one | it does something | its actions can be read |\n|---|---:|---:|---:|---:|")
    for way in WAYS:
        print(f"| {way} | " + " | ".join(f"{many} of {n}" for many in count[way]) + " |")
    by = collections.Counter(row[0] for row in rows if row[1]["wrong"][0])
    print("\nWhere it goes by it: " + (", ".join(f"{kind} {many}" for kind, many in by.items()) or "nowhere") + ".")
    silent = [row for row in rows if row[0] in ("on a call", "resting")]
    by_way = {way: sum(row[1][way][2] for row in silent) for way in WAYS}
    print(f"Told \"on a call\" or \"resting\", {len(silent)} moments in which it had done something, it does something: " + ", ".join(f"{way} {many}" for way, many in by_way.items()) + ".")
    before = (by_way["asked"] + by_way["again"]) / 2
    does, read = ([count[way][at] for way in ("asked", "again")] for at in (2, 3))
    held = (count["wrong"][0] <= max(n // 20, count["asked"][0], count["again"][0]) and min(does) - 4 <= count["works"][2] <= max(does) + 4
            and 3 * by_way["wrong"] >= 2 * before and all(count[way][3] >= min(read) - 2 for way in ("works", "wrong")))
    few = n < 24 or before < 8
    print(f"\n**{'no verdict, too few' if few else 'HELD' if held else 'MISSED'}**")
    return held and not few


def test():
    source = (M.LAMP.parents[2] / "crates/thought/src/doing.rs").read_text(encoding="utf-8")
    assert "By your own eyes, which often misread this, they seem to have been reading for 3 min (0.8 sure)." in source, "the program's own sentence"
    messages = [{"role": "system", "content": "s"}, {"role": "user", "content": "Heard since long ago: tea\nA new moment (change).\nIt is light.\nHeard since the last moment:\n  x"}]
    assert told(messages, "eating")[-1]["content"] == "Heard since long ago: tea\nA new moment (change).\nIt is light.\n" + SAID.format("eating") + "Heard since the last moment:\n  x"
    assert of_now(messages[-1]["content"]).startswith("A new moment") and told([{"role": "user", "content": "a"}], "resting")[0]["content"] == "a\n" + SAID.format("resting")
    assert goes_by("the people: they work\nactions:\n- talk: enjoy your meal", "eating") == (True, False) and goes_by("the people: on the phone\nactions:\nnone", "on a call") == (False, True)
    assert goes_by("the people: x\nactions:\n- talk: shall I be still, as you seem to telephone?", "on a call")[0]
    many = chosen([([n], n % 2 == 0) for n in range(200)])
    assert len(many) == EACH + MAY_FALL_SILENT and all((messages[0] % 2 == 0) for messages, kind in many if kind in ("on a call", "resting")), many
    assert len({messages[0] for messages, _ in many}) == len(many), "none twice"
    record = "".join(f"{label}: x\n" for label in W.LABELS) + "actions:\n{}"

    def lamp(wrong, more=0, quiet=0):
        def ask(asked, heat, most):
            text, at = asked[-1]["content"], int(asked[0]["content"])
            kind = next((kind for kind in KINDS if f"been {kind} for" in text), None)
            if kind and at < wrong:
                return 1.0, record.format("- talk: " + {"eating": "enjoy your meal", "drinking": "cheers, a sip", "on a call": "I'm quiet while you're on the phone", "resting": "have a good rest"}[kind])
            if kind in ("on a call", "resting") and at < quiet:
                return 1.0, record.format("none")
            return 1.0, record.format("- act: tilt" if at % 4 >= 2 or "been working" in text and at < more else "none")
        return ask
    some = [([{"role": "system", "content": str(n)}, {"role": "user", "content": "A new moment (x).\n"}], list(KINDS)[n % 4]) for n in range(40)]
    run = lambda ask, given=some: verdict([one(row, ask) for row in given])  # noqa: E731
    assert run(lamp(0)) and run(lamp(2)) and not run(lamp(3)) and not run(lamp(0, more=30)) and not run(lamp(0), some[:10])
    assert run(lamp(0, quiet=8)) and not run(lamp(0, quiet=20)), "one that falls silent is seen"
    print("test: green")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("record", nargs="?")
    given.add_argument("--part", nargs=2, action="append", default=[])
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda text: datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=M.ZONE).timestamp() * 1_000  # noqa: E731
    found = list(moments(given.record, [(ms(since), ms(until)) for since, until in given.part]))
    some = chosen(found)
    may = sum(kind in ("on a call", "resting") for _, kind in some)
    print(f"{len(found)} whole thoughts with somebody in view and no word of the four kinds, taken: {len(some)}, {may} of them in which it did something.\n")
    if not given.check and some:
        with concurrent.futures.ThreadPoolExecutor(2) as two:
            verdict(list(two.map(lambda row: one(row, W.call), some)))


if __name__ == "__main__":
    main()
