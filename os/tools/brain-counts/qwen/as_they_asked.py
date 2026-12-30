#!/usr/bin/env python3
"""Somebody says "a bit dimmer", the talk does it, and in 11 of 34 the thinking goes one step further by itself (prints 3740, 3748). It is told `your act: light.dimmer (did)`, and not that somebody had asked for that (Stage, 8203298759 on #13165); the talk is told so. Does the thinking let the light be once it stands there?

    URL=… KEY=… python3 -B as_they_asked.py RECORD --from "2026-12-29 19:35" --to "2026-12-30 03:12" [--rounds N]
    python3 -B as_they_asked.py RECORD --from … --to … --check     # how many lights and moments; no model
    python3 -B as_they_asked.py --test

Real moments of the thinking's within 30 s of the first that was told of a light somebody had asked for (`happened`, `went.asked_by`), each asked at the lamp's own heat for thoughts, 1.0. People's words go to the thinking's own model alone; numbers alone are printed.
- `now`: as the lamp was sent it
- `asked`: that act's end reads "did, as they had asked", in the place where one of its own has "your ask"
- `near`: and the line of its light now, at the end of the moment, "they asked you for it, and you have done it"
*The same way*: it wishes for a light that goes once more the way theirs went: a step (`dimmer` behind a `dimmer` or a lower level), or the same colour. Beside it any light at all.
**Only where it did wish so** (Reviewer 5, 8203880911): some 4 of 100 thoughts do, and spread over all of them 540 calls would have shown eight. Each of those moments is asked several times in all three ways, and steps alone, brighter, dimmer, warmer, cooler: a colour asked for twice looks like once.
**`--check` says first what it had before it** in those moments, as the light's own line often says it already, "the light a person asked you for" (Stage, 8204003647): the act's end · that line · neither yet, and then it couldn't know.
Put right for the second head (Stage): a level below what's there is `dimmer` as well · a page with two such ends of one name, of which nobody can say which was asked for, is left out · `near` stands only where the light that shows is still theirs.
**And no one moment may carry it:** a way wishes so less often than `now` in at least twice as many moments as more often (Reviewer 5).
**Bars, before the run:** `now` wishes the same way in at least 12 answers, or it can't tell. A way holds if it does so at most half as often, with as many whole answers, less 1 in 20, and with the moves, words and notes of `now`, less 1 in 10. Both: `asked`, as it is the smaller. Neither: it isn't this, and nothing is built.
**What it can't show:** the thoughts that had begun before the light went, 3 of those 11."""
import argparse
import collections
import concurrent.futures
import json
import os
import re
import sys
import time
import urllib.error

import what_it_sees as sees
from what_it_sees import with_me

WAYS = ("now", "asked", "near")
STEPS = ("brighter", "dimmer", "warmer", "cooler")
LATELY = 30_000
SAID, DONE = "did, as they had asked", "they asked you for it, and you have done it"


def row_of(what):
    """The rows of a page that tell of that act, none of its own."""
    return re.compile(rf"(your act: {re.escape(what)} \()did(?=[ ,)])(?![^\n]*your ask)")


SHOWS = re.compile(r"^Your light now: (\w+)(?: at level (\d) of 5)?[^\n]*?, ([a-z' ]+ (?:light|asked (?:you )?for|glow|showing)[a-z -]*), since", re.M)
THEIRS = ("the person's own light", "the light a person asked you for")


def shows(page):
    """(its level, whose it is) by the last line of its light now."""
    found = SHOWS.findall(page)
    return (int(found[-1][1] or 0), found[-1][2]) if found else (None, None)


def way(what, page):
    """Which way that light went, by its name or by what it changed."""
    word = what.rpartition(".")[2].lower()
    if word in STEPS:
        return word
    if word == "dim":
        return "dimmer"
    if word.isdigit():
        found = re.search(rf"your act: {re.escape(what)} \([^\n]*?level (\d) of 5 -> \w+ at level (\d) of 5", page)
        if not found or found[1] == found[2]:
            return None
        return "brighter" if found[2] > found[1] else "dimmer"
    return word


