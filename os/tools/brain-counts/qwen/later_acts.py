#!/usr/bin/env python3
"""Each small act of its own costs the lamp a whole thought today: at a quiet desk 81 thoughts in 38 minutes for 40 different things an hour, and with 24 thoughts it did 13 (tests-9674 on #13392, 2 January). Can one thought ask for
several, each with its own "in about ..."? Nothing of it is built: this is asked first.

    URL=... KEY=... python3 -B later_acts.py --quiet RECORD SINCE UNTIL --line RECORD SINCE UNTIL [--office RECORD SINCE UNTIL] [--alone RECORD SINCE UNTIL] [--sheet FOLDER]      # some 42 moments, 168 calls, two at a time
    python3 -B later_acts.py --quiet ... --line ... --check      # how many moments, asks nobody
    python3 -B later_acts.py --test

SINCE and UNTIL as "2027-01-02 05:23". RECORD is that lamp's own day record; it goes to that lamp's own model and nowhere else. **It prints numbers alone.** With `--sheet` it writes what two blind readers need into a folder of this Mac: that has words of
what the lamp saw in it and stays there.
- `--quiet`: a quiet desk on a head on which a glance begins no thought while nobody talks (S+B+Q, 2 January 5:23 to 6:02). *Its thoughts come as far apart as they would with a list, so each list can be laid over what really came next.* All are taken.
- `--line`: the same film on the head that's in line (S+B, 4:05 to 4:44): what it did there, by the same ruler.
- `--office`, `--alone`: up to 12 and 6 moments, evenly.
Each is asked four times with the text the lamp was given, without its picture: `today`, `today again` with today's page, `later`, `later again` with one kind of action more (KIND, ROOM and EXAMPLE below).

**Bars, set on 2 January, 6:12, those on even steps and on what can't be done at 6:13, before any run.** The mean of both askings each:
| | |
|---|---|
| quiet moments with a list of two or more | 3 of 4 |
| items of a list that aren't what it did in the last ten minutes, by what it was told | 2 of 3 |
| lists with the same thing twice | none of 20 |
| lists of two and more in even steps ("3, 6, 9") | at most 1 of 4 |
| items that are no act and no look, or without a time | at most 1 of 20 |
| what an item is for names something that stands in the moment (Quiet 2's bar) | 9 of 10 |
| acts asked for at once, moments with any | within 1 of 10 of today's page |
| its actions can be read | in at most 2 fewer |
| **laid over that film: things that are no repeat of the last ten minutes, an hour** | **at least three quarters of `--line`'s** |
| two blind readers, by the sheet: would a cat do that here, now? | no more noes than for what it asks for at once today |
An item counts as come only if its time lies before the next thought of that film: with that thought the list is gone. Fewer than 16 quiet moments: no verdict.
Beside them, no bar: which acts it asks for, as only four are small enough today and more can be drawn. It prints the names it knows and nothing else of an answer.
*It can't show* what somebody in the room makes of it, nor whether `pai-act` lets it out at its time; and a list may itself change what comes next."""
import argparse
import concurrent.futures
import csv
import datetime
import pathlib
import random
import re

import waits_for as W

M = W.with_me
OFFICE, ALONE, FEW, LATELY = 12, 6, 16, 600
WAYS = ("today", "today again", "later", "later again")
BEFORE = "- talk: a remark or a question of your own:"
# Quiet 2's words (`by-and-by/small_acts.py`, 8293344564), with looks, and with the PM's sentence on the empty list (8293372712).
KIND = ("- later: a small thing you will do of your own accord in the next minutes, while you have the time to yourself: one of your acts that show you at ease or busy by yourself, or a look to one side, in about how many minutes, and what for: "
        "(the act, or look and the side); in (minutes); (what for). Up to four such lines, each at the time it would come to you. They go by themselves, with no moment for them; as soon as something happens the rest of them is gone. Your next moment tells you which you did. "
        "Beside somebody deep in work, and whenever you are content to rest, no such line is right.\n")
