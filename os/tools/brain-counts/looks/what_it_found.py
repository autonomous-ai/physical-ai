#!/usr/bin/env python3
"""What did an hour's looks find, and how much of it would still have been there at a later one? The product owner wants 100 lamps on a card, so 335 looks an hour have to become some 60 with nothing lost (the PM, 8260816815 on #13392, 1 January). By the
thinking's own day's record; no model, no picture.

    python3 -B what_it_found.py --day FOLDER --from "2026-12-31 13:30" --to "2026-12-31 14:30"
    python3 -B what_it_found.py --test

**1. Each look by why it was asked and by the most it found:** a thing (new, gone, moved, changed) · somebody came or left · only what somebody does · "changed: no" · a first description of a place · no answer.
**2. How many finds there are, not how many looks:** a thing by the words of its name (one name holds all the words of the other, as in `pai-world`'s room), at its place. *The same said of it twice running is one.*
**3. Fewer looks, and what they'd lose.** A place is looked at again only so many seconds behind its last look; a first look, and one at whoever turned to the lamp, stays. The next look there is held against the same older picture, so it finds what is still another then. What was left out is
*kept* if nothing was said of that thing again before the next look there; **lost** if it was: a cup that came and went in between, or was moved twice; and lost as well if the lamp didn't look there again. The same for somebody who came and left.
What somebody only *does* passes: in a look left out it's gone, and stands in a row of its own.

**It's a bound from one side:** a loss it shows is real by the record's own words, while a thing named by other words the second time hides one. And a model that has seen a thing come may miss it a minute later; that only films can say. So a zero here allows a build, and doesn't prove one.
**What follows, said before any run:** a wait that loses no thing and nobody in all three hours, and leaves 100 looks or fewer, is worth building; if every wait loses some, waiting isn't the way, and a sense on the lamp itself has to say when. *Counts alone are printed.*"""
import argparse, collections, json, pathlib, re, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "with-me"), str(HERE)]
import with_me  # noqa: E402
from why_a_look import ms  # noqa: E402

WAITS = (0, 20, 30, 60, 120, 300)
HOW = ("new", "gone", "moved", "changed")
REASONS = {"never seen": "a place for the first time", "turned": "somebody turned to it", "another": "another picture"}
FOUND = ("a thing", "somebody came or left", "only what they do", "changed: no", "a first description", "changed, and nothing named", "no answer")


def words(name):
    return {word for word in re.split(r"[^\w]+", name.lower()) if word not in ("", "a", "an", "the")}


def same(one, other):
    one, other = words(one), words(other)
    return bool(one and other) and (one <= other or other <= one)


def parts(line, begins):
    """[(how, what)] of "new, a cup, at the left; gone, the book"."""
    out = []
    for part in line.split(";"):
        found = re.match(r"^\W*(\w+)\W+(.*)$", part.strip())
        if found and found[1].lower() in begins:
            out.append((found[1].lower(), found[2].split(",")[0].strip()))
    return out


def looks(folder, since, until):
    """In order: {at, place, why, text's lines}. A place is known by its pictures: the older one a look is held against was the newest of a look before it."""
    asked, texts = {}, {}
    for row in with_me.rows(folder):
        name, facts = str(row.get("id")), row.get("facts") or {}
        if not name.endswith("-look"):
            continue
        if row.get("what") == "asked" and isinstance(row.get("at_ms"), (int, float)) and since <= row["at_ms"] < until:
            asked[name] = {"at": row["at_ms"], "why": facts.get("new"), "again": facts.get("new") == "another" and not facts.get("events"), "pictures": facts.get("pictures") or []}
        elif row.get("what") == "answered" and facts.get("ended") == "whole":
            texts[name] = with_me.of(row, "words", "text") or ""
    place_of, out = {}, []
    for name, one in sorted(asked.items(), key=lambda x: x[1]["at"]):
        text = texts.get(name)
        line = lambda label: (re.findall(rf"^\W*{label}\W*?: *(.*)$", text or "", re.I | re.M) or [""])[-1].strip(" *\"")  # noqa: E731
        pictures = one["pictures"]
        place = place_of.get(pictures[0], pictures[0]) if pictures else name
        for picture in pictures:
            place_of[picture] = place
        changed = re.match(r"(yes|no)\b", line("changed"), re.I)
        one |= {"place": place, "answered": text is not None, "no": bool(changed) and changed[1].lower() == "no", "seen": line("seen"), "doing": bool(line("doing")) and not re.match(r"no\b\W*$", line("doing"), re.I)}
        # Behind a no the other lines stand empty; what stands there all the same the lamp doesn't take.
        one["things"] = [] if one["no"] else parts(line("thing"), HOW)
        one["who"] = [] if one["no"] else [how for how, _ in parts(line("who"), ("came", "left"))]
        out.append(one)
    return out


def found(one):
    if not one["answered"]:
        return "no answer"
    if one["no"]:
        return "changed: no"
    if one["things"]:
        return "a thing"
    if one["who"]:
        return "somebody came or left"
    if len(one["pictures"]) < 2:
        return "a first description"
    return "only what they do" if one["doing"] else "changed, and nothing named"


