#!/usr/bin/env python3
"""A thought of the door begins because something has just happened. If it writes first what it does and only then its twelve lines, how much sooner is that there, and does it still fit? (the PM on #13196, 8219563282, 30 December)

    URL=... KEY=... python3 -B acts_first.py     # ten made-up moments, twice, two ways: 40 calls one at a time, about a minute and a half
    python3 -B acts_first.py --dry      # the first moment as it is sent, asks nobody
    python3 -B acts_first.py --second     # the second try, with ten other moments
    python3 -B acts_first.py --test

**The first try, 30 December, print 4512: MISSED by its own bars.** 1.6 s sooner, and does something as often; but whole records in 18 of 20 and a time that can be read in 18, both by one. What got lost was the last line of all, `waits for`,
the one the door goes by. **`--second`** asks for that line right behind the actions (`SECOND`), on ten moments nobody has seen, with the same bars, set again before the run.

- `last`: this checkout's own question for a thought (`deploy/robots/lamp/thought/`), its actions behind the twelve lines
- `first`: the same, and one line more behind the moment, `ASKED`. The opening stays the one the service knows
Every moment is made up and told in words, so all of it may be printed. Behind the table stand both ways' actions side by side, A and B in no order, for two people to read; which is which stands at the very end.

**Bars, set before any run:**
| | |
|---|---|
| `first` has its actions there sooner, in the middle | by 0.7 s and more |
| the whole record is there | 19 of 20, and no fewer than `last` less one |
| the line `waits for`, by now the last of all, is there with a time that can be read | 19 of 20 |
| moments in which it does something | no more than 3 of 20 apart |
| **"A, B or alike, which fits better?"**, each of two readers who haven't seen the end | `first` in 9 of 20 and more, "alike" counting half |
Missed is any one of them, and then it stays as it is. *It can't show* what a picture would change: none is sent."""
import collections
import json
import os
import pathlib
import random
import re
import statistics
import sys
import time
import urllib.error
import urllib.request

import waits_for

OS = pathlib.Path(__file__).resolve().parents[3]
ASKED = "Something has just happened. This once write your actions first, as they stand in the record, and the twelve lines behind them.\n"
SECOND = "Something has just happened. This once write your actions first, as they stand in the record, then the line \"waits for\", and the other eleven lines behind them.\n"
WAYS = ("last", "first")
LABELS = (*waits_for.LABELS, *waits_for.ALSO.values(), "waits for")
# (when, what was, who is there, what happened, what it saw a moment ago)
MOMENTS = (
    ("08:55 on Monday 12 January 2026", "Ana left at six yesterday. Nobody has been here since.", "Ana is here, turned to you.", "4 s ago: arrived (track-1) · 1 s ago: known (track-1), Ana", "the desk with a closed notebook, and a woman in a wet coat who puts down her bag"),
    ("11:20 on Monday 12 January 2026", "Ana has written for an hour.", "Ana is here, busy, not turned to you.", "2 s ago: sudden_sound", "a woman at the desk with her hand in the air, and a mug in pieces on the floor beside her"),
    ("18:10 on Tuesday 13 January 2026", "Ana told you that she is taking the train to her sister.", "Nobody is here.", "3 s ago: left (track-1)", "the empty desk, and a pair of glasses on it"),
    ("15:05 on Tuesday 13 January 2026", "Ben has read for a while.", "Ben is here, turned to you.", "1 s ago: touch (head), for 6 s", "a man who smiles and draws his hand back from you"),
    ("16:40 on Wednesday 14 January 2026", "Ben has worked at the desk since two.", "Ben is here, busy, not turned to you.", "2 s ago, a look found something new: a small green cactus in a clay pot stands beside the keyboard", "a man who types, and a small green cactus beside his keyboard"),
    ("10:30 on Thursday 15 January 2026", "Ana asked you how long bread keeps, and you told her.", "Ana is here, not turned to you.", "2 s ago: conversation_over", "a woman who writes something on a yellow note"),
    ("12:15 on Thursday 15 January 2026", "Ana and Ben talked with each other for ten minutes about a birthday cake. You wait for their talk to end.", "Ana and Ben are here, not turned to you.", "1 s ago, what you were waiting for has come: their talk is over", "a woman and a man at the desk, both look into a lunch box"),
    ("17:50 on Friday 16 January 2026", "Ben said he would be back by ten to six to water the cactus.", "Nobody is here.", "now, the hour you named has come: at 17:50 whether Ben is back", "the empty desk, and the cactus with dry earth"),
    ("14:25 on Friday 16 January 2026", "The window has been shut since the morning. You wait for the air.", "Ana and Ben are here, busy.", "1 s ago, what you were waiting for has come: the air is stuffy now", "a woman who yawns and a man who rubs his eyes"),
    ("09:40 on Saturday 17 January 2026", "You wished to nod to Ana as she sat down.", "Ana is here, turned to you.", "2 s ago, your act: nod (failed, your motors are off)", "a woman who looks at you with her head to one side"),
)

