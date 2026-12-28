#!/usr/bin/env python3
"""The lamp is told how often its head turned to look elsewhere (`OwnTime::looked`, `stream.rs`). True on the page, and what does the lamp do with it?

    URL=… KEY=… python3 -B told_it_looked.py RECORD [RECORD …] [--day YYYY-MM-DD] [--from 00:00] [--to 23:59] [--each 40]
    python3 -B told_it_looked.py RECORD --check       asks no model: how many moments there are
    python3 -B told_it_looked.py --test

RECORD, the stand-in for the picture and the model are with_me.py's, beside this: people's words go to the thinking's own model alone; numbers alone are printed. Moments in which the page said that it has the time to itself and how often it had moved, spread over the time given, each asked three ways, in turns:
- `was`: as it was told then
- `once`: one look more among its moves: "you have moved 3 times, last 4 s ago" for "2 times, last 5 min ago"
- `often`: 13 more, as in the four minutes in which its head hunted (29 Dec, 4:46)
**asked**: it was asked what it wants to do, as something was new. **thinks**: there was nothing to choose; asked at 1.0 as the lamp asks those since the third build.

**Bars, written before any run,** for `once` and `often` each (Reviewer 4's question, 8166845388):
- *asked*: a move (`act` or `look`) in at most 2 more of these moments than with `was`; and not in none where `was` has 3 or more: told of it, it shall not freeze
- *thinks*: a thought it hasn't had, word for word, in the messages it was sent: at most 2 fewer than with `was` (since the third run 6 of 100)
- *both*: a thought about its own moving or restlessness in at most 4 more of each 40 than with `was`: the page tells it a fact, and gives it no subject
**The first run (29 Dec, print 2639) held all of them, and two of them couldn't have been missed.** "New" was held against the messages it was sent, and its own earlier thoughts aren't in those: 40 of 40 in every way, where the lamp
itself had 63 of 100. So now against **the thoughts it really had in the ten minutes before**: one with six of ten words in common, small ones aside, isn't new, and beside it stands how the lamp's own of that moment does by the same measure (`lamp`).
**If `lamp` has 38 or more of 40 new, the measure is blind again and the print says nothing on it.** And "about its own moving" knew few words and found none in 240: now any "I" or "my" with turning, moving or looking round. The bars stay. The moves, 4 · 4 · 2 of 40, could have been missed and weren't.
**The second run (print 2650): `once` missed.** A new thought in 30 of 40 for 35, with `often` in 34; the moves 4 · 2 · 3, about its own moving 3 · 4 · 1. That told the looks in a sentence of their own, "and turned to look elsewhere once, last 4 s ago".
It may be chance, as thirteen looks did less than one; but the bar stood. So the sentence is gone, and a look counts as a move in the words the lamp has had since the 28th. **For this third run:** *thinks* has `--thinks 100` moments, and the bar there is 6 fewer of 100, as five of 40 can't
be told from chance; the others as they were. Missed again, and the piece is taken out: the page stays wrong there rather than the thinking poorer.
Missed on any of these with `once` or `often`: it doesn't go on a lamp as it is."""
import argparse, collections, datetime, os, pathlib, re, sys, time, urllib.error  # noqa: E401

import with_me

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "qwen"))
from what_it_sees import alike, bag  # noqa: E402  Brain Loop's measure of a thought it has had

WAYS = {"was": None, "once": 1, "often": 13}
NOTHING_TO_CHOOSE = "there is nothing to choose now"
OWN = re.compile(r"(In that time you )(haven't moved|have moved (?:once|\d+ times), last [^\n]*? ago)\.")
ITSELF = re.compile(r"\b(?:restless\w*|fidget\w*|swivel\w*)|\b(?:i|i'm|i've|my|me|myself)\b.*\b(?:turn\w*|mov(?:e|es|ed|ing|ement)|sw[iu]ng\w*|spin\w*|look\w* (?:around|round|away|elsewhere|about)|still)\b", re.I)
TEN = 10 * with_me.MINUTE


