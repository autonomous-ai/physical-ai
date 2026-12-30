#!/usr/bin/env python3
"""It thinks the same again in 44 of 100 thoughts (28 Dec). What would make it think something new?

    URL=… KEY=… python3 -B a_new_thought.py RECORD --day YYYY-MM-DD [--each 50] [--ways now,lead,nonote,both]
    python3 -B a_new_thought.py RECORD --day YYYY-MM-DD --check     # how many moments, and how often the lamp thought the same again in them; no model
    URL=… KEY=… python3 -B a_new_thought.py RECORD --day YYYY-MM-DD --chain 25     # step after step, each with what it has just thought itself
    python3 -B a_new_thought.py --test

RECORD, the model, the stand-in for the picture and who is asked are with_me.py's, beside this folder: people's words go to the thinking's own model alone, and numbers alone are printed.
Real moments begun by the clock, spread over the day, each asked in every way, in turns:
- `now`: this checkout's lines, and whose time it is
- `lead`: and `thought:`, the one line of the eleven with nothing said about it, says what a thought is
- `nonote`: without its own note of the step before. *Not a mend, as it goes by that note: it shows what the note does*
- `both`
- `comes`: something that happened earlier comes to its mind, another one each time: a line of its own history, which it is sent already, put beside what it sees now
- `leads`: `comes` and `lead`
- `t0.7`, `t1.0`: `now` at that temperature, and `comes0.7` the same with `comes`. The thinking has the 0.3 of a reply to a person (`REPLY_TEMPERATURE`): nobody chose it for thoughts, and at 0.3 the same scene gives nearly the same words
- `told`: with the last twenty different thoughts of its last ten minutes, as what they are
*New* is a thought that shares less than most of its words with each of the last ten minutes (`what_it_sees.alike`). *Of what is there*: it shares a word with the moment or what it sees.
**Bars, before any run:** new in 9 of 10 · of what is there no fewer than `now`, less 1 in 20 · moves and words no more than `now`, plus 1 in 20.
**Read, 29 Dec 00:16,** 50 moments: new in 39 with `now`, where the lamp itself had 28 · **27 with `told`: shown its thoughts it writes them again,** as it did with its records · 31 with `told` and a line that asks for a new one · empty lines left out: no sooner, 1.1 s all four.

**`--chain`:** the model writes again what it sees it wrote: sent its own records it had one thought for 855 steps (25 Dec, #12964), and no single moment shows that. So from four real moments, spread over the day,
it goes on by itself: the moment stays as it is, and each step gets the notes of the step before it. **Bar: new in 9 of 10, and in no chain under 8 of 10.**
**Read, 29 Dec 00:29,** 100 steps each: new in 52 with `now`, 51 `lead`, 49 `nonote`, 61 `both`. In a scene that stays as it is it runs out of thoughts, however it is asked. So `comes`.
**Read, 00:49:** 66 with `comes`, 62 `leads`, 55 `now`: eleven better, and far from 90. So `t0.7` and `t1.0`.
**Read, 01:11: 98 of 100 at `t1.0`,** 85 at `t0.7`, 84 `comes0.7`, 62 `now`, each record whole; of what is there 99, 93, 96, 99; moves or says something 7, 2, 2, 9. So a step that only thinks is asked at 1.0 (`THOUGHT_TEMPERATURE`).

**`--long 150`:** those chains were of 25 thoughts, and ten minutes on the lamp have 150 to 250. There it was new in 77 of 100 by day and 65 alone at night (prints 3439 and 3489), and held against its last ten alone in 95 and 91. So 98 of 100 was a number about 25 thoughts. Two moments with nobody there, two ways, 150 steps each, two chains side by side: 600 calls.
- `t1.0`: as the lamp is today
- `comes1.0`: and something else of its own day comes to its mind at each step, each line once before any comes again
**What it was just handed isn't new** (Reviewer 5, 8198296808): a thought of which six of ten words stand in that line counts as none, and has a column. Their made-up lamp that only says the line after held every bar with 160 lines and more.
Beside it: how many different lines there were, and how many notes name somebody, in both ways: that hour's history is full of words the ear made out of noise.
**Bars, before the run:** `t1.0` is new in 50 to 85 of 100, as on the lamp, or this chain is no picture of it and nothing is said. `comes1.0`: new in 90 of 100 and in no chain under 85 · of what is there in 95, as before · moves or says something in no more than 1 of 20 above `t1.0`. Missed by any: nothing is built."""
import argparse
import collections
import concurrent.futures
import datetime
import os
import random
import re
import sys
import time
import urllib.error

