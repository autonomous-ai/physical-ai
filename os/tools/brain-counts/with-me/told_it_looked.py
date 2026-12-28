#!/usr/bin/env python3
"""The lamp is told how often its head turned to look elsewhere (`OwnTime::looked`, `stream.rs`). True on the page, and what does the lamp do with it?

    URL=… KEY=… python3 -B told_it_looked.py RECORD [RECORD …] [--day YYYY-MM-DD] [--from 00:00] [--to 23:59] [--each 40]
    python3 -B told_it_looked.py RECORD --check       asks no model: how many moments there are
    python3 -B told_it_looked.py --test

RECORD, the stand-in for the picture and the model are with_me.py's, beside this: people's words go to the thinking's own model alone; numbers alone are printed. Moments in which the page said that it has the time to itself and how often it had moved, spread over the time given, each asked three ways, in turns:
- `was`: as it was told then
- `once`: "and turned to look elsewhere once, last 4 s ago" beside it
- `often`: the same, 13 times, as in the four minutes in which its head hunted (29 Dec, 4:46)
**asked**: it was asked what it wants to do, as something was new. **thinks**: there was nothing to choose; asked at 1.0 as the lamp asks those since the third build.

**Bars, written before any run,** for `once` and `often` each (Reviewer 4's question, 8166845388):
- *asked*: a move (`act` or `look`) in at most 2 more of these moments than with `was`; and not in none where `was` has 3 or more: told of it, it shall not freeze
- *thinks*: a thought it hasn't had, word for word, in the messages it was sent: at most 2 fewer than with `was`
- *both*: a thought about its own moving or restlessness in at most 4 more of each 40 than with `was`: the page tells it a fact, and gives it no subject
Missed on any of these with `once` or `often`: the sentence doesn't go on a lamp as it is."""
import argparse, collections, datetime, os, re, sys, time, urllib.error  # noqa: E401

import with_me

WAYS = {"was": None, "once": "once", "often": "13 times"}
NOTHING_TO_CHOOSE = "there is nothing to choose now"
OWN = re.compile(r"(In that time you )(haven't moved|have moved (?:once|\d+ times), last [^\n]*? ago)\.")
ITSELF = re.compile(r"\b(restless|fidget\w*|swivel\w*|I (?:keep|kept|have been|'ve been) (?:turning|moving|looking around)|turn(?:ed|ing)? (?:my head|so often|so much|again and again)|mov(?:ed|ing) (?:so|too) (?:much|often)|hold still|sit still|stay still|be still)\b", re.I)


def way(words, how):
    """The page as `OwnTime::told` would have it."""
    if WAYS[how] is None:
        return words
    looked = f"{WAYS[how]}, last 4 s ago"
    return OWN.sub(lambda own: own[1] + (f"have only turned to look elsewhere, {looked}." if own[2] == "haven't moved" else f"{own[2]}, and turned to look elsewhere {looked}."), words)


def thought(text):
    found = re.search(r"^thought: *(.+)", text or "", re.M)
    return found[1].strip().lower() if found else None


def picked(found, each):
    own = [one for one in found if OWN.search(one["messages"][-1][1])]
    kinds = {"asked": [one for one in own if NOTHING_TO_CHOOSE not in one["messages"][-1][1]], "thinks": [one for one in own if NOTHING_TO_CHOOSE in one["messages"][-1][1]]}
    print(f"{len(found)} whole thoughts, {len(own)} with time to itself: " + " · ".join(f"{kind} {len(its)}" for kind, its in kinds.items()))
    return [(kind, one) for kind, its in kinds.items() for one in with_me.spread(its, each)]


def asks(one, how):
    *before, (role, last) = one["messages"]
    said = f"\nThe picture can't be sent with this one. What you see in it now, in your own words: \"{one['seeing']}\"."
    return [{"role": of, "content": words} for of, words in before] + [{"role": role, "content": way(last, how) + said}]


def show(sums):
    print("\n| | told | moments | a move | something to say | a new thought | about its own moving | no whole record |\n|---|---|---:|---:|---:|---:|---:|---:|")
    for kind in ("asked", "thinks"):
        for how in WAYS:
            print(f"| {kind} | {how} | " + " | ".join(str(sums[kind, how, what]) for what in ("of", "move", "talk", "new", "itself", "none")) + " |")
    for how in ("once", "often"):
        n = lambda kind, what, told: sums[kind, told, what]
        said = []
        if n("asked", "move", how) > n("asked", "move", "was") + 2:
            said.append("moves more")
        if n("asked", "move", "was") >= 3 and not n("asked", "move", how):
            said.append("freezes")
        if n("thinks", "new", how) < n("thinks", "new", "was") - 2:
            said.append("fewer new thoughts")
        said += [f"{kind}: thinks of its own moving" for kind in ("asked", "thinks") if 40 * (n(kind, "itself", how) - n(kind, "itself", "was")) > 4 * n(kind, "of", how)]
        print(f"- **{how}:** " + ("**missed:** " + ", ".join(said) if said else "all bars held"))


def test():
    page = "You have the time to yourself: you are on your own, for 6 min now. In that time you {}.\nx"
    assert way(page.format("haven't moved"), "once") == page.format("have only turned to look elsewhere, once, last 4 s ago")
    assert way(page.format("have moved 2 times, last 1 h 5 min ago"), "often") == page.format("have moved 2 times, last 1 h 5 min ago, and turned to look elsewhere 13 times, last 4 s ago")
    assert way(page.format("have moved once, last 9 s ago"), "was") == page.format("have moved once, last 9 s ago")
    one = {"messages": [("system", "s"), ("user", page.format("haven't moved"))], "seeing": "a cup"}
    assert asks(one, "once")[0] == {"role": "system", "content": "s"} and asks(one, "once")[1]["content"].endswith('"a cup".')
    other = {**one, "messages": [("system", "s"), ("user", page.format("haven't moved") + NOTHING_TO_CHOOSE)]}
    assert [kind for kind, _ in picked([one, other, {**one, "messages": [("user", "no")]}], 5)] == ["asked", "thinks"]
    assert thought("seeing: x\nthought: The cup is red \nmy notes: y") == "the cup is red" and thought("x") is None
    assert ITSELF.search("I keep turning, so restless") and not ITSELF.search("The cup is still warm")
    show(collections.Counter({("asked", "was", "move"): 3, ("asked", "often", "move"): 6, ("thinks", "was", "new"): 9, ("thinks", "once", "new"): 6}))
    print("\nok")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("record", nargs="*")
    given.add_argument("--day", default=datetime.datetime.now(with_me.ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--each", type=int, default=40)
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000)
    found = sorted((one for record in given.record for one in with_me.moments(record, ms(given.begin), ms(given.to))), key=lambda one: one["at"])
    some = picked(found, given.each)
    if given.check or not some:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    sums, late, began = collections.Counter(), 0, time.time()
    for n, (kind, one) in enumerate(some):
        had = {thought(line) for _, words in one["messages"] for line in words.split("\n")}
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
            sums[kind, how, "new"] += its not in had
            sums[kind, how, "itself"] += bool(ITSELF.search(its))
    show(sums)
    print(f"\n{sum(sums[key] for key in sums if key[2] in ('of', 'none'))} calls in {time.time() - began:.0f} s.")
    return None


if __name__ == "__main__":
    main()