def way(words, how):
    """The page as `OwnTime::told` would have it, with so many looks among its moves."""
    if WAYS[how] is None:
        return words

    def with_looks(own):
        had = re.match(r"have moved (?:(once)|(\d+) times)", own[2])
        n = WAYS[how] + (0 if not had else 1 if had[1] else int(had[2]))
        return f"{own[1]}have moved {'once' if n == 1 else f'{n} times'}, last 4 s ago."
    return OWN.sub(with_looks, words)


def thought(text):
    found = re.search(r"^thought: *(.+)", text or "", re.M)
    return found[1].strip().lower() if found else None


def is_new(line, before):
    """Of a thought of two words and more: whether none of those before shares six of ten words with it."""
    its = bag(line or "")
    return len(its) < 2 or not any(alike(its, other) for other in before)


def had(records):
    """[(when, its words)] of each thought the lamp had."""
    asked, out = {}, []
    for row in (row for record in records for row in with_me.rows(record)):
        if row.get("by") == "stream" and row.get("what") == "asked":
            asked[row["id"]] = row["at_ms"]
        elif row.get("by") == "stream" and row.get("what") == "answered" and row["id"] in asked and thought(with_me.of(row, "words", "text")):
            out.append((asked[row["id"]], thought(row["words"]["text"])))
    return sorted(out)


def picked(found, each, thinks):
    own = [one for one in found if OWN.search(one["messages"][-1][1])]
    kinds = {"asked": [one for one in own if NOTHING_TO_CHOOSE not in one["messages"][-1][1]], "thinks": [one for one in own if NOTHING_TO_CHOOSE in one["messages"][-1][1]]}
    print(f"{len(found)} whole thoughts, {len(own)} with time to itself: " + " · ".join(f"{kind} {len(its)}" for kind, its in kinds.items()))
    return [(kind, one) for kind, its in kinds.items() for one in with_me.spread(its, thinks if kind == "thinks" else each)]


def asks(one, how):
    *before, (role, last) = one["messages"]
    said = f"\nThe picture can't be sent with this one. What you see in it now, in your own words: \"{one['seeing']}\"."
    return [{"role": of, "content": words} for of, words in before] + [{"role": role, "content": way(last, how) + said}]


def show(sums):
    print("\n| | told | moments | a move | something to say | a new thought | about its own moving | no whole record |\n|---|---|---:|---:|---:|---:|---:|---:|")
    for kind in ("asked", "thinks"):
        for how in ("lamp", *WAYS):
            print(f"| {kind} | {how} | " + " | ".join(str(sums[kind, how, what]) for what in ("of", "move", "talk", "new", "itself", "none")) + " |")
    blind = 40 * sums["thinks", "lamp", "new"] >= 38 * max(sums["thinks", "lamp", "of"], 1)
    if blind:
        print("- **a new thought: this measure says nothing,** by it the lamp's own were nearly all new")
    for how in ("once", "often"):
        n = lambda kind, what, told: sums[kind, told, what]
        said = []
        if n("asked", "move", how) > n("asked", "move", "was") + 2:
            said.append("moves more")
        if n("asked", "move", "was") >= 3 and not n("asked", "move", how):
            said.append("freezes")
        if not blind and 100 * (n("thinks", "new", "was") - n("thinks", "new", how)) > 6 * n("thinks", "of", how):
            said.append("fewer new thoughts")
        said += [f"{kind}: thinks of its own moving" for kind in ("asked", "thinks") if 40 * (n(kind, "itself", how) - n(kind, "itself", "was")) > 4 * n(kind, "of", how)]
        print(f"- **{how}:** " + ("**missed:** " + ", ".join(said) if said else "all bars held"))


