#!/usr/bin/env python3
"""How few looks can there be with no find lost? By the thinking's own record of an hour; no model, numbers alone, no word printed.

    python3 -B -I finds_said_before.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM
    python3 -B -I finds_said_before.py --test

RECORD: the folder of the thinking's `day.*.jsonl`, packed or not.

The product owner wants 100 lamps on a card, so 60 looks an hour for some 335 (#13392, 1 January, 0:22), and nothing lost. A look that found nothing can go; one that found what the lamp had been told already can go as well. One that found
something for the first time can't, unless another look close behind would have found the same. So this lays each find (`thing`: new, gone, moved, changed, and the words behind it; `who`: came or left) beside those of the last while:

- **said before**: the same kind of the same thing within the while. **there and back**: "gone" of what was "new", or the other way round, within it: the look flickers, or somebody does it again and again.
- **first**: neither. Two readings, as two looks seldom choose the same words: `loose`, one word of the thing in common is the same thing (too few firsts, so a floor); `strict`, all the words of the shorter one are (rather too many).
- **the gathering**: were the looks at a place held together for 30, 60 or 120 s and only the last one asked, how many would be left? *That's what gathering could save; whether the last one still shows all, only pictures can say.*

**Bars, set before the run.** For the busiest of the hours: first finds by `loose` above 60 an hour → **leaving looks out can't reach 60 with every find kept**, whatever tells a spot from another: then one look has to find several things. By `strict` at most 45, which leaves
15 for new places → 60 can be reached. Between them: no verdict. Fewer than thirty finds in an hour: no verdict of that hour.
**Since 00:55, the first print of 17:00 read:** a table of the finds by how, `moved` apart: a head that has turned a little moves everything in the picture. *It decides nothing.*
**What it can't see:** whether a find is true, and whether anybody would miss it."""
import argparse, collections, datetime, os, pathlib, re, sys, tempfile  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import what_a_look_writes as writes  # noqa: E402

# The page of 31 December until 15:45 asked two lines more, and a line it doesn't know ends the reading.
writes.LINES = (*writes.LINES, *(line for line in ("next", "hurt") if line not in writes.LINES))
BACK = {"new": "gone", "gone": "new", "came": "left", "left": "came"}
PLAIN = set("a an the and or of on in at to by with from is are was it its their they them somebody someone something now no not yes one more this that than there which where behind beside near next front left right middle top edge side desk table small large big new gone moved changed came lies lying stands put down up away over under into out".split())
WHILES, HOLDS, MOST, ROOM = (5, 15, 60), (30, 60, 120), 60, 45


def words(text):
    return {word[:-1] if len(word) > 3 and word.endswith("s") else word for word in re.findall(r"[^\W\d_]+", text.lower()) if word not in PLAIN}


def finds(says):
    """[(kind, the thing's words)]"""
    out = []
    for label, kinds in (("thing", ("new", "gone", "moved", "changed")), ("who", ("came", "left"))):
        text = says.get(label, ("", ""))[1]
        first = re.findall(r"\w+", text.lower())[:1]
        if first and first[0] in kinds:
            out.append((first[0], words(text.split(None, 1)[1] if len(text.split()) > 1 else "")))
    return out


def same(one, other, strict):
    if not one or not other:
        return not one and not other
    return one <= other or other <= one if strict else bool(one & other)


def looks(all_rows, since, until):
    """[(ms, what it found, [(kind, words)], (its place's older picture))]"""
    asked, out = {}, []
    for row in all_rows:
        name, at, facts = str(row.get("id")), row.get("at_ms", 0), row.get("facts") or {}
        if not name.endswith("-look") or not since <= at < until:
            continue
        if row.get("what") == "asked":
            asked[name] = (at, facts.get("pictures") or [])
        elif row.get("what") == "answered" and name in asked and facts.get("ended") == "whole":
            says = writes.split(str((row.get("words") or {}).get("text") or ""))
            at, pictures = asked[name]
            out.append((at, writes.kind(says, len(pictures) < 2), [] if len(pictures) < 2 else finds(says)))
    return sorted(out, key=lambda look: look[0])


def sort(its, minutes, strict):
    """How many looks have a first find, only said ones, only there and back."""
    told, out = [], collections.Counter()
    for at, _, found in its:
        if not found:
            continue
        kinds, kinds_first = set(), set()
        for kind, thing in found:
            near = [k for then, k, other in told if at - then <= minutes * 60_000 and (kind in ("came", "left")) == (k in ("came", "left")) and same(thing, other, strict)]
            kinds.add("said before" if kind in near else "there and back" if BACK.get(kind) in near else "first")
            if kind not in near and BACK.get(kind) not in near:
                kinds_first.add(kind)
            told.append((at, kind, thing))
        for kind in kinds_first:
            out["how", kind] += 1
        out["first" if "first" in kinds else "there and back" if "there and back" in kinds else "said before"] += 1
    return out


