#!/usr/bin/env python3
"""The same film twice: both builds heard it alike, and train 6's thoughts name what the talk was about in far fewer moments (tests-9674, 8276523816 on #13392, 1 January). What of its text or its time does that hang on? By the record alone; no model is asked and no word is printed.

    python3 -B names_what_it_heard.py --from "2027-01-01 13:38" --to "2027-01-01 14:08" RECORD  [--from ... --to ... RECORD]...
    python3 -B names_what_it_heard.py --test

**A thought names what it heard** if a word of a line it was told of ("Heard since the last moment") stands in its answer: five letters or more, no everyday word, and not in what it was told besides. *By the word, so a paraphrase is missed, in both builds alike.*
**By chance:** the same answer against the lines that the thought three before it was told.
**Parted by**
- **acts first:** its text ends with "Something has just happened. This once write your actions first ... and the other eleven lines behind them". Every thought that begun by something that happened has it, and G has hardly any others left
- **how many lines** it was told at once: 1, 2 to 3, 4 and more

**What I expect, and the bars, set on 1 January, 15:05, before any run:**
1. *acts first* takes it: over all builds together it names what it heard in at most two thirds as many of 100 as the others, chance taken off, with `FEW` of either
2. and that's what differs: of train 6's thoughts at least 15 of 100 more are told so than of the build before
**Both held:** the order is the first thing to ask our Qwen about, same moments, with and without that sentence. **The first missed:** it isn't that, and nobody need try. *Four lines and more at once name less than a single one: told beside it, no bar, as more lines give more words to hit.*

**Read, 1 January (8276850950): it isn't that sentence.** Bar 1 no verdict on the film and missed on 31 December, 59 for 77; bar 2 missed, 14. *What does tell is the last table: a thought names a good one line, however many it is told.*"""
import collections, datetime, re, sys  # noqa: E401

from with_me import ZONE, of, rows, told

FEW = 15
FIRST = "Something has just happened. This once write your actions first"
HEARD = re.compile(r"^Heard since the last moment:\n((?:  .*\n?)*)", re.M)
TEXT = re.compile(r'"words":"((?:[^"\\]|\\.)*)"')
EVERYDAY = set("about after again always around because before being could didnt doesnt doing every first going gonna hello little maybe might never other people please really right should since something still thank thanks their there these thing things think those today tomorrow under until wanna where which while would yesterday youre yeah person speaks talking lines heard nothing somebody".split())


def words(text):
    return {word for word in re.findall(r"[^\W\d_]{5,}", text.lower().replace("'", "").replace("\u2019", "")) if word not in EVERYDAY}


def thoughts(folder, since, until):
    """[{first, lines: [words], besides, said}] in order, of each whole thought"""
    parts, asked, out = {}, {}, []
    for row in rows(folder):
        facts = row.get("facts") or {}
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif row.get("what") == "asked" and facts.get("cause") in ("clock", "change") and since <= row["at_ms"] < until:
            messages = of(row, "words", "messages") or []
            asked[row["id"]] = told(messages[-1].get("content"), parts) if messages else None
        elif row.get("what") == "answered" and asked.get(row.get("id")) and facts.get("ended") == "whole":
            text = asked.pop(row["id"])
            part = HEARD.search(text)
            lines = TEXT.findall(part[1]) if part else []
            out.append({"first": FIRST in text, "lines": [words(line) for line in lines], "besides": words(text.replace(part[0], "") if part else text), "said": words(of(row, "words", "text") or "")})
    return out


def names(one, lines, besides):
    return any((line - besides) & one["said"] for line in lines)


def count(found):
    """[(acts first, how many lines, names them, names those of another by chance)] of each thought that was told of lines with a word of their own"""
    out = []
    for n, one in enumerate(found):
        if not any(line - one["besides"] for line in one["lines"]):
            continue
        other = next((before for before in reversed(found[:max(0, n - 2)]) if before["lines"]), None)
        out.append((one["first"], len(one["lines"]), names(one, one["lines"], one["besides"]), other is not None and names(one, other["lines"], one["besides"] | set().union(*one["lines"]))))
    return out


def share(some):
    return 100 * sum(row[2] for row in some) / max(1, len(some)), 100 * sum(row[3] for row in some) / max(1, len(some))