import notes_of_nobody
import what_it_sees
from what_it_sees import with_me

WAYS = ("now", "lead", "nonote", "both", "comes", "leads", "t0.7", "t1.0", "comes0.7", "comes1.0", "told")
COMES = "\nNothing new is here, and something from earlier comes to your mind: {}"
THOUGHT = "\nthought: ...\n"
LEAD = "\nthought: ... (where what you see or hear takes you: what it is for, how it came to be there, what it is like, what may come of it)\n"
NOTE = re.compile(r'\n?Your notes from your last step: "[^"]*"')


def told(before):
    different = list(dict.fromkeys(words for words in before if words))[-20:]
    return "\nWhat you have thought in the last ten minutes: " + " · ".join(f'"{words}"' for words in different) if different else ""


def at_its_heat(ask, messages, model, way):
    heat = re.search(r"[0-9.]+$", way)
    return ask(messages, model, float(heat[0])) if heat else ask(messages, model)


def earlier(one):
    """What happened, line by line, as its history tells it: all but the newest moment."""
    lines = [line.strip()[2:] for _, words in one["messages"][1:-1] for line in words.splitlines() if line.startswith("  - ")]
    return list(dict.fromkeys(line for line in lines if len(line.split()) >= 5))


def handed(one, way):
    """What of its day comes to its mind in this step. In a long chain each once before any comes again: by seven a step only a seventh of them came where their number divides by seven."""
    past = earlier(one)
    if not past or not way.startswith("comes"):
        return ""
    n = len(one["before"])
    if way == "comes1.0":
        return random.Random(f"{one['at']}-{n // len(past)}").sample(past, len(past))[n % len(past)]
    return past[(7 * n + one["at"]) % len(past)]


def asked(one, way, was, new):
    messages = with_me.asks(one, "fact", was, new)
    if not messages or THOUGHT not in messages[0]["content"] :
        return None
    if way == "told":
        messages[-1]["content"] += told(one["before"])
    if way in ("comes", "leads", "comes0.7", "comes1.0"):
        line = handed(one, "comes" if way == "leads" else way)
        if line:
            messages[-1]["content"] += COMES.format(line)
    if way in ("lead", "both", "leads"):
        messages[0]["content"] = messages[0]["content"].replace(THOUGHT, LEAD, 1)
    if way in ("nonote", "both"):
        for message in messages[1:]:
            message["content"] = NOTE.sub("", message["content"]) or "Nothing yet."
    return messages


def moments(folder, since, until):
    late, before = collections.deque(), {}
    for at, _, _, _, _, text, _ in what_it_sees.thoughts(folder, since, until):
        while late and at - late[0][0] > what_it_sees.TEN_MIN:
            late.popleft()
        before[at] = ([words for _, words in late], what_it_sees.field(text, "thought"))
        late.append((at, before[at][1]))
    return [{**one, "before": before[one["at"]][0], "thought": before[one["at"]][1]} for one in with_me.moments(folder, since, until) if one["cause"] == "clock" and one["at"] in before]


def judged(one, thought):
    words = what_it_sees.bag(thought)
    there = what_it_sees.bag(one["seeing"]) | what_it_sees.bag(" ".join(earlier(one))) | what_it_sees.bag(one["messages"][-1][1])
    return len(words) >= 2 and not any(what_it_sees.alike(words, what_it_sees.bag(past)) for past in one["before"]), bool(words & there)


