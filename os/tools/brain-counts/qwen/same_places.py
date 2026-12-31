#!/usr/bin/env python3
"""Is there a kind of information that today's head tells our Qwen, and the new one doesn't, or more seldom? For free plays of one film, that never ask at the very same second. No model.

    python3 -B -I same_places.py --before FOLDER FOLDER... --after FOLDER... [--all]
    python3 -B -I same_places.py --test

Each FOLDER: the `day.*.jsonl` of one play. `same_facts.py` holds each line of a question against its partner; two plays of the *same* head differ there in 2 to 4 of 100 facts, as a line falls a second before a question in the one and behind it in the other. So for free plays this one asks place by place.
**A place** is a field of the picture or of a line heard by its whole path, and any other line by its first words with the numbers out. Its share: in how many of the questions of a kind it stands.
**GONE:** it stood in `FEW` questions or more of every play before, and in none after. **SELDOMER:** in fewer than half as many of a hundred as in the play before that had it least; or, where it stood in `NEARLY` of 100 and more of every play before, in over `OFF` of 100 fewer. (Today's head twice, 31 December: such places lay at most 2 of 100 apart in two films, and 20 where `pai-world` is killed.) Give two plays before: against one, a rare line that fell into it by chance reads as gone. Fewer than `FEW` questions of a kind now: NOT COUNTED WHOLE. What only came with the new head is counted, and named with --all.
Bar, set before any train (31 December): none gone; and each that's seldomer is explained by name or mended.
**What it can't:** a wrong value in a right place, and what a play has too seldom to say. It prints the beginnings of lines: for made-up films alone, never for a recorded hour."""
import argparse
import collections
import json
import pathlib
import re
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import nothing_is_lost as lost  # noqa: E402
import same_facts as same  # noqa: E402

FEW, WORDS = 3, 4
NEARLY, OFF = 0.9, 0.1
DAY = re.compile(r"\b(?:Mon|Tues|Wednes|Thurs|Fri|Satur|Sun)day\b")
ID = re.compile(r"\b(?:[fp]\d+|sim-[\w.-]+|[\w-]*\d[\w.-]*)\b")


def places(texts):
    out = set()
    # The page of a kind is the same in each of its questions: a line gone from it is seen as well.
    for text in texts:
        for says, when, name in same.facts_of(text):
            if name.startswith("field "):
                out.add(name[6:])
            else:
                words = ID.sub("N", DAY.sub("DAY", re.sub(r'"[^"]*"', '"..."', says))).split()
                out.add(("happened: " if when else "") + " ".join(words[:WORDS]))
    return out


def shares(folder):
    """{kind: (how many questions, {place: in how many})}"""
    out = {}
    for kind, asked in same.questions(folder).items():
        count = collections.Counter(place for _, texts in asked for place in places(texts))
        out[kind] = (len(asked), count)
    return out


def held(before, after, everything=False, out=print):
    before, after = [shares(one) for one in before], [shares(one) for one in after]
    gone = seldom = 0
    thin = []
    for kind in sorted({kind for one in before for kind in one}):
        old = [one.get(kind, (0, collections.Counter())) for one in before]
        new = [one.get(kind, (0, collections.Counter())) for one in after]
        asked, now = sum(n for n, _ in new), sum((count for _, count in new), collections.Counter())
        if asked < FEW:
            enough = min(n for n, _ in old) >= FEW
            out(f"{kind}: {[n for n, _ in old]} questions before, {asked or 'none'} now" + (": NOT COUNTED WHOLE" if enough else ""))
            thin += [kind] * enough
            continue
        steady = {place for place in set.intersection(*(set(count) for _, count in old)) if min(count[place] for _, count in old) >= FEW}
        least = {place: min(count[place] / n for n, count in old) for place in steady}
        off = sorted(place for place in steady if not now[place])
        less = sorted(place for place in steady if now[place] and now[place] / asked < (least[place] - OFF if least[place] >= NEARLY else least[place] / 2))
        came = sorted(place for place in now if not any(count[place] for _, count in old) and now[place] >= FEW)
        gone, seldom = gone + len(off), seldom + len(less)
        out(f"{kind}: {[n for n, _ in old]} questions before, {[n for n, _ in new]} now; {len(steady)} places that always stood there, **{len(off)} gone, {len(less)} seldomer**, {len(came)} new")
        for word, those in (("gone", off), ("seldomer", less), *([("new", came)] if everything else [])):
            for place in those:
                out(f"   {word}: {place} · " + " and ".join(f"{100 * count[place] / max(1, n):.0f}" for n, count in old) + f" of 100 before, {100 * now[place] / asked:.0f} now")
    verdict = f"MISSED, {gone} gone" if gone else f"NOT COUNTED WHOLE: too few questions of {', '.join(thin)}" if thin else f"{seldom} TO EXPLAIN" if seldom else "HELD"
    out(f"**The same places: {verdict}**")
    return verdict


def test():
    base = 1798624800000

    def play(folder, light=1.0, heard=1.0, talk=20, mail="Did you see the mail?", day="Wednesday"):
        folder.mkdir()
        rows = []
        for n in range(20):
            now = "\n".join(["A new moment (clock).", 'The picture: {"people_in_view":1,"room":"quiet"}', *(["Your light now: warm at level 3 of 5"] if n < 20 * light else []),
                             *([f'  - {n} s ago: said to somebody else: "{mail}"'] if n < 20 * heard else [])])
            rows.append({"at_ms": base + n * 10_000, "by": "stream", "id": f"r-{n}", "what": "asked", "facts": {"cause": "clock"}, "words": {"messages": [{"role": "system", "content": "The page."}, {"role": "user", "content": now}]}})
            if n < talk:
                rows.append({"at_ms": base + n * 10_000, "by": "mind", "id": f"m-{n}", "what": "asked", "facts": {"cause": "line"}, "words": {"messages": [{"role": "user", "content": f"on {day} 30 December"}]}})
        (folder / "day.1.jsonl").write_text("".join(json.dumps(row) + "\n" for row in rows))
        return folder
    with tempfile.TemporaryDirectory() as made:
        there, said = pathlib.Path(made), []
        two = [play(there / "a"), play(there / "b", heard=0.8)]
        run = lambda name, **more: held(two, [play(there / name, **more)], out=said.append)
        assert run("same", mail="Something else.") == "HELD", said
        assert run("dark", light=0) == "MISSED, 1 gone" and any("gone: Your light now: warm" in line for line in said), said
        assert run("deafer", heard=0.3) == "1 TO EXPLAIN"
        assert run("mute", talk=0) == run("nearly mute", talk=2) == "NOT COUNTED WHOLE: too few questions of mind: line", said
        # HELD until 31 December, 17:20: the light left out of a third of the thoughts. And midnight between two plays isn't a loss.
        assert run("at times dark", light=0.65) == "1 TO EXPLAIN"
        assert run("the next day", day="Thursday") == "HELD"
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        parser = argparse.ArgumentParser()
        parser.add_argument("--before", nargs="+", required=True)
        parser.add_argument("--after", nargs="+", required=True)
        parser.add_argument("--all", action="store_true")
        given = parser.parse_args()
        sys.exit(held(given.before, given.after, given.all) != "HELD")