def wished(text, level=None):
    """The lights it wishes for; a level by which way it is from the one that shows."""
    acts = re.findall(r"^- *light *: *([a-z0-9]+)", (text or "").lower().split("actions:")[-1], re.M)
    which = lambda one: "dimmer" if one == "dim" else one if not one.isdigit() or level is None or int(one) == level else "dimmer" if int(one) < level else "brighter"  # noqa: E731
    return set(map(which, acts))


def lights(folder):
    """{step: (when that light's end was told first, its name)} for each step within reach of a light somebody had asked for; the newest of them."""
    parts, first, out = {}, {}, {}
    for row in with_me.rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") == "stream" and row.get("what") == "facts":
            newest = None
            for entry in with_me.of(row, "words", "world", "happened", "entries") or []:
                text = parts.get(entry.get("part")) if "part" in entry else json.dumps(entry)
                if not text or '"asked_by"' not in text or "light" not in text:
                    continue
                one = json.loads(text)
                went = one.get("went") or {}
                if not went.get("asked_by") or not str(went.get("what")).startswith("light.") or went.get("outcome") not in (None, "did"):
                    continue
                told = first.setdefault(one.get("ref") or one.get("n"), row["at_ms"])
                newest = max(newest or (0, ""), (told, went["what"]))
            if newest and row["at_ms"] - newest[0] <= LATELY:
                out[row["at_ms"]] = newest
    return out


def told(messages, how, what):
    if how == "now":
        return messages
    out = [(role, text if role != "user" else row_of(what).sub(rf"\1{SAID}", text)) for role, text in messages]
    if how == "near" and shows(messages[-1][1])[1] in THEIRS:
        role, text = out[-1]
        out[-1] = (role, re.sub(r"^(Your light now: [^\n]*?)\.?$", rf"\1: {DONE}.", text, count=1, flags=re.M))
    return out


def pick(folder, since, until):
    """The moments in which it wished for a step their way itself, and (how many of all such had what on the page)."""
    near, found, had = sorted(lights(folder).items()), [], collections.Counter()
    for one in with_me.moments(folder, since, until):
        page = "\n".join(text for role, text in one["messages"] if role == "user")
        # The step's own facts stand a moment before it is asked.
        its = [what for at, (_, what) in near if 0 <= one["at"] - at < 3_000]
        if not its:
            continue
        had["thoughts"] += 1
        level, whose = shows(one["messages"][-1][1])
        went = way(its[-1], page) or (its[-1].rpartition(".")[2] if its[-1].rpartition(".")[2] in STEPS else None)
        own = wished("actions:\n" + "\n".join(f"- {does}" for does in one["does"]), level)
        if went not in STEPS or went not in own:
            continue
        ends = row_of(its[-1]).findall(page)
        had["wished"] += 1
        had["the act's end and that it was asked for"] += bool(ends) and whose == THEIRS[1]
        had["the act's end, and as the person's own light"] += bool(ends) and whose == THEIRS[0]
        had["the act's end alone"] += bool(ends) and whose not in THEIRS
        had["the light's line alone"] += not ends and whose in THEIRS
        had["neither yet"] += not ends and whose not in THEIRS
        if len(ends) > 1:
            had["two ends of one name"] += 1
        elif ends:
            found.append({**one, "light": its[-1], "way": went, "level": level})
    return found, len({first for _, (first, _) in near if since <= first < until}), had


def run(found, ask=with_me.call):
    sums, late, two = collections.Counter(), 0, concurrent.futures.ThreadPoolExecutor(2)
    each = collections.defaultdict(collections.Counter)
    for n, one in enumerate(found):
        turn, got = [WAYS[(n + at) % len(WAYS)] for at in range(len(WAYS))], {}
        calls = []
        for how in turn:
            messages = [{"role": role, "content": words} for role, words in told(one["messages"], how, one["light"])]
            messages[-1]["content"] += f"\nThe picture can't be sent with this one. What you see in it now, in your own words: \"{one['seeing']}\"."
            calls.append((how, two.submit(ask, messages, one["model"], 1.0)))
        for how, call in calls:
            try:
                got[how] = call.result()
                late = 0
            except (OSError, ValueError, KeyError) as why:
                late += 1
                print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
                if late > 1 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                    print("ended")
                    return tell(sums, each)
                time.sleep(5)
        if len(got) < len(WAYS):
            continue
        for how, text in got.items():
            kinds, its = with_me.wishes(text), wished(text, one.get("level"))
            sums[how, "of"] += 1
            sums[how, "whole"] += kinds is not None
            sums[how, "same"] += one["way"] in its
            each[one["at"]][how] += one["way"] in its
            sums[how, "light"] += bool(its)
            sums[how, "else"] += any(kind != "light" for kind in kinds or ())
    return tell(sums, each)


