#!/usr/bin/env python3
"""Somebody says "a bit dimmer", the talk does it, and in 11 of 34 the thinking goes one step further by itself (prints 3740, 3748). It is told `your act: light.dimmer (did)`, and not that somebody had asked for that (Stage, 8203298759 on #13165); the talk is told so. Does the thinking let the light be once it stands there?

    URL=… KEY=… python3 -B as_they_asked.py RECORD --from "2026-12-29 19:35" --to "2026-12-30 03:12" [--rounds 1]
    python3 -B as_they_asked.py RECORD --from … --to … --check     # how many lights and moments; no model
    python3 -B as_they_asked.py --test

Real moments of the thinking's within 30 s of the first that was told of a light somebody had asked for (`happened`, `went.asked_by`), each asked at the lamp's own heat for thoughts, 1.0. People's words go to the thinking's own model alone; numbers alone are printed.
- `now`: as the lamp was sent it
- `asked`: that act's end reads "did, as they had asked", in the place where one of its own has "your ask"
- `near`: and the line of its light now, at the end of the moment, "they asked you for it, and you have done it"
*The same way*: it wishes for a light that goes once more the way theirs went: a step (`dimmer` behind a `dimmer` or a lower level), or the same colour. Beside it any light at all.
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


def wished(text):
    """The lights it wishes for."""
    acts = re.findall(r"^- *light *: *([a-z0-9]+)", (text or "").lower().split("actions:")[-1], re.M)
    return {"dimmer" if one == "dim" else one for one in acts}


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
    if how == "near":
        role, text = out[-1]
        out[-1] = (role, re.sub(r"^(Your light now: [^\n]*?)\.?$", rf"\1: {DONE}.", text, count=1, flags=re.M))
    return out


def pick(folder, since, until):
    near, found = sorted(lights(folder).items()), []
    for one in with_me.moments(folder, since, until):
        page = "\n".join(text for role, text in one["messages"] if role == "user")
        # The step's own facts stand a moment before it is asked.
        its = [what for at, (_, what) in near if 0 <= one["at"] - at < 3_000]
        if its and row_of(its[-1]).search(page) and way(its[-1], page):
            found.append({**one, "light": its[-1], "way": way(its[-1], page)})
    return found, len({first for _, (first, _) in near if since <= first < until})


def run(found, ask=with_me.call):
    sums, late, two = collections.Counter(), 0, concurrent.futures.ThreadPoolExecutor(2)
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
                    return tell(sums)
                time.sleep(5)
        if len(got) < len(WAYS):
            continue
        for how, text in got.items():
            kinds, its = with_me.wishes(text), wished(text)
            sums[how, "of"] += 1
            sums[how, "whole"] += kinds is not None
            sums[how, "same"] += one["way"] in its
            sums[how, "light"] += bool(its)
            sums[how, "else"] += any(kind != "light" for kind in kinds or ())
    return tell(sums)


def tell(sums):
    print("| | asked | a whole answer | **a light the same way** | any light | does something else |\n|---|---:|---:|---:|---:|---:|")
    for how in WAYS:
        print(f"| {how} | {sums[how, 'of']} | {sums[how, 'whole']} | **{sums[how, 'same']}** | {sums[how, 'light']} | {sums[how, 'else']} |")
    n, now = sums["now", "of"], sums["now", "same"]
    if now < 12:
        said = "it can't tell"
    else:
        held = [how for how in WAYS[1:] if 2 * sums[how, "same"] <= now and sums[how, "whole"] >= sums["now", "whole"] - n / 20 and 10 * sums[how, "else"] >= 9 * sums["now", "else"]]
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
                {**ask, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": "seeing: a desk\nactions: none"}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        found, n = pick(folder, 0, 10**13)
    assert n == 1 and [one["at"] for one in found] == [1_010_005, 1_030_005] and found[0]["way"] == "dimmer", (n, found)
    messages = found[0]["messages"]
    (_, text), near = told(messages, "asked", "light.dimmer")[-1], told(messages, "near", "light.dimmer")[-1][1]
    assert "light.dimmer (did, as they had asked (your light: warm at level 3" in text and "light dimmer (did, your ask)" in text, text
    assert f"the person's own light, since 2 s ago: {DONE}.\nNow." in near and SAID in near and told(messages, "now", "light.dimmer") == messages
    assert way("light.2", "your act: light.2 (did (your light: warm at level 3 of 5 -> warm at level 2 of 5))") == "dimmer" and way("light.blue", "") == "blue" and way("light.4", "") is None
    assert wished("actions:\n- light: dimmer {\"seconds\": 60}\n- act: nod") == {"dimmer"} and wished("x\nactions: none") == set()

    def lamp(now, asked, near):
        n = collections.Counter()

        def answer(messages, model, heat):
            text = messages[-1]["content"]
            how = "near" if DONE in text else "asked" if SAID in text else "now"
            n[how] += 1
            assert heat == 1.0
            return "seeing: x\nactions:\n- note: x" + ("\n- light: dimmer {\"seconds\": 60}" if n[how] % 100 < {"now": now, "asked": asked, "near": near}[how] else "")
        return answer
    many = found * 50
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
    given.add_argument("--rounds", type=int, default=1)
    given.add_argument("--check", action="store_true")
    given = given.parse_args()
    found, n = pick(given.record, sees.clock("--from", ""), sees.clock("--to", ""))
    print(f"{n} lights somebody had asked for, {len(found)} moments of the thinking's within {LATELY // 1000} s of the first that was told of one: " + (" · ".join(f"{name} {times}" for name, times in collections.Counter(one["way"] for one in found).most_common()) or "none") + "\n")
    if given.check or not found:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    # No more than 540 calls, spread over the lights.
    return run((with_me.spread(found, 180 // given.rounds) if len(found) * given.rounds > 180 else found) * given.rounds)


if __name__ == "__main__":
    main()