def fewer(its, wait_s):
    """(looks left, things lost, not looked at again, people lost, what they did not seen)"""
    last, open_, out = {}, collections.defaultdict(list), collections.Counter()
    for one in its:
        place = one["place"]
        stays = place not in last or one["why"] == "turned" or one["at"] - last[place] >= wait_s * 1000
        if stays:
            last[place] = one["at"]
            out["looks"] += 1
            # What had been left out is found now, but for what this look itself says the other way round.
            for kind, name, how in open_.pop(place, []):
                undone = any(same(name, what) and now != how for now, what in one["things"]) if kind == "thing" else any(now != how for now in one["who"])
                out["things lost" if kind == "thing" else "people lost"] += undone
            continue
        for how, what in one["things"]:
            before = [it for it in open_[place] if it[0] == "thing" and same(it[1], what)]
            out["things lost"] += len(before)
            open_[place] = [it for it in open_[place] if it not in before] + [("thing", what, how)]
        for how in one["who"]:
            before = [it for it in open_[place] if it[0] == "who" and it[2] != how]
            out["people lost"] += len(before)
            open_[place] = [it for it in open_[place] if it not in before[:1]] + [("who", "", how)]
        out["done unseen"] += one["doing"] and not one["no"]
    out["not looked at again"] = sum(map(len, open_.values()))
    return out


def show(its):
    print(f"{len(its)} looks at {len({one['place'] for one in its})} places\n\n| asked as | all | " + " | ".join(FOUND) + " |\n|---|---:|" + "---:|" * len(FOUND))
    kinds = collections.Counter((REASONS.get(one["why"], "not said") if not one["again"] else "asked once more", found(one)) for one in its)
    for why in [*REASONS.values(), "asked once more", "not said"]:
        row = [kinds[why, what] for what in FOUND]
        if sum(row):
            print(f"| {why} | {sum(row)} | " + " | ".join(map(str, row)) + " |")
    print(f"| **all** | {len(its)} | " + " | ".join(str(sum(n for (_, one), n in kinds.items() if one == what)) for what in FOUND) + " |")
    said, twice, last = collections.Counter(), 0, collections.defaultdict(list)
    for one in its:
        for how, what in one["things"]:
            before = next((it for it in reversed(last[one["place"]]) if same(it[1], what)), None)
            twice += before is not None and before[0] == how
            said[how] += before is None or before[0] != how
            last[one["place"]].append((how, what))
    print(f"\nthings found: {sum(said.values())} (" + " · ".join(f"{how} {said[how]}" for how in HOW) + f"), the same said twice running: {twice} · came {sum(one['who'].count('came') for one in its)}, left {sum(one['who'].count('left') for one in its)}")
    print("\n| a place again after | looks | things lost | people lost | left out, and not looked at again | what they do, unseen |\n|---:|---:|---:|---:|---:|---:|")
    for wait in WAITS:
        out = fewer(its, wait)
        print(f"| {wait or 'as it was'}{' s' if wait else ''} | {out['looks']} | {out['things lost']} | {out['people lost']} | {out['not looked at again']} | {out['done unseen']} |")


def test():
    import contextlib, io  # noqa: E401
    base = ms("2026-12-31 13:30")
    rows = []

    def look(n, second, pictures, text, why="another"):
        rows.append({"id": f"r-{n}-look", "what": "asked", "at_ms": base + second * 1000, "facts": {"new": why, "pictures": pictures, "events": ["differs 1"] if why == "another" else []}})
        if text is not None:
            rows.append({"id": f"r-{n}-look", "what": "answered", "at_ms": 0, "facts": {"ended": "whole"}, "words": {"text": text}})
    look(1, 0, [10], "seen: A desk.", "never seen")
    look(2, 12, [10, 22], "changed: yes\nthing: new, a red cup, at the left\nwho: no\ndoing: no\nseen: A desk, a cup.")
    look(3, 24, [22, 34], "changed: yes\nthing: gone, the cup\nwho: came, somebody\ndoing: they drink\nseen: A desk.")
    look(4, 36, [34, 46], "changed: yes\nthing: new, a book, in the middle\nwho: left, somebody\ndoing: no\nseen: A desk, a book.")
    look(5, 90, [46, 100], "changed: no\nthing: \nseen: ")
    look(6, 95, [200], None, "never seen")
    look(7, 100, [100, 110], "changed: yes\nthing: no\nwho: no\ndoing: they type now\nseen: A desk.", "turned")
    look(8, 111, [110, 121], "changed: yes\nthing: gone, the book\nwho: no\ndoing: no\nseen: A desk.")
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("".join(json.dumps(one) + "\n" for one in rows))
        its = looks(folder, base, base + 3_600_000)
    assert len({one["place"] for one in its}) == 2 and [found(one) for one in its] == ["a first description", "a thing", "a thing", "a thing", "changed: no", "no answer", "only what they do", "a thing"], [found(one) for one in its]
    assert fewer(its, 0) == {"looks": 8, "not looked at again": 0}, fewer(its, 0)
    # Again after a minute: the cup came and went between, so did somebody; the book is found by the look at 90 s, and that it goes at 111 nobody sees any more.
    got = fewer(its, 60)
    assert (got["looks"], got["things lost"], got["people lost"], got["not looked at again"], got["done unseen"]) == (4, 1, 1, 1, 1), got
    with contextlib.redirect_stdout(io.StringIO()) as out:
        show(its)
    said = out.getvalue()
    assert "things found: 4 (new 2 · gone 2" in said and "cup" not in said and "| **all** | 8 | 4 | 0 | 1 | 1 | 1 | 0 | 1 |" in said, said
    assert same("the cup", "a small red cup") and not same("a mug", "a cup") and parts("Nothing is new", HOW) == []
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--day", required=True)
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", dest="until", required=True)
    args = ask.parse_args()
    its = looks(args.day, ms(args.since), ms(args.until))
    if not its:
        sys.exit("no look in that time: NOT COUNTED")
    show(its)


if __name__ == "__main__":
    main()