def run(picked, ways, was, new, ask=with_me.call):
    sums, took, late = collections.Counter(), collections.defaultdict(list), 0
    for n, one in enumerate(picked):
        for at in range(len(ways)):
            way = ways[(n + at) % len(ways)]
            began = time.monotonic()
            try:
                text = at_its_heat(ask, asked(one, way, was, new), one["model"], way)
                late = 0
            except (OSError, ValueError, KeyError) as why:
                late += 1
                print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
                if late > 1 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                    print("ended")
                    return tell(sums, took, ways)
                time.sleep(20)
                continue
            took[way].append((time.monotonic() - began, len(text)))
            wished = with_me.wishes(text)
            is_new, there = judged(one, what_it_sees.field(text, "thought"))
            sums[way, "of"] += 1
            sums[way, "whole"] += wished is not None
            sums[way, "new"] += is_new
            sums[way, "there"] += there
            sums[way, "does"] += any(kind in (*with_me.MOVES, "talk", "when they turn to me") for kind in wished or ())
    return tell(sums, took, ways)


def tell(sums, took, ways):
    print("| | asked | a whole answer | **a new thought** | of what is there | moves or says something | the whole answer, s | letters |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    for way in ways:
        times, sizes = sorted(one[0] for one in took[way]), sorted(one[1] for one in took[way])
        if times:
            print(f"| {way} | {sums[way, 'of']} | {sums[way, 'whole']} | **{sums[way, 'new']}** | {sums[way, 'there']} | {sums[way, 'does']} | {times[len(times) // 2]:.2f} | {sizes[len(sizes) // 2]} |")
    return sums


def chain(picked, ways, steps, was, new, ask=with_me.call):
    """The same moment on and on, with its own notes and thoughts of before."""
    print("| | chain | steps | a whole answer | a new thought | of what is there | moves or says something |\n|---|---:|---:|---:|---:|---:|---:|")
    out = collections.Counter()
    for n, one in enumerate(picked):
        for way in ways:
            had, notes, news, does, of, whole, there = [], None, 0, 0, 0, 0, 0
            for _ in range(steps):
                here = {**one, "before": had}
                messages = asked(here, way, was, new)
                if notes is not None:
                    for message in messages[1:]:
                        message["content"] = re.sub(r'Your notes from your last step: "[^"]*"', lambda _: f'Your notes from your last step: "{notes}"', message["content"])
                try:
                    text = at_its_heat(ask, messages, one["model"], way)
                except (OSError, ValueError, KeyError) as why:
                    print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}: this chain ends", flush=True)
                    if isinstance(why, urllib.error.HTTPError) and why.code < 500:
                        return out
                    break
                thought = what_it_sees.field(text, "thought").replace('"', "'")
                notes = what_it_sees.field(text, "my notes").replace('"', "'")
                of += 1
                whole += with_me.wishes(text) is not None
                is_new, of_there = judged(here, thought)
                news += is_new
                there += of_there
                does += any(kind in (*with_me.MOVES, "talk", "when they turn to me") for kind in with_me.wishes(text) or ())
                had.append(thought)
            out[way, "new"] += news
            out[way, "of"] += of
            print(f"| {way} | {n + 1} | {of} | {whole} | {news} | {there} | {does} |", flush=True)
    print(" · ".join(f"{way}: new in {out[way, 'new']} of {out[way, 'of']}" for way in ways))
    return out


