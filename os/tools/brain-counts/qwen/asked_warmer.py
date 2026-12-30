#!/usr/bin/env python3
"""What it acts on is an old thought in 22 of 100, as somebody comes or goes in 41 (tests-9674 and the PM, 29 Dec, 09:39). Those steps are asked what it wants to do, at a reply's 0.3; the ones that only think at 1.0 since last night.

    python3 -B asked_warmer.py RECORD --day 2026-12-29 --from 08:02 --to 09:40 --check       # no model: the old ones among the asked, how old, and what stood behind both
    URL=… KEY=… python3 -B asked_warmer.py RECORD --day … --from … --to … [--each 60]        # the same moments at 0.3, 0.7 and 1.0: 180 calls, four at a time, two minutes
    python3 -B asked_warmer.py --test

RECORD, the model and the stand-in for the picture are with_me.py's: people's words go to the thinking's own model alone, and numbers, the names of the world's events and of its own kinds of act alone are printed.
*Old* is `what_it_sees.alike`: most of its words stood in one thought of the ten minutes before, as the lamp really had them.
- `--check`: of the asked thoughts that are old: was the older one less than 15 s ago, so that one thing going on is told twice; had both the same events in their moment; was the older one asked as well, or did it only think it
- the heats: real moments that were asked, spread over the time, each at every heat, in turns

**Set before any call.** At 0.3 more than 80 of 100 new: it shows nothing. Else a heat goes in if it has **90 of 100 new** · a whole record in 59 of 60 · no act of a kind there is not · **moves and says something no more often than at 0.3, plus
5 of 100,** or it costs the calm · of what is there no fewer, less 5 of 100. If both hold, the lower one. *And if `--check` says that most of the old ones are one thing going on, told twice within 15 s, then no heat is the
mend, and it isn't built.*"""
import argparse
import collections
import concurrent.futures
import datetime
import os
import re
import sys

import a_new_thought as anew
import what_it_sees
from what_it_sees import with_me

HEATS = (0.3, 0.7, 1.0)
ONLY_THINKS = "You have weighed all that came"
EVENTS = re.compile(r"^  - [^:\n]{1,24} ago: ([a-z_]+)", re.M)
KINDS = {"act", "look", "light", "talk", "when they turn to me", "task", "note", "web_search"}
DOES = (*with_me.MOVES, "talk", "when they turn to me")


def events(moment):
    section = re.search(r"^Events since the last moment:\n((?:  - .*\n?)*)", moment, re.M)
    return frozenset(EVENTS.findall(section[1])) if section else frozenset()


def check(folder, since, until):
    late, sums, of, old, acts = collections.deque(), collections.Counter(), collections.Counter(), collections.Counter(), collections.Counter()
    for at, _, moment, _, _, text, _ in what_it_sees.thoughts(folder, since - what_it_sees.TEN_MIN, until):
        words, asked, its = what_it_sees.bag(what_it_sees.field(text, "thought")), ONLY_THINKS not in moment, events(moment)
        while late and at - late[0][0] > what_it_sees.TEN_MIN:
            late.popleft()
        if asked and at >= since and len(words) >= 2:
            same = [past for past in late if what_it_sees.alike(words, past[1])]
            does = any(kind in DOES for kind in with_me.wishes(text) or ())
            kinds = its or {"no event"}
            sums["asked"] += 1
            acts["of"] += does
            for kind in kinds:
                of[kind] += 1
            if same:
                last = same[-1]
                sums["old"] += 1
                acts["old"] += does
                sums["under 15 s ago"] += at - last[0] < 15_000
                sums["15 to 60 s ago"] += 15_000 <= at - last[0] < 60_000
                sums["the older one was asked too"] += last[2]
                sums["the same events in both"] += last[2] and last[3] == its
                for kind in kinds:
                    old[kind] += 1
        late.append((at, words, asked, its))
    print(f"asked {sums['asked']}, old {sums['old']}: " + " · ".join(f"{what} {sums[what]}" for what in ("under 15 s ago", "15 to 60 s ago", "the older one was asked too", "the same events in both")))
    print(f"those with a move or a word: {acts['of']}, old {acts['old']}")
    print("by the event in the moment, old of all: " + " · ".join(f"{kind} {old[kind]} of {n}" for kind, n in of.most_common()))
    if sums["old"]:
        print("most of them are one thing going on, told twice" if sums["under 15 s ago"] * 2 > sums["old"] else "most of them come back after more than 15 s")
    return sums, acts


def one(job, ask):
    moment, heat = job
    messages = [{"role": role, "content": words} for role, words in moment["messages"]]
    messages[-1]["content"] += f"\nThe picture can't be sent with this one. What you see in it now, in your own words: \"{moment['seeing']}\"."
    try:
        return job, ask(messages, moment["model"], heat)
    except (OSError, ValueError, KeyError) as why:
        return job, why


