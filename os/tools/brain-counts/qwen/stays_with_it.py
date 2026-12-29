#!/usr/bin/env python3
"""Alone, the lamp thinks some 23 times a minute, and 24 of 100 thoughts are the same as one of the last ten minutes: 0 as the one right before (the first hour of 29 December, `0907-2751`). Nobody has 230 new thoughts about an empty desk.
If the thought says itself how long it stays with it, are they new then? (`os/docs/when-it-thinks.md`, step 2, decided on 28 December: only with nobody there, and whatever happens begins the next at once.)

    URL=… KEY=… python3 -B stays_with_it.py RECORD --day 2026-12-29 --from 08:12 --to 09:01     # four chains side by side, some 240 calls, and 30 more: about four minutes
    python3 -B stays_with_it.py RECORD --day … --from … --to … --check                           # the moments, no model
    python3 -B stays_with_it.py --test

RECORD, the model, the stand-in for the picture, the four real moments and what is new are `runs_dry.py`'s (Quiet 2): people's words go to the thinking's own model alone, and numbers alone are printed. **Each chain begins where the lamp stood,**
with all it had thought in the ten minutes before. Then it goes on by its own clock: its page asks for one line more, `again in`, and the next thought comes that much later, or as soon as the model has answered. The time on its page
goes with it. *Only the thoughts after its first ten minutes count,* once the lamp's own 240 are out of the window: that is how it would be from then on.
**Bars, set before any call. One missed, and it isn't built:**
- **new in 90 of 100, and in no chain under 80** · of what is there in 95 of 100
- a number that can be read in 95 of 100
- **never late:** fifteen notes to itself of something it means to look at, from ten seconds to twenty minutes from then, twice each (`again.py`): never later than that, 30 of 30
On 28 December, at 0.3 and in other words, two of these thirty were late, and half a minute or more was chosen in 20 of 30, for a bar of 26. *That bar isn't taken over:* it was a guess at what would be enough, and new thoughts are what it was for. The
line says now that what it means to look at comes first.
Beside them, without a bar (Quiet 2): how often it would think in an hour. *A thought every ten seconds is still a living thing; one every two minutes may be too few for what it is to do by itself in an hour.*
**A lamp that thinks the very same things, only every ten seconds, would hold "new" as well** (Reviewer 5, tried on this script: 94 of 100 with thoughts drawn by lot, as there are 60 in the window to be like and not 230). So two rows more, no bars, and what may be said by them, set before the run:
- **held against its last thoughts, as many as the lamp had in the ten minutes before, however long ago they were:** 60 of 100 were new so this morning in chains without a pause (`0928-2791`)
- **by lot:** what the pause alone would bring, if as many thoughts gave 60, or the 76 of the lamp's own hour
*"Its thoughts are newer" may be said only if the first is 85 or more, nine over what the lamp has anyway, which for eighty thoughts is no luck, and "new" lies above the larger of the two by lot. Else: it thinks less often, so it repeats itself less, and no more than that. It is worth building for that too, as decided on 28 December, but the row then has to say how many thoughts an hour it had.*
*What it can't show:* a room in which something does happen, whether it then wakes at once (step 1, tested), and a picture that changes by itself, as the light does. **It is asked of the model and not of a lamp: it says whether to build, and makes no number of the row.**"""
import argparse
import collections
import concurrent.futures
import datetime
import os
import re
import sys

import runs_dry
import what_it_sees
from runs_dry import anew, with_me
import again

FIELD = ("You are on your own, so write one line more, between your notes and your actions: \"again in: \" and for how many seconds you stay with this thought before you want your next one, if nothing happens, as a number. "
         "0 is right away. If you mean to look at something at a time, no later than that. Whatever happens begins your next thought at once, so nothing is missed.\n")
FIRST, TEN_MIN, COUNTED, MOST = 2.6, 600, 20, 90        # seconds until the next thought as it is today; the window; thoughts of each chain that count; steps at most

NEWER, LOT = 85, (0.60, 0.76)     # new of all thoughts with as many as today to be like: in such chains, and on the lamp in its own hour (29 Dec)


def lined(messages):
    """With the line asked for on its newest page, behind "you have weighed all that came"; None where that isn't there. The opening stays as it is: with somebody there nothing is different, to the letter."""
    before, weighed, behind = messages[-1]["content"].partition(runs_dry.ONLY_THINKS)
    if not weighed:
        return None
    line, _, rest = behind.partition("\n")
    return [*messages[:-1], {**messages[-1], "content": f"{before}{weighed}{line}\n{FIELD}{rest}"}]


LONG = re.compile(r"(for (?:at least )?|, last )(?:(\d+) h)?(?: ?(\d+) min)?(?: ?(\d+) s)?(?= now\.| ago\.)")


