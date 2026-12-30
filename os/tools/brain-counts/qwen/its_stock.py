#!/usr/bin/env python3
"""A thought that comes back mostly comes back half an hour later too: of 1,546 thoughts of a morning 356 were the same as one near by, 232 the same as one half an hour earlier (print 3439). So it brings them along. How many are they, and are they ours? From the lamp's own record; no model is asked.

    its_stock.py RECORD --from "2026-12-29 08:02" --to "2026-12-29 10:02"
    its_stock.py --test

The *stock* are the thoughts that are the same as one that lies more than half an hour back. Held against them: those that never come again in the whole span.
1. **How many.** The same ones are put together, each with the first of its kind. Of so many kinds, how many of the stock are the ten most frequent?
2. **Are they ours?** What it is told each time, its opening, has lines of ours with whole thoughts in them, as examples. Of how many do six of ten words stand in one such line? Which line it is, is printed, *if it stands to the letter in this repository*: the opening also has what the lamp knows of people, and of that, as of what it thought itself, no word is printed. Such a line counts apart and is no line of ours.

**Set before the run,** over fifty of the stock and more: our lines are a cause if at least a third of the stock stand in one *and* three times as often as those that never come again. Then a count follows with those lines taken out, before anything is changed.
*Few* they are if the ten most frequent kinds make at least half of the stock.
Neither: it says so. *It can't say* what a thought that only comes from the room, a thing on the desk that stands there all day, would be without it."""
import collections
import contextlib
import io
import json
import pathlib
import sys
import tempfile

import what_it_sees as sees
from what_it_sees import with_me

FAR = 30 * 60_000
OURS = pathlib.Path(__file__).resolve().parents[3] / "deploy/robots/lamp/thought"


def of_ours(folder=OURS):
    """The lines that stand to the letter in this repository, and so may be printed. The opening has the page of the day and what is known of people in it as well."""
    return {" ".join(line.split()) for path in folder.glob("*.md") for line in path.read_text().splitlines()}


def thoughts(folder, since, until):
    """(when, its words, the lines of its opening) of each whole step."""
    parts, asked = {}, {}
    for row in with_me.rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "asked" and row["facts"].get("round") == 1 and row["facts"].get("cause") in ("clock", "change"):
            asked[name] = row["at_ms"], tuple(with_me.told(one.get("content"), parts) or "" for one in with_me.of(row, "words", "messages") or [] if one.get("role") == "system")
        elif what == "answered" and name in asked:
            at, opening = asked.pop(name)
            if (row.get("facts") or {}).get("ended") == "whole" and since <= at < until:
                yield at, sees.bag(sees.field(with_me.of(row, "words", "text") or "", "thought")), opening


def count(found, ours):
    found = [one for one in found if len(one[1]) >= 2]
    kinds, of_kind, far, again = [], [], [], [False] * len(found)
    for n, (at, words, _) in enumerate(found):
        same = [before for before in range(n) if sees.alike(words, found[before][1])]
        for before in same:
            again[before] = again[n] = True
        far.append(any(at - found[before][0] > FAR for before in same))
        kind = next((k for k, first in enumerate(kinds) if sees.alike(words, first)), None)
        if kind is None:
            kinds.append(words)
            kind = len(kinds) - 1
        of_kind.append(kind)
    stands, other, lines = {}, collections.Counter(), collections.Counter()
    openings = {opening: [(" ".join(line.split()), sees.bag(line)) for text in opening for line in text.splitlines() if len(sees.bag(line)) >= 2] for _, _, opening in found}
    for n, (_, words, opening) in enumerate(found):
        if far[n] or not again[n]:
            its = max(((len(words & bag), line) for line, bag in openings[opening] if line in ours), default=(0, ""))
            stands[n] = its[0] >= 0.6 * len(words)
            if stands[n] and far[n]:
                lines[its[1]] += 1
            other[far[n]] += any(len(words & bag) >= 0.6 * len(words) for line, bag in openings[opening] if line not in ours)
    stock = [n for n in range(len(found)) if far[n]]
    often = collections.Counter(of_kind[n] for n in stock)
    once = [n for n in range(len(found)) if not again[n]]
    return len(found), len(stock), often, sum(stands[n] for n in stock), len(once), sum(stands[n] for n in once), lines, other