def run(moments, ask=with_me.call):
    jobs, sums = [(moment, HEATS[(at + n) % 3]) for n, moment in enumerate(moments) for at in range(3)], collections.Counter()
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        for start in range(0, len(jobs), 8):
            for (moment, heat), text in four.map(lambda job: one(job, ask), jobs[start:start + 8]):
                if isinstance(text, Exception):
                    sums["failed"] += 1
                    print(f"call failed: {heat} {type(text).__name__} {getattr(text, 'code', '')}", flush=True)
                    if sums["failed"] > 4:
                        print("ended")
                        return tell(sums)
                    continue
                wished = with_me.wishes(text)
                new, there = anew.judged(moment, what_it_sees.field(text, "thought"))
                does = any(kind in DOES for kind in wished or ())
                for what, so in (("of", True), ("whole", wished is not None), ("new", new), ("there", there), ("does", does), ("does, new", does and new), ("no such kind", any(kind not in KINDS for kind in wished or ()))):
                    sums[heat, what] += so
    return tell(sums)


def tell(sums):
    print("| heat | asked | whole | **new** | of what is there | moves or speaks | of these new | no such kind | |\n|---:|---:|---:|---:|---:|---:|---:|---:|---|")
    share = lambda heat, what: 100 * sums[heat, what] / max(sums[heat, "of"], 1)
    shows, held = share(0.3, "new") <= 80, []
    for heat in HEATS:
        good = heat != 0.3 and share(heat, "new") >= 90 and sums[heat, "of"] - sums[heat, "whole"] <= sums[heat, "of"] / 60 and not sums[heat, "no such kind"] and \
            share(heat, "does") <= share(0.3, "does") + 5 and share(heat, "there") >= share(0.3, "there") - 5
        held += [heat] if good else []
        print(f"| {heat} | {sums[heat, 'of']} | {sums[heat, 'whole']} | **{sums[heat, 'new']}** | {sums[heat, 'there']} | {sums[heat, 'does']} | {sums[heat, 'does, new']} | {sums[heat, 'no such kind']} | {'as it is' if heat == 0.3 else 'held' if good else 'MISSED'} |")
    print("it shows nothing: at 0.3 they are new here" if not shows else f"{held[0]} goes in" if held else "none goes in")
    return sums


def test():
    seen = {"people_in_view": 0}
    text = lambda thought, act="none": f"thought: {thought}\nactions: {act}"
    rows = [(0, "", "Events since the last moment:\n  - 0 s ago: arrived\n", "", seen, text("somebody new came with bright boots"), 1),
            (9_000, "", "Events since the last moment:\n  - 1 s ago: arrived\n", "", seen, text("somebody new came with bright boots", "\n- look: left"), 1),
            (50_000, "", "You have weighed all that came", "", seen, text("somebody new came with bright boots"), 1),
            (90_000, "", "Something is new", "", seen, text("the window rattles tonight"), 1)]
    real, what_it_sees.thoughts = what_it_sees.thoughts, lambda *_: iter(rows)
    sums, acts = check("", 0, 100_000)
    what_it_sees.thoughts = real
    assert (sums["asked"], sums["old"], sums["under 15 s ago"], sums["the same events in both"]) == (3, 1, 1, 1) and (acts["of"], acts["old"]) == (1, 1), sums
    moment = {"messages": [("system", "page"), ("user", "Something is new.")], "seeing": "bright boots", "model": "m", "before": ["somebody new came with bright boots"], "at": 1}
    out = run([moment] * 60, lambda messages, _, heat: text("somebody new came with bright boots" if heat == 0.3 else "bright boots squeak across the floor", "\n- look: left" if heat == 1.0 else "none"))
    assert (out[0.3, "new"], out[0.7, "new"], out[1.0, "does"]) == (0, 60, 60), out
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default=datetime.datetime.now(with_me.ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--from", dest="begin", default="08:02")
    given.add_argument("--to", default="09:40")
    given.add_argument("--each", type=int, default=60)
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000)
    since, until = ms(given.begin), ms(given.to)
    check(given.record, since, until)
    if given.check:
        return None
    found = [one_ for one_ in with_me.moments(given.record, since - what_it_sees.TEN_MIN, until)]
    late, asked = collections.deque(), []
    thoughts = {at: what_it_sees.field(text, "thought") for at, _, _, _, _, text, _ in what_it_sees.thoughts(given.record, since - what_it_sees.TEN_MIN, until)}
    for one_ in found:
        while late and one_["at"] - late[0][0] > what_it_sees.TEN_MIN:
            late.popleft()
        if one_["at"] >= since and one_["at"] in thoughts and ONLY_THINKS not in one_["messages"][-1][1]:
            asked.append({**one_, "before": [words for _, words in late]})
        late.append((one_["at"], thoughts.get(one_["at"], "")))
    picked = with_me.spread(asked, given.each)
    print(f"\n{len(asked)} asked moments with all their words in the record, {len(picked)} of them, the lamp itself had {sum(anew.judged(one_, thoughts[one_['at']])[0] for one_ in picked)} new")
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    return run(picked)


if __name__ == "__main__":
    main()