def tell(builds):
    """builds: [[thoughts]], the one before first"""
    print("| | thoughts | told to act first, of 100 | told of lines | names what it heard, of 100 | by chance |\n|---|---:|---:|---:|---:|---:|")
    counted, first = [], []
    for name, found in zip(("the first", "the second", "the third", "the fourth"), builds):
        some = count(found)
        counted += some
        first.append(100 * sum(one["first"] for one in found) / max(1, len(found)))
        hit, chance = share(some)
        print(f"| {name} | {len(found)} | {first[-1]:.0f} | {len(some)} | {hit:.0f} | {chance:.0f} |")
        for what, its in (("acts first", [row for row in some if row[0]]), ("the record as ever", [row for row in some if not row[0]])):
            print(f"| … {what} | | | {len(its)} | {share(its)[0]:.0f} | {share(its)[1]:.0f} |" if its else f"| … {what} | | | 0 | | |")
    print("\n| lines told at once, all builds | thoughts | names one, of 100 | by chance |\n|---|---:|---:|---:|")
    for what, least, most in (("1", 1, 1), ("2 to 3", 2, 3), ("4 and more", 4, 10**6)):
        its = [row for row in counted if least <= row[1] <= most]
        print(f"| {what} | {len(its)} | {share(its)[0]:.0f} | {share(its)[1]:.0f} |" if its else f"| {what} | 0 | | |")
    acts, ever = ([row for row in counted if row[0] is is_first] for is_first in (True, False))
    net = lambda some: share(some)[0] - share(some)[1]  # noqa: E731
    held = (None if min(len(acts), len(ever)) < FEW or net(ever) <= 0 else 3 * net(acts) <= 2 * net(ever) + 1e-9, None if len(first) < 2 else first[-1] - first[0] >= 15)
    said = {None: "NO VERDICT", True: "HELD", False: "MISSED"}
    print(f"\n1. told to act first it names at most two thirds as often, {net(acts):.0f} for {net(ever):.0f} of 100 beyond chance: **{said[held[0]]}**\n2. told so at least 15 of 100 more often in the last build than in the first: **{said[held[1]]}**")
    return held


def test():
    assert words("It's the Casablanca film, really!") == {"casablanca"}
    line = lambda text: f'  - {{"ago":"3 s ago","called":{{"open":false}},"words":"{text}"}}'  # noqa: E731
    page = "Now: a desk.\nHeard since the last moment:\n" + line("they loved Casablanca") + "\n" + line("the \\\"parcel\\\" is late") + "\nYour picture is attached.\n"
    part = HEARD.search(page)
    assert len(TEXT.findall(part[1])) == 2 and "Your picture" not in part[0], part
    one = lambda first, lines, said, besides=(): {"first": first, "lines": [set(line) for line in lines], "besides": set(besides), "said": set(said)}  # noqa: E731
    found = [one(True, [["parcel"]], ["window"]), one(False, [["lemon"]], ["lemon"]), one(False, [], ["lemon"]), one(False, [["violin"]], ["violin", "parcel"]), one(False, [["window"]], ["window"], ["window"])]
    assert count(found) == [(True, 1, False, False), (False, 1, True, False), (False, 1, True, True)], count(found)
    often = [one(False, [["violin"]], ["violin"])] * 20
    seldom = [one(True, [["violin"]], ["violin"] if n % 4 == 0 else ["piano"]) for n in range(20)]
    assert tell([often, seldom]) == (True, True) and tell([often + [one(True, [["violin"]], ["violin"])] * 20, often]) == (False, False)
    assert tell([often]) == (None, None)
    print("test: green")


def main():
    given, builds = sys.argv[1:], []
    if given == ["--test"]:
        return test()
    ms = lambda text: int(datetime.datetime.fromisoformat(text).replace(tzinfo=ZONE).timestamp() * 1000)  # noqa: E731
    while len(given) >= 5 and given[0] == "--from" and given[2] == "--to":
        builds.append(thoughts(given[4], ms(given[1]), ms(given[3])))
        given = given[5:]
    if given or not builds:
        sys.exit(__doc__)
    if not all(builds) or not any(one["lines"] for found in builds for one in found):
        sys.exit(f"NO COUNT: {[len(found) for found in builds]} whole thoughts, and lines in {[sum(bool(one['lines']) for one in found) for found in builds]}")
    return tell(builds)


if __name__ == "__main__":
    main()
