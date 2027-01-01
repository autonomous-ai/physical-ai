#!/usr/bin/env python3
"""The first word among others takes 3.9 s and 2.1 to 2.4 in the quiet: in which step do these 1.6 s lie? Row 9 of Wednesday (PM on #13392, 8279073026, 2).

    python3 -B beside_quiet.py --among FOLDER... --quiet FOLDER...        folders of played lists, as as_played.py reads them: cases.jsonl and bus.jsonl, or .gz. No model, no journal, no word printed
    python3 -B beside_quiet.py --test

Each step begins where the one before it ends, and the first at the end of the question AS IT WAS PLAYED: so they add up to the whole wait, and nothing that lies side by side is counted twice
(my "without the line's end 2.9 s" of 31 December had that fault). What is got ready while the line is still open is in no step, it only makes a later one short.
  others talk on   the question is over -> the last sound in its line, where that is somebody else's
  line's end       -> the line is over and first read
  said to whom     -> it is settled that it was for the lamp, its better reading waited for
  first word       -> the talk's first words are with the voice
  first sound      -> it is heard: the voice's turn, its maker, the loudspeaker
Of `--quiet` only cases with one voice alone are taken, of `--among` all others. A list without the name ("no-name20") has its question in the one sentence of such a case.

**How the largest step is named, set before any run, 1 January:** the step with the largest mean above the quiet's AND the one that is furthest above the quiet's middle in the most answers over 4 s.
If these are two, both are named and nothing is called the largest. Fewer than 10 answers on either side: no verdict.
*What it can't tell:* why a step takes long; and a slower evening of the speech reader, 0.3 to 0.4 s on 31 December by hear-m2, looks like "line's end": best a quiet list of the same evening."""
import argparse
import collections
import gzip
import json
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import among as A
import as_played as P

S = A.slow
STEPS = ("others talk on", "line's end", "said to whom", "first word", "first sound")
LEAST = 10


def in_steps(one, asked_to):
    """From the played end of the question to the first sound, in the order they lie in."""
    ends = [one["until"]]
    for parts in (("line over",), ("read again", "for it?", "read again, waited"), ("first act", "acts", "words"), ("others talk", "voice")):
        ends.append(ends[-1] + sum(one[part] for part in parts))
    marks = [asked_to, *(max(asked_to, end) for end in ends)]
    return dict(zip(STEPS, (b - a for a, b in zip(marks, marks[1:]))))


def asks_in(case):
    """The questions of a case: by the lamp's name, or the one sentence of a case in which nobody else speaks."""
    said = [one for one in case["said"] if one.get("from") and one.get("to")]
    called = [one for one in said if P.CALL.search(one.get("words") or "")]
    return called or (said if len(said) == 1 else [])


def answers(folder, quiet):
    """(case, its steps), and how many questions had no sound or one before they were over."""
    lines, _ = A.lay_out(list(S.rows(folder)))
    out, without = [], 0
    for case in P.cases(folder):
        for asks in asks_in(case):
            if (P.beside(case, asks) == "one voice alone") != quiet:
                continue
            mine = [one for one in lines if one["from"] < asks["to"] and one["until"] > asks["from"]]
            last = max((one["from"] for one in mine), default=None)
            first = min((one for one in mine if one["from"] == last), key=lambda one: one["at"] + one["all"], default=None)
            if first is None or first["at"] + first["all"] <= asks["to"]:
                without += 1
                continue
            out.append((case.get("id"), in_steps(first, asks["to"])))
    return out, without


def mean(values):
    return sum(values) / len(values) if values else 0


def compare(among, quiet):
    """Rows by step, and which one is named."""
    rows = {}
    usual = {step: S.middle([steps[step] for _, steps in quiet]) for step in STEPS}
    slow = [steps for _, steps in among if sum(steps.values()) > S.SLOW_MS]
    furthest = collections.Counter(max(STEPS, key=lambda step: steps[step] - usual[step]) for steps in slow)
    for step in STEPS:
        here, there = [steps[step] for _, steps in among], [steps[step] for _, steps in quiet]
        rows[step] = (mean(here), mean(there), S.middle(here), S.middle(there), sum(ms > usual[step] + 500 for ms in here), furthest[step])
    if min(len(among), len(quiet)) < LEAST:
        return rows, usual, "NO VERDICT, fewer than 10 answers on one side"
    by_mean, by_slow = max(STEPS, key=lambda step: rows[step][0] - rows[step][1]), furthest.most_common(1)[0][0] if furthest else None
    return rows, usual, f"THE LARGEST STEP: {by_mean}" if by_slow in (None, by_mean) else f"TWO: {by_mean} by the mean, {by_slow} in the slow ones"