OTHERS = (
    ("13:10 on Monday 19 January 2026", "Leo went for lunch an hour ago.", "Leo is here, turned to you.", "3 s ago: arrived (track-1) · 1 s ago: known (track-1), Leo", "a man with a paper bag who sits down and smiles"),
    ("10:45 on Monday 19 January 2026", "Leo and Mia have drawn on a large sheet of paper.", "Leo and Mia are here, busy.", "1 s ago: laughed (track-2)", "a woman who laughs with a pencil in her hand"),
    ("16:20 on Tuesday 20 January 2026", "Mia has read for a while.", "Mia is here, turned to you.", "2 s ago: hand_raised (track-1)", "a woman who waves at you with one hand"),
    ("19:30 on Tuesday 20 January 2026", "Leo said that he is going home.", "Nobody is here.", "4 s ago: left (track-1)", "the desk, and a phone lying beside the keyboard"),
    ("11:05 on Wednesday 21 January 2026", "Mia has written since nine.", "Mia is here, busy, not turned to you.", "2 s ago, a look found something new: gone, the blue cup beside the keyboard", "a woman who types; beside her keyboard is an empty place"),
    ("15:35 on Wednesday 21 January 2026", "Mia asked you for a word that means tired, and you gave her three.", "Mia is here, not turned to you.", "1 s ago: conversation_over", "a woman who writes with her head on her hand"),
    ("09:15 on Thursday 22 January 2026", "Mia has been on the phone for ten minutes. You wait for her call to end.", "Mia is here, not turned to you.", "1 s ago, what you were waiting for has come: their call is over", "a woman who puts her phone down and looks at the wall"),
    ("14:00 on Thursday 22 January 2026", "Leo has typed for two hours without a break. You wait for a stretch.", "Leo is here, turned to you.", "1 s ago, what you were waiting for has come: a stretch", "a man who stretches both arms over his head"),
    ("17:25 on Friday 23 January 2026", "Leo's timer ran for the tea.", "Leo is here, busy, not turned to you.", "2 s ago: a timer they had set has rung, and your voice has told them", "a man with headphones who looks at his screen"),
    ("08:40 on Friday 23 January 2026", "You turned your head to the window, and a hand stopped you.", "Mia is here, turned to you.", "2 s ago, your act: look right (cut, hand, your ask)", "a woman who takes her hand off you"),
)


def asked(way, one, says=ASKED):
    part = lambda name: (OS / "deploy/robots/lamp/thought" / name).read_text(encoding="utf-8").strip()  # noqa: E731
    when, was, who, came, saw = one
    system = "\n\n".join([part("character.md"), part("steps.md"), part("manners.md"), part("record.md"), "Your page of what was:\n" + was])
    events = "\n".join(f"  - {event}" for event in came.split(" · "))
    moment = (f"A new moment (change).\nIt is {when}.\n{who} Nobody speaks.\nEvents since the last moment:\n{events}\nWhat you saw a moment ago: \"{saw}\"\n"
              "Your light now: warm at level 3 of 5, the person's own light.\nNo picture from your camera comes with this moment.\n")
    return [{"role": "system", "content": system}, {"role": "user", "content": moment + says * (way == "first")}]