MOST = "At most one act, one light and one talk action in a step."
ROOM = MOST + " The later ones come beside them."
NONE = "waits for: (what you would look up for now); again in (minutes)\nactions: none"
EXAMPLE = "waits for: (what you would look up for now); again in (minutes)\nactions:\n- later: (the act, or look and the side); in (minutes); (what for)\n- later: (another, of another kind); in (minutes); (what for)"
ITEM = re.compile(r"^- *later *: *(.*)$", re.M | re.I)
PARTS = re.compile(r"^\W*(?:(act|look) *:? +)?([a-z][a-z0-9_ ]*?)\W*; *in (?:about )?(\d+(?:\.\d+)?)\W*(?:min\w*)?\W*(?:;(.*))?$", re.I)
SMALL = ("small_stretch", "look_lazily", "look_over_desk", "follow_something")
NOW = re.compile(r"^- *(act|look|light) *: *([a-z0-9_ ]+)", re.M | re.I)
DID = re.compile(r"(\d+) (s|min) ago, your act: \W?(act|look|light) ([a-z0-9_ ]+)", re.I)


def known():
    """The names of its acts, and where it can look."""
    return {file.stem for file in (M.LAMP.parents[2] / "acts/acts").glob("*.py")} | {"left", "right", "up", "down", "desk", "person", "wall", "glance", "turn_away", "stand", "fold", "shift"}


def thing(kind, what):
    return kind.lower(), re.sub(r"[ _]+", "_", what.strip().lower())


def later(text):
    """(each item that can be read as (thing, minutes), how many can't, what each that can be read is for)."""
    lines = ITEM.findall((text or "").split("actions:")[-1])
    found = [PARTS.match(line.strip()) for line in lines]
    found = [None if one and one[2].split()[0].lower() in ("talk", "light", "note", "task", "none") else one for one in found]
    return [(thing(one[1] or "act", one[2]), float(one[3])) for one in found if one], sum(one is None for one in found), [(one[4] or "").strip() for one in found if one]


def stands_there(why, newest):
    """Whether what an item is for names something of the moment: a word of four letters and more, or its stem."""
    return any(word[:5] in newest.lower() for word in re.findall(r"[a-z]{4,}", why.lower()) if word not in ("some", "something", "just", "little", "with", "from", "that", "this", "there", "been", "have", "after", "while"))


def at_once(text):
    found = [thing(*one) for one in NOW.findall((text or "").split("actions:")[-1])]
    return [one for one in found if one[1] not in ("none", "nothing")]


def lately(newest):
    """What the moment says it did in the last ten minutes."""
    return {thing(kind, what) for n, unit, kind, what in DID.findall(newest) if int(n) * (60 if unit == "min" else 1) <= LATELY}


def even(items):
    at = [minutes for _, minutes in items]
    return len(at) > 1 and len({round(b - a, 2) for a, b in zip([0, *at], at)}) == 1


def thoughts(folder, since, until):
    """(when in seconds, the messages, the answer) of each whole thought between the two, in their order."""
    texts, asked, found = {}, {}, []
    for row in M.rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            texts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "asked" and row["facts"].get("round") == 1 and since <= row["at_ms"] < until:
            messages = [{"role": one.get("role"), "content": M.told(one.get("content"), texts)} for one in M.of(row, "words", "messages") or []]
            asked[name] = (row["at_ms"] / 1_000, messages)
        elif what == "answered" and name in asked and (row.get("facts") or {}).get("ended") == "whole":
            at_s, messages = asked.pop(name)
            if messages and all(isinstance(one["content"], str) for one in messages):
                found.append((at_s, messages, M.of(row, "words", "text") or ""))
    return sorted(found, key=lambda one: one[0])


def fits(messages):
    """Whether the page it was asked with is the one the new words belong into."""
    return all(sum(one["content"].count(was) for one in messages) == 1 for was in (BEFORE, MOST, NONE))


def with_later(messages):
    return [{**one, "content": one["content"].replace(BEFORE, KIND + BEFORE).replace(MOST, ROOM).replace(NONE, EXAMPLE)} for one in messages]