def held(its, seconds):
    """How many looks are left where one is asked only once nothing else has been asked for so long, or twice that long after the first."""
    left, first, last = 0, None, None
    for at, *_ in its:
        if first is None:
            first = last = at
        elif at - last > seconds * 1000 or at - first > 2 * seconds * 1000:
            left, first, last = left + 1, at, at
        else:
            last = at
    return left + (first is not None)


def show(its, hours):
    kinds = collections.Counter(kind for _, kind, _ in its)
    per = lambda n: f"{n / hours:.0f}"  # noqa: E731
    with_find = sum(bool(found) for *_, found in its)
    print(f"{len(its)} whole looks in {hours:.2f} h, {per(len(its))} an hour: " + " · ".join(f"{kind} {n}" for kind, n in kinds.most_common()))
    print("\n| looks with a find, an hour | a first one | only there and back | only said before |\n|---|---:|---:|---:|")
    first = {}
    for strict in (False, True):
        for minutes in WHILES:
            got = sort(its, minutes, strict)
            first[strict, minutes] = got["first"] / hours
            print(f"| {'strict' if strict else 'loose'}, within {minutes} min | {per(got['first'])} | {per(got['there and back'])} | {per(got['said before'])} |")
    every, new = collections.Counter(kind for *_, found in its for kind, _ in found), sort(its, WHILES[-1], False)
    print("\n| found, an hour | in all | for the first time, loose |\n|---|---:|---:|" + "".join(f"\n| {how} | {per(every[how])} | {per(new['how', how])} |" for how in ("new", "gone", "moved", "changed", "came", "left")))
    print("\n| gathered for | looks left an hour |\n|---|---:|" + "".join(f"\n| {seconds} s | {per(held(its, seconds))} |" for seconds in HOLDS))
    floor, top = first[False, WHILES[-1]], first[True, WHILES[-1]]
    word = "no verdict: too few finds" if with_find < 30 * hours else "60 CAN'T BE REACHED by leaving looks out" if floor > MOST else "60 CAN BE REACHED" if top <= ROOM else "no verdict: between the two bars"
    print(f"\n**first finds an hour: {floor:.0f} at the least, {top:.0f} at the most. {word}**")
    return first, word


def test():
    def record(texts, every=12_000, pictures=(1, 2)):
        out = []
        for n, text in enumerate(texts):
            at = 1_000_000 + n * every
            out.append({"what": "asked", "id": f"r-{n}-look", "at_ms": at, "facts": {"pictures": list(pictures)}})
            out.append({"what": "answered", "id": f"r-{n}-look", "at_ms": at + 2000, "facts": {"ended": "whole"}, "words": {"text": text}})
        return looks(out, 0, 10**12)
    line = lambda thing, who="no": f"changed: yes\nthing: {thing}\nwho: {who}\ndoing: no\nseen: a desk"  # noqa: E731
    alpha = "abcdefghijklmnopqrst"
    many = record([line(f"new, a {alpha[n % 20]}{alpha[n // 20]}{alpha[n % 7]}x") for n in range(100)])
    assert show(many, 1)[1].startswith("60 CAN'T"), "a hundred different things"
    assert sort(many, 60, True)["first"] == sort(many, 60, False)["first"] == 100, "two different things of as many words are two"
    again = record([line("new, a white cup") if n % 2 else line("gone, the cup") for n in range(100)])
    got = sort(again, 60, False)
    assert got["first"] == 1 and got["said before"] == 98 and got["there and back"] == 1, got
    assert show(again, 1)[1] == "60 CAN BE REACHED"
    pair = record([line("new, a white cup by the lamp"), line("new, a cup of tea")])
    assert sort(pair, 60, False)["first"] == 1 and sort(pair, 60, True)["first"] == 2
    assert sort(record([line("new, a cup"), line("no", "came, somebody in blue")]), 60, False)["first"] == 2, "a person is no thing"
    late = record([line("new, a cup"), line("new, a cup")], every=6 * 60_000)
    assert sort(late, 5, False)["first"] == 2 and sort(late, 15, False)["first"] == 1
    assert not any(found for *_, found in record(["seen: A desk with a cup."], pictures=(1,)))
    older = record(["changed: yes\nthing: moved, a mouse\nwho: no\ndoing: no\nnear: yes\nseen: a desk\nnext: nothing\nhurt: no"])
    assert older[0][1] == writes.THING and older[0][2] == [("moved", {"mouse"})], older
    assert sort(older, 60, False)["how", "moved"] == 1
    assert held(many, 30) < held(many[:50], 1) == 50 and held([], 30) == 0
    assert show(record([line("new, a cup")]), 1)[1].startswith("no verdict")
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day")
    given.add_argument("--from", dest="since")
    given.add_argument("--to", dest="until")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not (given.record and given.day and given.since and given.until):
        sys.exit("RECORD, --day, --from and --to are wanted")
    at = lambda clock: datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=writes.ZONE).timestamp() * 1000  # noqa: E731
    since, until = at(given.since), at(given.until)
    show(looks(writes.rows(given.record), since, until), (until - since) / 3_600_000)


if __name__ == "__main__":
    main()