def tell(of, stock, often, ours, once, ours_once, lines, other):
    print(f"{stock} of {of} thoughts are the same as one more than half an hour back; {once} never come again\n")
    if not stock:
        return None
    most = sum(many for _, many in often.most_common(10))
    print(f"The stock is of {len(often)} kinds; the ten most frequent make {most} of {stock}, {100 * most / stock:.0f} of 100: " + ", ".join(str(many) for _, many in often.most_common(10)))
    its, chance = ours / stock, ours_once / once if once else 0.0
    print(f"\n| six of ten of its words stand in one line | of ours | of the rest of its opening, a page or a person |\n|---|---:|---:|\n| of the stock | {ours} of {stock}, {100 * its:.0f} of 100 | {other[True]} |\n| of those that never come again | {ours_once} of {once}, {100 * chance:.0f} of 100 | {other[False]} |")
    if lines:
        print("\n| the line of ours | of the stock |\n|---|---:|")
        for line, many in lines.most_common(8):
            print(f"| {line[:110].replace('|', '/')} | {many} |")
    if stock < 50:
        print("\n- fewer than fifty: too few to say")
        return None
    said = ("ours" if 3 * ours >= stock and its >= 3 * chance else "not ours", "few" if 2 * most >= stock else "many")
    print(f"\n- **{'our own lines are a cause' if said[0] == 'ours' else 'our own lines are no cause by this bar'}** · **{'a few favourites' if said[1] == 'few' else 'many kinds'}**")
    return said


def test():
    ours = "Example, when you are alone:\nthought: does it go behind the wall?\nthought: stay close and be kind"
    word = lambda n: "".join(chr(97 + int(digit)) for digit in str(n))  # noqa: E731
    new = lambda n, kind="w": f"{kind}{word(n)}q {kind}{word(n)}w {kind}{word(n)}e {kind}{word(n)}r"  # noqa: E731

    def day(words, opening=ours, known=ours):
        rows = [{"what": "part", "is": "p-1", "text": opening}]
        for n, thought in enumerate(words):
            base = {"by": "stream", "id": f"s-{n}", "at_ms": 1_000 + n * 6_000}
            rows += [{**base, "what": "asked", "facts": {"round": 1, "cause": "clock"}, "words": {"messages": [{"role": "system", "content": opening}, {"role": "user", "content": "does it go behind the moon"}]}},
                     {**base, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": f"thought: {thought}\nactions: none"}}]
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
            return count(thoughts(folder, 0, 10**13), {" ".join(line.split()) for line in known.splitlines()})

    many = range(900)
    # Our example each fifth time.
    got = day(["Does that go behind the wall" if n % 5 == 0 else new(n) for n in many])
    assert tell(*got) == ("ours", "few") and set(got[-2]) == {"thought: does it go behind the wall?"}, got
    # Four favourites of its own; and fifty.
    assert tell(*day([new(n // 5 % 4, "f") if n % 5 == 0 else new(n) for n in many])) == ("not ours", "few")
    assert tell(*day([new(n // 3 % 100, "f") if n % 3 == 0 else new(n) for n in many])) == ("not ours", "many")
    # All it thinks is in our words, also what never comes again: that is no cause.
    long = "\n".join(new(n) for n in many)
    assert tell(*day([new(n // 5 % 4) if n % 5 == 0 else new(n) for n in many], long, long))[0] == "not ours"
    # A line of its opening that isn't in this repository, of a person say, is never printed and is none of ours.
    got = day(["Ana likes the blue cup" if n % 5 == 0 else new(n) for n in many], ours + "\nAna likes the blue cup on her desk")
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        assert tell(*got) == ("not ours", "few")
    assert "Ana" not in out.getvalue() and got[-1][True] > 100, got
    assert "Ana" not in " ".join(of_ours()) and any("does it go behind the wall?" in line for line in of_ours())
    assert tell(*day([])) is None
    print("test: green")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        tell(*count(thoughts(sys.argv[1], sees.clock("--from", "2026-01-01 00:00"), sees.clock("--to", "2099-01-01 00:00")), of_ours()))