def long(picked, steps, was, new, ask=with_me.call):
    """Chains as long as ten minutes of the lamp, two side by side; the bars, and how new it stays the longer it goes."""
    ways, one_by_one = ("t1.0", "comes1.0"), [(n, way) for n in range(len(picked)) for way in ("t1.0", "comes1.0")]
    with concurrent.futures.ThreadPoolExecutor(2) as two:
        got = dict(zip(one_by_one, two.map(lambda given: steps_of(picked[given[0]], given[1], steps, was, new, ask), one_by_one)))
    print("| | chain | steps | new | of 100 | in the first 25 | in the last 50 | of what is there | moves or says something | only says the line after | a note names somebody | lines of its day |\n|---|" + "---:|" * 11)
    share = lambda some: 100 * sum(some) / len(some) if some else 0.0  # noqa: E731
    sums = {}
    for way in ways:
        for n in range(len(picked)):
            its = got[n, way]
            news, there, does, after, named = zip(*its) if its else ((),) * 5
            print(f"| {way} | {n + 1} | {len(its)} | {sum(news)} | {share(news):.0f} | {share(news[:25]):.0f} | {share(news[-50:]):.0f} | {sum(there)} | {sum(does)} | {sum(after)} | {sum(named)} | {len(earlier(picked[n]))} |")
        every = [one for n in range(len(picked)) for one in got[n, way]]
        sums[way] = [share(some) for some in zip(*every)] if every else [0.0] * 5
    whole = all(len(its) == steps for its in got.values())
    poorest = min(share([one[0] for one in got[n, "comes1.0"]]) for n in range(len(picked)))
    (today, _, moves, _, named), (comes, there, does, after, names) = sums["t1.0"], sums["comes1.0"]
    said = "a chain broke off: nothing is said" if not whole else "**it is no picture of the lamp: nothing is said**" if not 50 <= today <= 85 else \
        "**held**" if comes >= 90 and poorest >= 85 and there >= 95 and does <= moves + 5 else "**missed: nothing is built**"
    print(f"\n- t1.0 {today:.0f} · comes1.0 {comes:.0f}, the poorest chain {poorest:.0f}, of what is there {there:.0f}, moves or says something {does:.0f} for {moves:.0f}, only says the line after {after:.0f}, a note names somebody {names:.0f} for {named:.0f}: {said}")
    return said


def steps_of(one, way, steps, was, new, ask):
    had, notes, out = [], None, []
    for _ in range(steps):
        here = {**one, "before": had}
        messages = asked(here, way, was, new)
        if notes is not None:
            for message in messages[1:]:
                message["content"] = re.sub(r'Your notes from your last step: "[^"]*"', lambda _: f'Your notes from your last step: "{notes}"', message["content"])
        for again in (True, False):
            try:
                text = at_its_heat(ask, messages, one["model"], way)
                break
            except (OSError, ValueError, KeyError) as why:
                if not again or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                    print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}: this chain ends", flush=True)
                    return out
                time.sleep(5)
        thought = what_it_sees.field(text, "thought").replace('"', "'")
        notes = what_it_sees.field(text, "my notes").replace('"', "'")
        is_new, there = judged(here, thought)
        line, words = handed(here, way), what_it_sees.bag(thought)
        said_after = bool(line and words) and len(words & what_it_sees.bag(line)) >= 0.6 * len(words)
        out.append((is_new and not said_after, there, any(kind in (*with_me.MOVES, "talk", "when they turn to me") for kind in with_me.wishes(text) or ()), said_after, any(map(notes_of_nobody.somebody, [notes, *notes_of_nobody.notes(text)]))))
        had.append(thought)
    return out