def tell(among, quiet):
    rows, usual, named = compare(among, quiet)
    whole = {name: [sum(steps.values()) for _, steps in some] for name, some in (("among", among), ("quiet", quiet))}
    s = lambda ms: f"{ms / 1000:.2f}"
    print("| step, s | among others, mean | quiet, mean | **more** | among, middle | quiet, middle | 0.5 s and more above the quiet, answers | furthest above it in those over 4 s |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    for step, (a, q, am, qm, many, far) in rows.items():
        print(f"| {step} | {s(a)} | {s(q)} | **{s(a - q)}** | {s(am)} | {s(qm)} | {many} of {len(among)} | {far} |")
    a, q = whole["among"], whole["quiet"]
    print(f"| **the whole wait** | {s(mean(a))} | {s(mean(q))} | **{s(mean(a) - mean(q))}** | {s(S.middle(a))} | {s(S.middle(q))} | | {sum(ms > S.SLOW_MS for ms in a)} of {len(a)} over 4 s, quiet {sum(ms > S.SLOW_MS for ms in q)} of {len(q)} |")
    print("\n*Means add up down the column, middles don't.*\n\nOver 4 s, each with its steps:")
    for name, steps in sorted(among, key=lambda one: -sum(one[1].values())):
        if sum(steps.values()) > S.SLOW_MS:
            print(f"  {name}: {sum(steps.values()) / 1000:.1f} s = " + " + ".join(f"{step} {s(ms)}" for step, ms in steps.items() if ms >= 50))
    print(f"\n**{named}**")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--among", nargs="+", required=True)
    asks.add_argument("--quiet", nargs="+", required=True)
    given = asks.parse_args()
    sides = []
    for name, folders in (("among", given.among), ("quiet", given.quiet)):
        some = []
        for folder in folders:
            had, without = answers(folder, name == "quiet")
            some += had
            print(f"{name}, {os.path.basename(folder.rstrip('/'))}: {len(had)} answers, {without} without a sound behind the question")
        sides.append(some)
    print()
    tell(*sides)


def test():
    """A line in which somebody talks on for 4 s, one that is answered as in the quiet; and a question without the name."""
    base, us = 1_798_000_000_000, lambda ms: ms * 1000
    row = lambda at, topic, **body: json.dumps({"t": topic, "at": base + at, "b": body})

    def line(name, start, long, sound):
        over = start + long
        return [row(over + 500, "hearing/line", line=name, final=True, start_us=us(start), words="w", sound={"for_ms": long}), row(over + 600, "call/verdict", line=name, settled=True, called={"open": True}, at_us=us(over + 600)),
                row(sound, "act/progress", id="s" + name, status="started", kind="speech", what="say", cause=name, at_us=us(sound), took_ms=300)]

    said = lambda a, b, words, voice="Karen": {"from": base + a, "to": base + b, "words": words, "voice": voice}
    lists = {
        "among": (line("a", 1_000, 6_000, 9_000), [{"id": "one", "said": [said(1_000, 3_000, "Hey Lamp, what is it?"), said(3_400, 7_000, "The rain has stopped.", "Moira")]}]),
        "quiet": (line("b", 20_000, 2_000, 24_000) + line("c", 30_000, 2_000, 34_100),
                  [{"id": "two", "said": [said(20_000, 22_000, "Hey Lamp, and this?")]}, {"id": "three", "said": [said(30_000, 32_000, "What time is it?")]}, {"id": "four", "said": [said(40_000, 41_000, "Hey Lamp, who?")]}])}
    with tempfile.TemporaryDirectory() as folder:
        got = {}
        for name, (told, played) in lists.items():
            os.mkdir(here := os.path.join(folder, name))
            with open(os.path.join(here, "bus.jsonl"), "w") as out:
                out.write("\n".join(told))
            with gzip.open(os.path.join(here, "cases.jsonl.gz"), "wt") as out:
                out.write("\n".join(map(json.dumps, played)))
            got[name] = answers(here, name == "quiet")
        (among, none), (quiet, one) = got["among"], got["quiet"]
        assert [name for name, _ in among] == ["one"] and [name for name, _ in quiet] == ["two", "three"] and (none, one) == (0, 1), got
        steps = [round(ms) for ms in among[0][1].values()]
        assert steps == [4_000, 500, 100, 1_100, 300] and sum(steps) == 6_000, steps
        assert [round(ms) for ms in quiet[0][1].values()] == [0, 500, 100, 1_100, 300], quiet
        assert answers(os.path.join(folder, "among"), True) == ([], 0), "others' talk isn't the quiet"
        assert compare(among, quiet)[2].startswith("NO VERDICT")
        rows, _, named = compare(among * 10, quiet * 5)
        assert named == "THE LARGEST STEP: others talk on" and round(rows["others talk on"][0] - rows["others talk on"][1]) == 4_000 and rows["others talk on"][5] == 10, (named, rows)
        late = ("late", {**quiet[0][1], "first word": 30_000})
        assert compare(among * 10 + [late] * 9, quiet * 5)[2].startswith("TWO: first word by the mean"), compare(among * 10 + [late] * 9, quiet * 5)[2]
        tell(among * 10, quiet * 5)
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
