#!/usr/bin/env python3
"""On its own, at a thought's warmth, 76 of 100 of its thoughts are new (the first hour of 29 December, 0907-2751), where a chain of 25 steps had 98. It runs dry with time. Does something from earlier that comes to its mind help?

    URL=… KEY=… python3 -B runs_dry.py RECORD --day 2026-12-29 --from 08:12 --to 09:01 [--steps 40]     # four chains side by side, two ways: 320 calls, four to five minutes
    python3 -B runs_dry.py RECORD --day … --from … --to … --check                                        # the moments, and how much of its day each has to go by; no model
    python3 -B runs_dry.py --test

RECORD, the model and the stand-in for the picture are with_me.py's: people's words go to the thinking's own model alone, and numbers alone are printed. Four real moments of a step that only thinks, by the clock, with nobody
there, spread over the time. Each goes on by itself for so many steps, with its own notes of the step before, **and what it thinks is held against all the lamp itself had thought in the ten minutes before,** some 240 thoughts, and
its own since. That is where the lamp stood, and a chain that begins with nothing isn't.
- `now`: as the lamp was asked, at 1.0
- `comes`: and one thing of its day so far, another each step, stands behind the moment: "something from earlier comes to your mind". It is in its history already. At 0.3 that alone brought 66 new of 100 for 55 (29 Dec, 0:49); with the
  warmth of a thought nobody has counted it

**Set before any call.** `now` new in more than 85 of 100: these chains don't show what the lamp does, and nothing is said. Else `comes` is worth building with: new in 90 of 100, and in no chain under 80 · of what is there no fewer than
`now`, less 5 of 100 · moves or says something no more than `now`, plus 3 of 100. *One missed, and it isn't built.*"""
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

WAYS = ("now", "comes")
ONLY_THINKS = "You have weighed all that came"
NOTE = re.compile(r'Your notes from your last step: "[^"]*"')


def picked(folder, since, until, n=4):
    all_ = [one for one in anew.moments(folder, since - what_it_sees.TEN_MIN, until) if one["at"] >= since]
    return with_me.spread([one for one in all_ if one["where"] == "nobody" and ONLY_THINKS in one["messages"][-1][1]], n)


def asked(one, way, step, notes):
    messages = [{"role": role, "content": words} for role, words in one["messages"]]
    if notes is not None:
        for message in messages[1:]:
            message["content"] = NOTE.sub(lambda _: f'Your notes from your last step: "{notes}"', message["content"])
    past = anew.earlier(one)
    if way == "comes" and past:
        messages[-1]["content"] += anew.COMES.format(past[(7 * step + one["at"]) % len(past)])
    messages[-1]["content"] += f"\nThe picture can't be sent with this one. What you see in it now, in your own words: \"{one['seeing']}\"."
    return messages


def chain(one, way, steps, ask):
    """What came of each step: (a whole answer, new, of what is there, moves or speaks); shorter where a call failed."""
    had, notes, out = list(one["before"]), None, []
    for step in range(steps):
        try:
            text = ask(asked(one, way, step, notes), one["model"], 1.0)
        except (OSError, ValueError, KeyError) as why:
            print(f"call failed: {way} {type(why).__name__} {getattr(why, 'code', '')}: this chain ends", flush=True)
            break
        thought = what_it_sees.field(text, "thought").replace('"', "'")
        notes = what_it_sees.field(text, "my notes").replace('"', "'")
        wished = with_me.wishes(text)
        new, there = anew.judged({**one, "before": had}, thought)
        out.append((wished is not None, new, there, any(kind in (*with_me.MOVES, "talk", "when they turn to me") for kind in wished or ())))
        had = (had + [thought])[-max(len(one["before"]), 25):]
    return out


def run(moments, steps, ask=with_me.call):
    jobs = [(n, one, way) for n, one in enumerate(moments, 1) for way in WAYS]
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = list(four.map(lambda job: chain(job[1], job[2], steps, ask), jobs))
    sums, least = collections.Counter(), collections.defaultdict(lambda: 100)
    print("| chain | its thoughts before | things of its day | way | steps | whole | new | of what is there | moves or speaks |\n|---:|---:|---:|---|---:|---:|---:|---:|---:|")
    for (n, one, way), steps_ in zip(jobs, got):
        sums_ = [sum(step[at] for step in steps_) for at in range(4)]
        print(f"| {n} | {len(one['before'])} | {len(anew.earlier(one))} | {way} | {len(steps_)} | " + " | ".join(map(str, sums_)) + " |")
        sums[way, "of"] += len(steps_)
        for at, what in enumerate(("whole", "new", "there", "does")):
            sums[way, what] += sums_[at]
        least[way] = min(least[way], 100 * sums_[1] // max(len(steps_), 1))
    share = lambda way, what: 100 * sums[way, what] / max(sums[way, "of"], 1)
    for way in WAYS:
        print(f"{way}: new {share(way, 'new'):.0f} of 100, the poorest chain {least[way]} · of what is there {share(way, 'there'):.0f} · moves or speaks {share(way, 'does'):.0f}")
    if share("now", "new") > 85:
        print("these chains don't show what the lamp does: nothing is said")
    else:
        held = share("comes", "new") >= 90 and least["comes"] >= 80 and share("comes", "there") >= share("now", "there") - 5 and share("comes", "does") <= share("now", "does") + 3
        print("`comes`: all held" if held else "`comes`: MISSED, it isn't built")
    return sums


def test():
    one = {"at": 60_000, "messages": [("system", "page"), ("user", 'At ten:\n  - they said: "the train was late again today"\nYour notes from your last step: "x"'), ("user", f"A new moment.\n{ONLY_THINKS}.")],
           "seeing": "a cup", "model": "m", "before": ["is the red cup new", "what a grey sky"], "where": "nobody"}
    first, later = asked(one, "comes", 0, None), asked(one, "now", 3, "y")
    assert "comes to your mind: they said" in first[-1]["content"] and '"x"' in first[1]["content"] and '"y"' in later[1]["content"] and "comes to your mind" not in later[-1]["content"]
    number = iter(range(1_000))
    fresh = "sun moon rain wind snow frost dust smoke leaf root stone sand clay iron gold salt milk bread plum pear corn oats bean rice hay wool silk lace rope sail mast keel oar".split()

    def ask(messages, _, heat):
        assert heat == 1.0
        n = next(number)
        new = "comes to your mind" in messages[-1]["content"]
        return f"thought: {f'{fresh[n % 33]} and {fresh[(5 * n + 7) % 33]} near {fresh[(11 * n + 3) % 33]}' if new else 'is the red cup new'}\nmy notes: n\nactions: none"
    sums = run([one], 10, ask)
    assert sums["now", "new"] == 0 and sums["comes", "new"] >= 8 and sums["comes", "of"] == 10, sums
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default=datetime.datetime.now(with_me.ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--from", dest="begin", default="08:12")
    given.add_argument("--to", default="09:01")
    given.add_argument("--steps", type=int, default=40)
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000)
    moments = picked(given.record, ms(given.begin), ms(given.to))
    for n, one in enumerate(moments, 1):
        clock = datetime.datetime.fromtimestamp(one["at"] / 1000, with_me.ZONE).strftime("%H:%M:%S")
        print(f"chain {n}: {clock}, {len(one['before'])} thoughts in the ten minutes before, {len(anew.earlier(one))} things of its day in its history")
    if given.check or not moments:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    return run(moments, given.steps)


if __name__ == "__main__":
    main()