def test():
    was, new = with_me.texts(with_me.HERE / "was"), with_me.texts(with_me.LAMP / "thought")
    one = {"at": 60_000, "messages": [("system", was["character"] + "\n" + was["steps"] + "\n\n" + was["manners"] + "\n\n" + was["record"]), ("user", "Now. A red cup.")], "seeing": "a cup", "own": (1, 0, None), "turned": False, "seen": True,
           "here": False, "model": "m", "before": ["is the red cup new", "is the red cup new", "what a grey sky"]}
    assert asked(one, "told", was, new)[-1]["content"].endswith('ten minutes: "is the red cup new" · "what a grey sky"')
    noted = {**one, "messages": [one["messages"][0], ("user", 'At ten:\nYour notes from your last step: "x"'), one["messages"][1]]}
    past = {**one, "before": [], "messages": [one["messages"][0], ("user", "At ten:\n  - they said: \"the train was late again\""), one["messages"][1]]}
    assert asked(past, "comes", was, new)[-1]["content"].endswith('to your mind: they said: "the train was late again"') and COMES[:20] not in asked(past, "now", was, new)[-1]["content"]
    assert "Your notes" in asked(noted, "lead", was, new)[1]["content"] and asked(noted, "both", was, new)[1]["content"] == "At ten:"
    sums = run([one] * 4, list(WAYS), was, new, lambda messages, *_: "thought: " + ("the cup casts a long shadow" if LEAD in messages[0]["content"] else "is that red cup new") + "\nactions: none")
    assert [sums[way, "new"] for way in WAYS] == [0, 4, 0, 4, 0, 4, 0, 0, 0, 0, 0] and sums["lead", "there"] == 4 and sums["now", "whole"] == 4, sums
    turns = iter(["the cup casts a long shadow", "why is the window open", "why is the window open"])
    out = chain([{**one, "before": []}], ["lead"], 3, was, new, lambda messages, *_: f"thought: {next(turns)}\nmy notes: x\nactions: none")
    assert (out["lead", "new"], out["lead", "of"]) == (2, 3), out
    heats = []
    for way in ("now", "t1.0", "comes0.7"):
        at_its_heat(lambda *given: heats.append(given[2:]), [], "m", way)
    assert heats == [(), (1.0,), (0.7,)], heats
    letters = lambda n: "".join(chr(97 + int(digit)) for digit in str(n))  # noqa: E731
    talk = {**past, "messages": [past["messages"][0], ("user", "At ten:\n  - they said: \"the train was late again\"\n  - they said: \"a red cup is a cup\""), past["messages"][2]]}

    def lamp(stock, coming):
        """Thinks of the cup out of a stock of so many, or, where something comes to its mind, each thought anew in so many of 100."""
        n = collections.Counter()

        def answer(messages, *_):
            comes = COMES[:20] in messages[-1]["content"]
            n[comes] += 1
            at = (n[comes] if n[comes] % 100 < coming else n[comes] % 3) if comes else n[comes] % stock
            return f"thought: cup {letters(at)}q {letters(at)}w{'' if comes else 'z'}\nactions: none"
        return answer
    assert long([talk], 150, was, new, lamp(110, 97)) == "**held**"
    assert long([talk], 150, was, new, lamp(110, 60)).startswith("**missed")
    assert "no picture" in long([talk], 150, was, new, lamp(1_000, 97)) and "no picture" in long([talk], 150, was, new, lamp(20, 97))
    # Whoever only says after what it's handed has no thought of its own, however long its day was (Reviewer 5).
    day = {**past, "messages": [past["messages"][0], ("user", "At ten:\n" + "\n".join(f"  - they said: {letters(n)}q {letters(n)}w {letters(n)}e cup" for n in range(200))), past["messages"][2]]}
    today = lamp(110, 97)

    def parrot(messages, *_):
        line = messages[-1]["content"].partition("to your mind: ")[2]
        return f"thought: {line}\nactions: none" if line else today(messages)
    assert long([day], 150, was, new, parrot).startswith("**missed")
    lines = [handed({**day, "before": [""] * n}, "comes1.0") for n in range(200)]
    assert len(set(lines)) == 200 and handed({**day, "before": [""] * 200}, "comes1.0") in lines
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day")
    given.add_argument("--each", type=int, default=50)
    given.add_argument("--ways", default="now,lead,nonote,both")
    given.add_argument("--chain", type=int, default=0)
    given.add_argument("--long", type=int, default=0)
    given.add_argument("--from", dest="since", default="00:00")
    given.add_argument("--to", dest="until", default="23:59")
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    since, until = (datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1_000 for clock in (given.since, given.until))
    was, new = with_me.texts(with_me.HERE / "was"), with_me.texts(with_me.LAMP / "thought")
    found = [one for one in moments(given.record, since, until + 60_000) if one["before"] and asked(one, "now", was, new)]
    picked = with_me.spread(found, given.each)
    print(f"{len(found)} moments, {len(picked)} picked; the lamp itself thought something new in {sum(judged(one, one['thought'])[0] for one in picked)} of them")
    if given.check or not picked:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    if given.long:
        found = [one for one in found if one["here"] is False and len(earlier(one)) >= 20]
        print(f"{len(found)} of them have nobody there and twenty things or more in their history")
        return long(with_me.spread(found, 2), given.long, was, new) if len(found) >= 2 else None
    if given.chain:
        found = [one for one in found if len(earlier(one)) >= 5]
        print(f"{len(found)} of them have five things or more in their history")
        return chain(with_me.spread(found, 4), [way for way in WAYS if way in given.ways.split(",")], given.chain, was, new)
    return run(picked, [way for way in WAYS if way in given.ways.split(",")], was, new)


if __name__ == "__main__":
    main()