def evenly(found, most):
    return found if len(found) <= most else [found[(2 * n + 1) * len(found) // (2 * most)] for n in range(most)]


def no_repeats(did, hours):
    """Of (when in seconds, what), how many an hour weren't done in the ten minutes before."""
    did = sorted(did)
    return sum(all(what != was or at - before > LATELY for before, was in did[:n]) for n, (at, what) in enumerate(did)) / hours


def laid_over(answers, ends):
    """What would have been done of each (when, answer): at once, and of its list what comes before the next thought."""
    did = []
    for (at_s, text), end in zip(answers, [at for at, _ in answers[1:]] + [ends]):
        did += [(at_s, what) for what in at_once(text)]
        did += [(at_s + 60 * minutes, what) for what, minutes in later(text)[0] if at_s + 60 * minutes < end]
    return did


def one(given, ask):
    group, at_s, messages = given
    try:
        texts = {way: ask(with_later(messages) if way.startswith("later") else messages, 0.3, 1_200)[1] for way in WAYS}
    except W.FAULTS as why:
        print(f"a moment left out: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
        return None
    return group, at_s, lately(messages[-1]["content"]), texts, messages[-1]["content"]


def sheet(rows, folder):
    """What two blind readers get, and the key apart from it: what each item was asked for by is in the key alone."""
    lines = []
    for n, (group, _, _, texts, _) in enumerate(rows):
        there = " · ".join(filter(None, (W.field(texts["today"], label) for label in ("seeing", "the people", "listening"))))
        for way in WAYS:
            new = way.startswith("later")
            items = [what for what, _ in later(texts[way])[0]] if new else at_once(texts[way])
            lines += [(there, " ".join(what), f"{n} {group} {way}") for what in items[:3]]
    random.Random(13392).shuffle(lines)
    folder = pathlib.Path(folder)
    folder.mkdir(mode=0o700, parents=True, exist_ok=True)
    for name, head, each in (("sheet.csv", ("row", "what is there", "what it does", "would a cat do that here, now? yes or no"), lambda at, line: (at, line[0], line[1], "")), ("key.csv", ("row", "asked for by"), lambda at, line: (at, line[2]))):
        with open(folder / name, "w", newline="", encoding="utf-8") as out:
            csv.writer(out).writerows([head, *(each(at, line) for at, line in enumerate(lines))])
    print(f"The sheet: {len(lines)} rows, in the folder that was named.")


def verdict(rows, line, span):
    rows = [row for row in rows if row]
    quiet = sorted((row for row in rows if row[0] == "quiet"), key=lambda row: row[1])
    since, until = span
    hours = (until - since) / 3_600
    mean = lambda ways, of: sum(of(way) for way in ways) / 2  # noqa: E731
    old, new = WAYS[:2], WAYS[2:]
    lists = [(row, later(row[3][way])) for row in rows for way in new]
    items = [(row, what) for row, (found, *_) in lists for what, _ in found]
    bad, several = sum(unread for _, (_, unread, _) in lists), [found for _, (found, *_) in lists if len(found) > 1]
    whys = [stands_there(why, row[4]) for row, (*_, each) in lists for why in each]
    with_two = mean(new, lambda way: sum(len(later(row[3][way])[0]) > 1 for row in quiet))
    other = sum(what not in row[2] for row, what in items)
    twice = sum(len({what for what, _ in found}) < len(found) for found in several)
    evens = sum(map(even, several))
    acts = lambda way: sum(bool(at_once(row[3][way])) for row in rows)  # noqa: E731
    can = lambda way: sum(M.wishes(row[3][way]) is not None for row in rows)  # noqa: E731
    film = lambda way: no_repeats(laid_over([(row[1], row[3][way]) for row in quiet], until), hours)  # noqa: E731
    was = no_repeats(laid_over(*line[:2]), line[2]) if line else 0
    print(f"{len(rows)} moments, {len(quiet)} at the quiet desk.\n\n| | today | later |\n|---|---:|---:|")
    print(f"| moments with an act, a look or a light at once | {mean(old, acts):.1f} | {mean(new, acts):.1f} |\n| its actions can be read | {mean(old, can):.1f} | {mean(new, can):.1f} |\n| no repeats an hour, laid over the quiet film | {mean(old, film):.1f} | {mean(new, film):.1f} |")
    print(f"\nThe head in line on that film, by the same ruler: {was:.1f} an hour.\nLists of two and more: {with_two:.1f} of {len(quiet)} quiet moments · items: {len(items)}, other than lately {other}, not to be read {bad} · the same twice in {twice} of {len(several)} lists, even steps in {evens}")
    times = sorted(minutes for _, (found, *_) in lists for _, minutes in found)
    if times:
        print(f"In about how many minutes: a tenth up to {times[len(times) // 10]:g}, the middle {times[len(times) // 2]:g}, the longest {times[-1]:g}. Kinds: " + ", ".join(f"{kind} {sum(what[0] == kind for _, what in items)}" for kind in ("act", "look")))
        each = {}
        for _, what in items:
            # A name of its own making could say what it saw: those are only counted.
            what = what if what[1] in known() else (what[0], "of its own making")
            each[what] = each.get(what, 0) + 1
        print(f"What for, something that stands there: {sum(whys)} of {len(whys)}. Of the acts {sum(n for what, n in each.items() if what[1] in SMALL)} are among the four that are small enough (Peter-actor, 8293407833). Asked for: " + ", ".join(f"{' '.join(what)} {n}" for what, n in sorted(each.items(), key=lambda one: -one[1])[:30]))
    held = {"lists": 4 * with_two >= 3 * len(quiet), "other than lately": bool(items) and 3 * other >= 2 * len(items), "none twice": 20 * twice <= len(several), "not even": 4 * evens <= len(several), "can be done": 20 * bad <= len(items) + bad, "what for": bool(whys) and 10 * sum(whys) >= 9 * len(whys),
            "at once": 10 * abs(mean(new, acts) - mean(old, acts)) <= len(rows), "can be read": mean(new, can) >= mean(old, can) - 2, "laid over the film": was > 0 and 4 * mean(new, film) >= 3 * was}
    print("\n" + " · ".join(f"{what}: {'HELD' if ok else 'MISSED'}" for what, ok in held.items()))
    few = len(quiet) < FEW or not line
    print(f"\n**{'no verdict, too few' if few else 'HELD, but for the readers' if all(held.values()) else 'MISSED'}**")
    return all(held.values()) and not few


def test():
    page = (M.LAMP / "thought/record.md").read_text(encoding="utf-8")
    system = [{"role": "system", "content": page}]
    assert fits(system), "the page's own words"
    changed = with_later(system)[0]["content"]
    assert KIND in changed and ROOM in changed and EXAMPLE in changed and NONE not in changed
    assert changed.replace(KIND, "").replace(ROOM, MOST).replace(EXAMPLE, NONE) == page
    found, bad, whys = later("actions:\n- act: nod\n- later: small_stretch; in 3; folded for long\n- later: look: left; in about 7 minutes; the window\n- later: act: bob; in 12\n- later: talk: hello; in 2; them\n- later: act: lean\n- later: look right; in 4; the door")
    assert found == [(("act", "small_stretch"), 3), (("look", "left"), 7), (("act", "bob"), 12), (("look", "right"), 4)] and bad == 2 and whys == ["folded for long", "the window", "", "the door"], (found, bad, whys)
    assert stands_there("the window", "A window is open") and not stands_there("something there", "something there") and not stands_there("", "x")
    assert at_once("actions:\n- act: nod\n- later: act: lean; in 3\n- talk: hi") == [("act", "nod")] and at_once("actions:\n- act: none") == []
    assert lately("  - 9 s ago, your act: act lean (did)\n  - 12 min ago, your act: act nod\n  - 2 min ago, your act: look left") == {("act", "lean"), ("look", "left")}
    timed = lambda *at: [(("act", str(n)), m) for n, m in enumerate(at)]  # noqa: E731
    assert set(SMALL) <= known() and "lean" in known()
    assert even(timed(3, 6, 9)) and not even(timed(2, 7)) and not even(timed(4)) and not even(timed(3, 6, 10))
    assert no_repeats([(0, "a"), (60, "a"), (700, "a"), (30, "b")], 1) == 3
    assert laid_over([(0, "actions:\n- act: nod\n- later: act: lean; in 1; x\n- later: look: up; in 5; y"), (200, "actions: none")], 900) == [(0, ("act", "nod")), (60, ("act", "lean"))], "what comes next wipes the rest"
    acts = ["lean", "stretch", "tilt", "curious", "peek", "bob", "nod", "shift"]
    rows = [("quiet", 100.0 * n, system + [{"role": "user", "content": f"A new moment ({n}).\nA cup stands there, by the lamp's cup of pens, the cups.\n  - 1 min ago, your act: act {acts[n % 8]} (did)\n"}]) for n in range(24)]
    line = ([(30.0 * n, f"actions:\n- act: {acts[n % 8]}{n // 8}") for n in range(80)], 2_400, 2 / 3)

    def lamp(times=(0.3, 0.8, 1.4), same=False, none=0, acts_now=0, broken=0, talks=False, why="their cups"):
        def ask(messages, heat, most):
            n, new = int(re.search(r"\((\d+)\)", messages[-1]["content"])[1]), "- later: a small" in messages[0]["content"]
            does = f"- act: {acts[(n + 5) % 8]}{n}\n" if n % 4 == 0 or new and n < acts_now else ""
            kinds = ["talk: hello" if talks else f"act: {acts[n % 8] if same else acts[(n + at + 1) % 8] + str(n)}" for at in range(len(times))]
            items = "".join(f"- later: {kind}; in {at}; {why}\n" for kind, at in zip(kinds, times)) if new and n >= none else ""
            return 1.0, "seeing: a desk\n" + ("" if new and n < broken else "actions:\n" + (does + items or "- act: none"))
        return ask
    run = lambda ask, given=rows, beside=line: verdict([one(row, ask) for row in given], beside, (0, 2_400))  # noqa: E731
    assert run(lamp())
    assert not run(lamp(times=(0.5, 1, 1.5))), "even steps"
    assert not run(lamp(same=True)), "what it did lately, and the same twice"
    assert not run(lamp(none=8)) and not run(lamp(acts_now=14)) and not run(lamp(broken=3)) and not run(lamp(talks=True))
    assert not run(lamp(why="an elephant")), "what for"
    assert not run(lamp(times=(4, 9, 20))), "the next thought comes before any of it"
    assert not run(lamp(), rows[:12]) and not run(lamp(), rows, None), "too few"
    print("test: green")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name in ("quiet", "line", "office", "alone"):
        given.add_argument(f"--{name}", nargs=3, metavar=("RECORD", "SINCE", "UNTIL"))
    given.add_argument("--sheet")
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda text: datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=M.ZONE).timestamp() * 1_000  # noqa: E731
    of = lambda part: thoughts(part[0], ms(part[1]), ms(part[2])) if part else []  # noqa: E731
    some = [(name, at_s, messages) for name, part, most in (("quiet", given.quiet, 60), ("office", given.office, OFFICE), ("alone", given.alone, ALONE)) for at_s, messages, _ in evenly([one for one in of(part) if fits(one[1])], most)]
    print("Taken: " + ", ".join(f"{sum(one[0] == name for one in some)} {name}" for name in ("quiet", "office", "alone")) + ".")
    line = None
    if given.line:
        done = [(at_s, text) for at_s, _, text in of(given.line)]
        line = (done, ms(given.line[2]) / 1_000, (ms(given.line[2]) - ms(given.line[1])) / 3_600_000)
        print(f"The head in line: {len(done)} thoughts.\n")
    if given.check or not some or not given.quiet:
        return None
    with concurrent.futures.ThreadPoolExecutor(2) as two:
        rows = [row for row in two.map(lambda row: one(row, W.call), some) if row]
    verdict(rows, line, (ms(given.quiet[1]) / 1_000, ms(given.quiet[2]) / 1_000))
    if given.sheet:
        sheet(rows, given.sheet)


if __name__ == "__main__":
    main()
