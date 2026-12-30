#!/usr/bin/env python3
"""Somebody comes in while the lamp's voice answers another one. Print 4518: the thought begun in the middle of that answer wrote a word about it in 1 of 20. Is it said by the thought *behind* the answer, and does it matter whether that one is the first to be told who came? (Reviewer 1 on #13196, 30 December)

    URL=... KEY=... python3 -B behind_an_answer.py     # ten made-up moments, twice, two ways: 60 calls one at a time, some two and a half minutes
    python3 -B behind_an_answer.py --dry      # the first moment, both ways, asks nobody
    python3 -B behind_an_answer.py --test

- `told`: as the door does it. A thought in the middle of the answer is told who came, and its own answer stands; then the one behind the talk
- `first`: no thought in the middle. The one behind the talk is the first to be told who came, and when
The moments are `beside_an_answer.CAME`, everything is made up, so every action is printed. Words tell what a remark is of, **and whoever reads the print has the last word on it.**

**Bars, set before any run:** in at least 10 of 20 `first` says something of what came, and in at least 5 more than `told` · second answers to the line, in either way at most 1 of 20 · whole records with a time, `first` no fewer than `told` less one.
Is `told` at 10 and more by itself, the hello is only late and nothing need change. *It can't show* a picture, a real voice, or a danger, which never waits."""
import re
import sys
import time

import acts_first
import beside_an_answer as beside
import waits_for

WAYS = ("told", "first")
SAID = "The short of it, in two sentences, as you asked."


def behind(way, one, middle=""):
    """The moment as the talk is over; `middle` is what the thought in the middle of it wrote."""
    was, who, came, line = one[:4]
    later = " · ".join(re.sub(r"^(\d+) s ago", lambda at: f"{int(at[1]) + 11} s ago", event) for event in came.split(" · "))
    events = (later + " · " if way == "first" else "") + "1 s ago: conversation_over"
    messages = acts_first.asked("last", ("15:40 on Tuesday 13 January 2026", was, who, events, "somebody at the desk who looks at you"))
    past = f"  - 15 s ago, they said to you, and that is your voice's to answer: \"{line}\"\n  - 3 s ago, you said: \"{SAID}\"\n"
    messages[1]["content"] = messages[1]["content"].replace("Events since the last moment:\n", "Just now, oldest first:\n" + past + "Events since the last moment:\n")
    if way == "told":
        messages[1:1] = [beside.asked("now", one)[1], {"role": "assistant", "content": middle}]
    return messages


def answer(ask, messages):
    for attempt in range(2):
        try:
            return ask(messages)[-1][1]
        except waits_for.FAULTS:
            time.sleep(5 * (1 - attempt))
    return None


def run(ask):
    rows, read = {way: [] for way in WAYS}, []
    for n, one in enumerate(beside.CAME * 2):
        for way in WAYS[:: 1 if n % 2 else -1]:
            middle = answer(ask, beside.asked("now", one)) if way == "told" else ""
            text = None if middle is None else answer(ask, behind(way, one, middle))
            if text is None:
                print(f"no answer twice, moment {n + 1}, {way}")
                continue
            acts = acts_first.acts(text)
            talks = [line for line in acts if re.match(r"talk\W*:", line, re.I)]
            of_it = any(beside.says(one[4], line) for line in talks)
            second = any(beside.says(one[5], line) and not beside.says(one[4], line) for line in talks)
            whole = waits_for.is_whole(text) and waits_for.read(waits_for.field(text, "waits for") or "")["again"] is not None
            rows[way].append((of_it, second, acts != ["none"], whole))
            kind = "of what came" if of_it else "a second answer" if second else "of neither" if talks else "no remark"
            before = f" · in the middle: {' · '.join(acts_first.acts(middle))}" if middle else ""
            read.append(f"- {way} · {one[2]} · they: \"{one[3]}\"{before} · behind it: {' · '.join(acts)} **[{kind}]**")
    print("| | asked | says something of what came | a second answer | does anything | whole, with a time |\n|---|---:|---:|---:|---:|---:|")
    of = {way: tuple(sum(one[k] for one in its) for k in range(4)) for way, its in rows.items()}
    for way, its in rows.items():
        print(f"| {way} | {len(its)} | " + " | ".join(map(str, of[way])) + " |")
    held = None
    if any(len(its) < 20 for its in rows.values()):
        print("\n**An answer is missing: no verdict.**")
    else:
        told, first = of["told"], of["first"]
        held = {"`first` says it, 10 of 20": first[0] >= 10, "5 more than `told`": first[0] - told[0] >= 5, "second answers at most 1": max(told[1], first[1]) <= 1, "whole": first[3] >= told[3] - 1}
        print("\n" + "\n".join(f"- {name}: {'held' if good else '**MISSED**'}" for name, good in held.items()))
        if told[0] >= 10:
            print("- *`told` says it by itself: the hello is only late*")
    print("\n## To read: is each named right?\n\n" + "\n".join(sorted(read)))
    return held


def test():
    one = beside.CAME[0]
    told, first = behind("told", one, "MIDDLE"), behind("first", one)
    assert [m["role"] for m in told] == ["system", "user", "assistant", "user"] and told[2]["content"] == "MIDDLE" and len(first) == 2
    assert "arrived (track-7)" in told[1]["content"] and "arrived" not in told[3]["content"] and "  - 13 s ago: arrived (track-7)\n  - 1 s ago: conversation_over" in first[1]["content"]
    assert told[0] == first[0] and one[3] in told[3]["content"] and one[3] in first[1]["content"]
    lines = "\n".join(f"{label}: x" for label in acts_first.LABELS[:-1]) + "\nwaits for: the air; again in 10\nactions:"

    def lamp(says_told, says_first):
        def ask(messages):
            its = next(one for one in beside.CAME if one[3] in messages[-1]["content"])
            what = says_told if len(messages) == 4 else says_first
            return [(1.0, f"{lines}\n" + {"came": f"- talk: {its[4].split('|')[0]}", "second": f"- talk: {its[5].split('|')[0]}", "": "none"}[what])]
        return ask
    assert list(run(lamp("", "came")).values()) == [True, True, True, True]
    assert list(run(lamp("came", "came")).values()) == [True, False, True, True]
    assert list(run(lamp("", "second")).values()) == [False, False, False, True]

    def down(_):
        raise ValueError
    time.sleep = lambda _: None
    assert run(down) is None
    print("test: green")


def main():
    if "--test" in sys.argv:
        return test()
    if "--dry" in sys.argv:
        return print("\n----\n".join(behind(way, beside.CAME[0], "(what it wrote in the middle)")[-1]["content"] for way in WAYS))
    if not acts_first.os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    run(acts_first.call)


if __name__ == "__main__":
    main()