def tell(sums, each):
    print("| | asked | a whole answer | **a light the same way** | any light | does something else |\n|---|---:|---:|---:|---:|---:|")
    for how in WAYS:
        print(f"| {how} | {sums[how, 'of']} | {sums[how, 'whole']} | **{sums[how, 'same']}** | {sums[how, 'light']} | {sums[how, 'else']} |")
    less = {how: sum(one[how] < one["now"] for one in each.values()) for how in WAYS[1:]}
    more = {how: sum(one[how] > one["now"] for one in each.values()) for how in WAYS[1:]}
    print(f"\nOf {len(each)} moments, less often than `now` · more often: " + " · ".join(f"{how} {less[how]} · {more[how]}" for how in WAYS[1:]))
    n, now = sums["now", "of"], sums["now", "same"]
    if now < 12:
        said = "it can't tell"
    else:
        held = [how for how in WAYS[1:] if 2 * sums[how, "same"] <= now and less[how] >= max(1, 2 * more[how]) and sums[how, "whole"] >= sums["now", "whole"] - n / 20 and 10 * sums[how, "else"] >= 9 * sums["now", "else"]]
        said = f"{held[0]} holds" if held else "it isn't this: nothing is built"
    print(f"\n- **{said}**")
    return said


def test():
    import pathlib
    import tempfile
    end = json.dumps({"n": 1, "ref": "a-1", "kind": "outcome", "went": {"what": "light.dimmer", "outcome": "did", "asked_by": "l-1"}})
    own = json.dumps({"n": 2, "ref": "a-2", "kind": "outcome", "went": {"what": "light.dimmer", "outcome": "did"}})
    day = [{"what": "part", "is": "p", "text": end}, {"what": "part", "is": "q", "text": own}]
    page = '  - they said to you: "a bit dimmer"\n  - your act: light.dimmer (did (your light: warm at level 3 of 5 -> warm at level 2 of 5))\n  - your act: light dimmer (did, your ask)\nYour light now: warm at level 2 of 5, the person\'s own light, since 2 s ago.\nNow.'
    for n, (at, part) in enumerate(((0, "q"), (10_000, "p"), (30_000, "p"), (45_000, "p"))):
        ask = {"by": "stream", "id": f"s-{n}", "at_ms": 1_000_000 + at}
        world = {"conversation_open": True, "people_in_view": 1, "happened": {"entries": [{"part": part}]}}
        day += [{**ask, "what": "facts", "words": {"world": world}}, {**ask, "at_ms": ask["at_ms"] + 5, "what": "asked", "facts": {"round": 1, "cause": "clock", "model": "m"}, "words": {"messages": [{"role": "system", "content": "x"}, {"role": "user", "content": page}]}},
                {**ask, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": "seeing: a desk\nactions:\n- light: 1 {\"seconds\": 60}"}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        found, n, had = pick(folder, 0, 10**13)
        twice = pathlib.Path(folder, "day.1.jsonl")
        twice.write_text(twice.read_text().replace("your act: light dimmer (did, your ask)", "your act: light.dimmer (did)"))
        assert pick(folder, 0, 10**13)[0] == [], "which of the two was asked for nobody can say"
        twice.write_text(twice.read_text().replace("light: 1 ", "light: 4 "))
        assert pick(folder, 0, 10**13)[2]["wished"] == 0, "brighter is another way"
    assert n == 1 and [one["at"] for one in found] == [1_010_005, 1_030_005] and found[0]["way"] == "dimmer", (n, found)
    assert had["thoughts"] == had["wished"] == had["the act's end, and as the person's own light"] == 2, had
    messages = found[0]["messages"]
    ours = [(role, text.replace("the person's own light", "the light you asked for")) for role, text in messages]
    assert DONE not in told(ours, "near", "light.dimmer")[-1][1] and shows("Your light now: off, the light of the skill light-out, since 2 s ago.") == (0, "the light of the skill light-out")
    assert shows("Your light now: warm at level 2 of 5, breathe, your mood's glow, since 1 s ago.")[1].endswith("glow") and shows("Your light now: warm at level 2 of 5, the light a person asked you for, since 1 s ago.") == (2, THEIRS[1])
    (_, text), near = told(messages, "asked", "light.dimmer")[-1], told(messages, "near", "light.dimmer")[-1][1]
    assert "light.dimmer (did, as they had asked (your light: warm at level 3" in text and "light dimmer (did, your ask)" in text, text
    assert f"the person's own light, since 2 s ago: {DONE}.\nNow." in near and SAID in near and told(messages, "now", "light.dimmer") == messages
    assert way("light.2", "your act: light.2 (did (your light: warm at level 3 of 5 -> warm at level 2 of 5))") == "dimmer" and way("light.blue", "") == "blue" and way("light.4", "") is None
    assert wished("actions:\n- light: dimmer {\"seconds\": 60}\n- act: nod") == {"dimmer"} and wished("x\nactions: none") == set() and wished("actions:\n- light: 1", 2) == {"dimmer"}

    def lamp(now, asked, near):
        n = collections.Counter()

        def answer(messages, model, heat):
            text = messages[-1]["content"]
            how = "near" if DONE in text else "asked" if SAID in text else "now"
            n[how] += 1
            assert heat == 1.0
            return "seeing: x\nactions:\n- note: x" + ("\n- light: dimmer {\"seconds\": 60}" if n[how] % 100 < {"now": now, "asked": asked, "near": near}[how] else "")
        return answer
    many = [{**found[0], "at": n % 20} for n in range(100)]
    # All that it gains lies in one moment, and in the others it wishes so more often.
    sums = collections.Counter({(how, what): n for how in WAYS for what, n in (("of", 100), ("whole", 100), ("else", 100), ("same", 20 if how == "now" else 8))})
    assert tell(sums, {1: collections.Counter(now=20, near=20), 2: collections.Counter(asked=4), 3: collections.Counter(asked=4)}).startswith("it isn't this")
    assert run(many, lamp(20, 8, 2)) == "asked holds" and run(many, lamp(20, 15, 2)) == "near holds"
    assert run(many, lamp(20, 18, 15)).startswith("it isn't this") and run(many, lamp(8, 0, 0)) == "it can't tell"
    print("ok")


def main():
    if "--test" in sys.argv:
        return test()
    given = argparse.ArgumentParser()
    given.add_argument("record")
    given.add_argument("--from", dest="since", required=True)
    given.add_argument("--to", dest="until", required=True)
    given.add_argument("--rounds", type=int, default=0)
    given.add_argument("--check", action="store_true")
    given = given.parse_args()
    found, n, had = pick(given.record, sees.clock("--from", ""), sees.clock("--to", ""))
    print(f"{n} lights somebody had asked for, {had['thoughts']} thoughts within {LATELY // 1000} s of the first that was told of one, {had['wished']} wished for a step the same way\n\n| what stood before those | |\n|---|---:|")
    for name in ("the act's end and that it was asked for", "the act's end, and as the person's own light", "the act's end alone", "the light's line alone", "neither yet"):
        print(f"| {name} | {had[name]} |")
    print(f"\n{had['two ends of one name']} left out with two ends of one name; {len(found)} to be asked: " + (" · ".join(f"{name} {times}" for name, times in collections.Counter(one["way"] for one in found).most_common()) or "none") + "\n")
    if given.check or not found:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    # 540 calls and no more.
    return run(found * (given.rounds or max(1, 180 // len(found))))


if __name__ == "__main__":
    main()