def call(messages):
    """[(seconds, the text until then)], one for each piece that came."""
    _, name, at = next(line.split()[:3] for line in (OS / "deploy/robots/lamp/models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))
    base = (os.environ.get("URL") or at).rstrip("/").removesuffix("/chat/completions")
    body = {"model": os.environ.get("MODEL") or name, "stream": True, "reasoning_effort": "none", "temperature": 0.3, "max_tokens": 1_000, "messages": messages}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    began, text, pieces = time.monotonic(), "", []
    with urllib.request.urlopen(request, timeout=40) as response:
        for raw in response:
            if raw.startswith(b"data:") and raw[5:].strip() != b"[DONE]":
                for choice in json.loads(raw[5:]).get("choices") or []:
                    text += (choice.get("delta") or {}).get("content") or ""
                    pieces.append((time.monotonic() - began, text))
    if not text:
        raise ValueError("no answer")
    return pieces


BEHIND = "|".join(map(re.escape, LABELS))


def there(pieces):
    """When its actions were all written: as another line of the record begins behind them, else at the end."""
    done = re.compile(rf"^[\W_]*actions[*_ ]*:.*?^[\W_]*(?:{BEHIND})[*_ ]*:", re.M | re.S | re.I)
    return next((at for at, text in pieces if done.search(text)), pieces[-1][0])


def acts(text):
    """Its actions alone, one a line."""
    found = re.search(rf"^[\W_]*actions[*_ ]*:(.*?)(?=^[\W_]*(?:{BEHIND})[*_ ]*:|\Z)", text, re.M | re.S | re.I)
    return [line.strip(" -") for line in (found[1] if found else "").splitlines() if line.strip(" -*")] or ["none"]


def run(ask, dice, moments=MOMENTS, says=ASKED):
    rows, pairs, gone = {way: [] for way in WAYS}, [], {way: collections.Counter() for way in WAYS}
    for n, (turn, one) in enumerate((turn, one) for turn in range(2) for one in moments):
        both = {}
        for way in WAYS[:: 1 if n % 2 else -1]:
            for attempt in range(2):
                try:
                    got = ask(asked(way, one, says))
                    break
                except urllib.error.HTTPError as why:
                    if why.code < 500 and why.code != 429:
                        raise
                    got = None
                except waits_for.FAULTS:
                    got = None
                time.sleep(5 * (1 - attempt))
            if got is None:
                print(f"no answer twice, moment {n + 1}, {way}")
                continue
            text, both[way] = got[-1][1], acts(got[-1][1])
            gone[way].update(waits_for.missing(text) + ["waits for"] * (waits_for.field(text, "waits for") is None))
            rows[way].append((there(got), got[-1][0], waits_for.is_whole(text) and waits_for.field(text, "waits for") is not None,
                              waits_for.read(waits_for.field(text, "waits for"))["again"] is not None, both[way] != ["none"]))
        if len(both) == 2:
            pairs.append((one, both))
    print("| | asked | its actions are there, s | nine in ten | the whole, s | the record is whole | a time that can be read | does something |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    out = {}
    for way, its in rows.items():
        if its:
            soon = sorted(one[0] for one in its)
            out[way] = (statistics.median(soon), *(sum(one[k] for one in its) for k in (2, 3, 4)))
            print(f"| {way} | {len(its)} | {out[way][0]:.2f} | {soon[len(soon) * 9 // 10]:.2f} | {statistics.median(one[1] for one in its):.2f} | {out[way][1]} | {out[way][2]} | {out[way][3]} |")
    print("\nlines that were missing: " + " · ".join(f"{way}: " + (", ".join(f"{label} {n}" for label, n in its.most_common()) or "none") for way, its in gone.items()))
    held = None
    if len(pairs) == 20:
        last, first = out["last"], out["first"]
        held = {"sooner by 0.7 s": last[0] - first[0] >= 0.7, "whole": first[1] >= max(19, last[1] - 1), "a time that can be read": first[2] >= 19, "does something as often": abs(first[3] - last[3]) <= 3}
        print("\n" + "\n".join(f"- {name}: {'held' if good else '**MISSED**'}" for name, good in held.items()) + "\n- the fifth is for two readers")
    else:
        print("\n**An answer is missing: no verdict.**")
    print("\n## For two readers: which fits better, A, B or alike? Don't read the last line before.\n")
    order = []
    for n, ((when, was, who, came, saw), both) in enumerate(pairs, 1):
        ways = dice.sample(WAYS, 2)
        order.append("A" if ways[0] == "first" else "B")
        print(f"{n}. {when[:5]}. {was} {who} **{came}** It saw: {saw}.")
        for name, way in zip("AB", ways):
            print(f"   - {name}: " + " · ".join(both[way]))
    print("\n" * 12 + "`first` was: " + " ".join(f"{n}{one}" for n, one in enumerate(order, 1)))
    return held


def test():
    lines = "\n".join(f"{label}: x" for label in waits_for.LABELS) + "\nwaits for: the air; again in 10"
    behind, before = f"{lines}\nactions:\n- act: lean\n- talk: ask", f"actions:\n- act: lean\n- talk: ask\n{lines}"
    assert acts(behind) == acts(before) == ["act: lean", "talk: ask"] and acts(f"{lines}\nactions: none") == acts(f"actions: none\n{lines}") == ["none"]
    steps = lambda text: [(at / 10, text[:at * 8]) for at in range(1, len(text) // 8 + 2)]  # noqa: E731
    assert there(steps(behind)) == steps(behind)[-1][0] and there(steps(before)) < 1 < there(steps(behind))
    last, first = asked("last", MOMENTS[0]), asked("first", MOMENTS[0])
    assert last[0] == first[0] and first[1]["content"] == last[1]["content"] + ASKED and "waits for: ..." in last[0]["content"]
    good = lambda messages: steps(before if ASKED in messages[1]["content"] else behind)  # noqa: E731
    assert all(run(good, random.Random(1)).values())
    assert not {one[0] for one in OTHERS} & {one[0] for one in MOMENTS} and asked("first", OTHERS[0], SECOND)[1]["content"].endswith(SECOND)
    moved = "actions:\n- act: lean\n- talk: ask\nwaits for: the air; again in 10\n" + "\n".join(f"{label}: x" for label in waits_for.LABELS)
    # Another name the program takes ends the actions as well.
    assert acts("actions:\n- act: lean\npeople: Ana") == ["act: lean"]
    assert acts(moved) == ["act: lean", "talk: ask"] and there(steps(moved)) < 1 and waits_for.is_whole(moved)
    assert all(run(lambda messages: steps(moved if SECOND in messages[1]["content"] else behind), random.Random(1), OTHERS, SECOND).values())
    worse = lambda messages: steps(f"actions: none\n{lines}".replace("; again in 10", "") if ASKED in messages[1]["content"] else behind)  # noqa: E731
    assert list(run(worse, random.Random(1)).values()) == [True, True, False, False]

    def down(messages):
        raise ValueError
    time.sleep = lambda _: None
    assert run(down, random.Random(1)) is None
    print("test: green")


def main():
    if "--test" in sys.argv:
        return test()
    given = (OTHERS, SECOND) if "--second" in sys.argv else (MOMENTS, ASKED)
    if "--dry" in sys.argv:
        return print(asked("first", given[0][0], given[1])[1]["content"])
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    run(call, random.Random(), *given)


if __name__ == "__main__":
    main()