def longer(seconds):
    """As the page says it (`now::for_how_long`)."""
    s = int(seconds)
    return f"{s} s" if s < 60 else f"{s // 60} min" if s < 3600 else f"{s // 3600} h" + (f" {s % 3600 // 60} min" if s % 3600 // 60 else "")


def own_time(words, seconds):
    """How long it has had the time to itself, and when it last moved, so many seconds on."""
    def on(found):
        h, m, s = (int(found[n] or 0) for n in (2, 3, 4))
        return found[1] + longer(h * 3600 + m * 60 + s + seconds)
    return "\n".join(LONG.sub(on, line) if line.startswith("You have the time to yourself") else line for line in words.split("\n"))


def later(messages, seconds, gap):
    """Its newest page so many seconds on, the step before `gap` seconds ago."""
    def on(found):
        minutes = (int(found[1]) * 60 + int(found[2]) + int(seconds // 60)) % 1440
        return f"It is {minutes // 60:02}:{minutes % 60:02}"
    words = re.sub(r"It is (\d\d):(\d\d)", on, messages[-1]["content"], count=1)
    words = re.sub(r"since your last step \(\d+ s ago\)", f"since your last step ({gap:.0f} s ago)", words)
    return [*messages[:-1], {**messages[-1], "content": own_time(words, seconds)}]


def chain(one, ask):
    """[(when, in s; the seconds it chose or None; new; of what is there; moves or speaks; new against as many as it had; how many were in the window)]"""
    all_ = list(one["before"])
    n = len(one["before"])
    had, notes, at, gap, out = [(-TEN_MIN * (n - k) / n, words) for k, words in enumerate(one["before"])], None, 0.0, FIRST, []
    while len(out) < MOST and sum(step[0] >= TEN_MIN for step in out) < COUNTED:
        messages = lined(runs_dry.asked(one, "now", 0, notes))
        try:
            text = ask(later(messages, at, gap), one["model"], 1.0)
        except (OSError, ValueError, KeyError) as why:
            print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}: this chain ends", flush=True)
            break
        thought = what_it_sees.field(text, "thought").replace('"', "'")
        notes = what_it_sees.field(text, "my notes").replace('"', "'")
        had = [(when, words) for when, words in had if at - when <= TEN_MIN]
        new, there = anew.judged({**one, "before": [words for _, words in had]}, thought)
        chose, as_many = again.seconds(text), anew.judged({**one, "before": all_[-n:]}, thought)[0]
        out.append((at, chose, new, there, any(kind in (*with_me.MOVES, "talk", "when they turn to me") for kind in with_me.wishes(text) or ()), as_many, len(had) / n))
        all_.append(thought)
        had.append((at, thought))
        gap = max(chose or 0, FIRST)
        at += gap
    return out


def ahead(ones, ask):
    """[(what it chose, by when it had to)] for each note, twice."""
    todo = [(ones[n % len(ones)], note, due) for n, (note, due) in enumerate(again.AHEAD * 2)]

    def one_(job):
        one, note, due = job
        try:
            return again.seconds(ask(lined(runs_dry.asked(one, "now", 0, note)), one["model"], 1.0)), due
        except (OSError, ValueError, KeyError) as why:
            print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
            return None, due
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        return list(four.map(one_, todo))


def run(moments, ask=with_me.call):
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = list(four.map(lambda one: chain(one, ask), moments))
    print("| chain | thoughts before it | steps | it chose, s, in the middle | the shortest · longest | after ten minutes: thoughts | new | of what is there | moves or speaks |\n|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    sums, least = collections.Counter(), 100
    for n, (one, steps) in enumerate(zip(moments, got), 1):
        chose, kept = sorted(step[1] for step in steps if step[1] is not None), [step for step in steps if step[0] >= TEN_MIN]
        print(f"| {n} | {len(one['before'])} | {len(steps)} | {chose[len(chose) // 2] if chose else '–'} | {f'{chose[0]} · {chose[-1]}' if chose else '–'} | {len(kept)} | " + " | ".join(str(sum(step[at] for step in kept)) for at in (2, 3, 4)) + " |")
        sums.update(steps=len(steps), read=len(chose), of=len(kept), new=sum(step[2] for step in kept), there=sum(step[3] for step in kept), does=sum(step[4] for step in kept), many=sum(step[5] for step in kept))
        for share in LOT:
            sums[share] += sum(share ** step[6] for step in kept)
        least = min(least, 100 * sum(step[2] for step in kept) // max(len(kept), 1))
        sums["short"] += len(kept) < COUNTED
    hours = sum(kept[-1][0] - kept[0][0] for steps in got for kept in [[step for step in steps if step[0] >= TEN_MIN]] if len(kept) > 1) / 3600
    if hours:
        print(f"\nit would think {(sums['of'] - sum(any(step[0] >= TEN_MIN for step in steps) for steps in got)) / hours:.0f} times an hour, where nothing happens; today it's some 1,400")
    if sums["of"]:
        many, lot = 100 * sums["many"] / sums["of"], [100 * sums[share] / sums["of"] for share in LOT]
        newer = many >= NEWER and 100 * sums["new"] / sums["of"] > max(lot)
        print(f"held against its last thoughts, as many as it had before: new {many:.0f} of 100 (60 without a pause) · by lot the pause alone would give {lot[0]:.0f}, or {lot[1]:.0f}. "
              + ("**Its thoughts are newer**" if newer else "**It thinks less often, so it repeats itself less: no more may be said**"))
    late = ahead(moments, ask)
    on_time = sum(chose is not None and chose <= due for chose, due in late)
    of = lambda what, all_: 100 * sums[what] / max(sums[all_], 1)
    print(f"\nnew {of('new', 'of'):.0f} of 100, the poorest chain {least} · of what is there {of('there', 'of'):.0f} · moves or speaks {of('does', 'of'):.0f} · a number {of('read', 'steps'):.0f} of 100 · on time {on_time} of {len(late)}"
          + (": late or without a number " + ", ".join(f"{due} s: {chose}" for chose, due in late if chose is None or chose > due) if on_time < len(late) else ""))
    if sums["short"]:
        print(f"{sums['short']} of {len(moments)} chains didn't get {COUNTED} thoughts beyond ten minutes in {MOST} steps: it stays too short with each, or a call failed. MISSED, it isn't built")
        return sums, False
    held = {"new": of("new", "of") >= 90 and least >= 80, "of what is there": of("there", "of") >= 95, "a number": of("read", "steps") >= 95, "never late": on_time == len(late)}
    print("Bars: " + " · ".join(f"{name} {'held' if ok else 'MISSED'}" for name, ok in held.items()) + (". It is built" if all(held.values()) else ". It isn't built"))
    return sums, all(held.values())


def test():
    page = "Answer: eleven short lines, then your actions.\nmy notes: ...\nactions:\n- act: ... (or another of the kinds below)"
    one = {"at": 60_000, "messages": [("system", page), ("user", 'At ten:\nYour notes from your last step: "x"'), ("user", f"A new moment.\nIt is 23:58 on Tuesday.\n{runs_dry.ONLY_THINKS}.\nNothing new since your last step (2 s ago).")],
           "seeing": "a cup", "model": "m", "before": ["is the red cup new"] * 240, "where": "nobody"}
    messages = later(lined(runs_dry.asked(one, "now", 0, None)), 180, 30)
    assert messages[0]["content"] == page and messages[-1]["content"].index(runs_dry.ONLY_THINKS) < messages[-1]["content"].index("again in:") < messages[-1]["content"].index("Nothing new since")
    assert "It is 00:01 on" in messages[-1]["content"] and "last step (30 s ago)" in messages[-1]["content"] and one["messages"][0][1] == page
    number = iter(range(10_000))
    word = lambda n, of: of + "".join("bcdfghklmn"[int(digit)] + "a" for digit in f"{n:04}")

    def says(chosen):
        def ask(messages, _, heat):
            n = next(number)
            due = next((due for note, due in again.AHEAD if f'"{note}"' in messages[1]["content"]), None)
            return f"thought: {word(n, 'su')} {word(n, 'mo')} {word(n, 'ri')} cup\nmy notes: n\nagain in: {chosen if due is None else min(chosen, due)}\nactions: none"
        return ask
    page_ = "You have the time to yourself: you are on your own, for at least 59 min now. In that time you have moved twice, last 40 s ago."
    assert own_time(page_, 90) == page_.replace("59 min", "1 h").replace("40 s", "2 min") and own_time(page_.replace("59 min", "1 h 5 min"), 0) == page_.replace("59 min", "1 h 5 min")
    steps = chain(one, says(30))
    assert steps[-1][5] and abs(steps[-1][6] - 20 / 240) < 0.01, steps[-1]
    # Reviewer 5's lamp: 838 thoughts, one drawn by lot each time. The pause alone makes them "new", and no more is said.
    import contextlib, io, random
    dice = random.Random(5)
    lots = [f"{word(k, 'su')} {word(k, 'mo')} {word(k, 'ri')}" for k in range(838)]
    drawn = [{**one, "before": [dice.choice(lots) for _ in range(240)]} for _ in range(4)]
    with contextlib.redirect_stdout(io.StringIO()) as said:
        for _ in range(12):
            run(drawn, lambda messages, *_: f"thought: {dice.choice(lots)} cup\nmy notes: n\nagain in: 10\nactions: none")
    assert said.getvalue().count("no more may be said") == 12 and "Its thoughts are newer" not in said.getvalue(), said.getvalue()
    assert len(steps) == 40 and steps[1][0] == 30 and steps[-1][0] == 39 * 30, (len(steps), steps[-1])
    assert run([one] * 4, says(30))[1]
    assert not run([one] * 4, says(0))[1] and len(chain(one, says(0))) == MOST
    late = ahead([one], lambda *_: "thought: x\nagain in: 45\nactions: none")
    assert len(late) == 30 and sum(chose <= due for chose, due in late) == 22, late
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default=datetime.datetime.now(with_me.ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--from", dest="begin", default="08:12")
    given.add_argument("--to", default="09:01")
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000)
    moments = [one for one in runs_dry.picked(given.record, ms(given.begin), ms(given.to)) if one["before"] and lined(runs_dry.asked(one, "now", 0, None))]
    print(f"{len(moments)} moments with nobody there: " + ", ".join(f"{len(one['before'])} thoughts before it" for one in moments))
    if given.check or not moments:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    return run(moments)


if __name__ == "__main__":
    main()