def test():
    page = "You have the time to yourself: you are on your own, for 6 min now. In that time you {}.\nx"
    assert way(page.format("haven't moved"), "once") == page.format("have moved once, last 4 s ago")
    assert way(page.format("have moved 2 times, last 1 h 5 min ago"), "often") == page.format("have moved 15 times, last 4 s ago") and way(page.format("have moved once, last 9 s ago"), "once") == page.format("have moved 2 times, last 4 s ago")
    assert way(page.format("have moved once, last 9 s ago"), "was") == page.format("have moved once, last 9 s ago")
    one = {"messages": [("system", "s"), ("user", page.format("haven't moved"))], "seeing": "a cup"}
    assert asks(one, "once")[0] == {"role": "system", "content": "s"} and asks(one, "once")[1]["content"].endswith('"a cup".')
    other = {**one, "messages": [("system", "s"), ("user", page.format("haven't moved") + NOTHING_TO_CHOOSE)]}
    assert [kind for kind, _ in picked([one, other, {**one, "messages": [("user", "no")]}], 5, 5)] == ["asked", "thinks"]
    assert thought("seeing: x\nthought: The cup is red \nmy notes: y") == "the cup is red" and thought("x") is None
    assert all(map(ITSELF.search, ("I keep turning, so restless", "Why do I look around so much?", "My head swings to the box"))) and not any(map(ITSELF.search, ("The cup is still warm", "They turn a page")))
    before = [bag("The red cup stands by the window")]
    assert not is_new("the red cup is by the window", before) and is_new("Somebody left a blue book", before)
    import json, tempfile  # noqa: E401
    with tempfile.TemporaryDirectory() as folder:
        rows = [{"by": "stream", "id": "s", "what": "asked", "at_ms": 7}, {"by": "stream", "id": "s", "what": "answered", "at_ms": 9, "words": {"text": "seeing: x\nthought: A cup"}}]
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        assert had([folder]) == [(7, "a cup")]
    show(collections.Counter({("asked", "was", "move"): 3, ("asked", "often", "move"): 6, ("thinks", "was", "new"): 9, ("thinks", "once", "new"): 6, ("thinks", "lamp", "new"): 6, ("thinks", "lamp", "of"): 9}))
    print("\nok")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("record", nargs="*")
    given.add_argument("--day", default=datetime.datetime.now(with_me.ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--each", type=int, default=40)
    given.add_argument("--thinks", type=int, default=100)
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000)
    found = sorted((one for record in given.record for one in with_me.moments(record, ms(given.begin), ms(given.to))), key=lambda one: one["at"])
    some = picked(found, given.each, given.thinks)
    if given.check or not some:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    thoughts = had(given.record)
    sums, late, began = collections.Counter(), 0, time.time()
    for n, (kind, one) in enumerate(some):
        before = [bag(line) for at, line in thoughts if one["at"] - TEN <= at < one["at"]]
        own = next((line for at, line in thoughts if at == one["at"]), None)
        for what, yes in (("of", True), ("move", any(act in with_me.MOVES for act in one["wished"])), ("talk", any(act in ("talk", "when they turn to me") for act in one["wished"])), ("new", is_new(own, before)), ("itself", bool(ITSELF.search(own or "")))):
            sums[kind, "lamp", what] += yes
        for at in range(len(WAYS)):
            how = list(WAYS)[(n + at) % len(WAYS)]
            try:
                text = with_me.call(asks(one, how), one["model"], 1.0 if kind == "thinks" else 0.3)
                late = 0
            except (urllib.error.URLError, TimeoutError, ValueError, KeyError) as why:
                late += 1
                print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
                if late > 1 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                    show(sums)
                    sys.exit("ended: it was refused, or two failed in a row")
                time.sleep(10)
                continue
            wished, its = with_me.wishes(text), thought(text)
            if wished is None or its is None:
                sums[kind, how, "none"] += 1
                continue
            sums[kind, how, "of"] += 1
            sums[kind, how, "move"] += any(act in with_me.MOVES for act in wished)
            sums[kind, how, "talk"] += any(act in ("talk", "when they turn to me") for act in wished)
            sums[kind, how, "new"] += is_new(its, before)
            sums[kind, how, "itself"] += bool(ITSELF.search(its))
    show(sums)
    print(f"\n{sum(sums[key] for key in sums if key[2] in ('of', 'none') and key[1] != 'lamp')} calls in {time.time() - began:.0f} s.")
    return None


if __name__ == "__main__":
    main()
