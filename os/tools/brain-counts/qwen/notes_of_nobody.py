#!/usr/bin/env python3
"""In an hour in an empty room it wrote 35 notes about people: they work, they talk, one is on the phone (core-loop-m2, 8197496696 on #13165). A note goes onto the day's page, and may be told to somebody in the morning. What had it been told as it wrote them? From the lamp's own record; no model is asked.

    notes_of_nobody.py RECORD --from "2026-12-30 01:26" --to "2026-12-30 02:27"
    notes_of_nobody.py --test

Prints counts alone, never a word of a note or a line. Of the thoughts with nobody there, as the thinking has it (`View::nobody_here`: no face in view, `here.someone` false), those that write a `note:` that names somebody and doesn't say that they left or aren't there.
**What it had been told,** in that moment and in the minute before: with each line heard goes whom it was said to, by `pai-mind`'s judge (`SaidTo::told`, `stream.rs`). The first that fits:

| | |
|---|---|
| *as if somebody were there* | "said to somebody else", "said on the phone", "they spoke to themselves", "said to a pet", or it was taken for the lamp's |
| *as nobody's* | "nobody spoke", "your own voice", "heard from a radio" |
| *nobody could tell, or no word on it* | the rest |
| *no line at all* | |

Beside each stands how often that is so of *all* its thoughts with nobody there: that's chance.
And of the notes: did its own `the people:` line name somebody in the same breath, and did the notes it was handed say so already?
**Set before the run,** over twenty notes and more: a row is the cause if it has at least half of them and one and a half times as many as chance. *As if somebody were there*: then a fact it is told is wrong, and that's mended and not its wording. *No line at all*: it makes them up, and what a note is for is asked for wrongly. None: we don't know."""
import collections
import json
import pathlib
import re
import sys
import tempfile

import what_it_sees as sees
from what_it_sees import with_me

MINUTE = 60_000
THERE = ("said to somebody else", "said on the phone", "they spoke to themselves", "said to a pet", '"called": {"open": true', '"called":{"open":true')
NOBODYS = ("nobody spoke", "your own voice", "heard from a radio")
ROWS = ("as if somebody were there", "as nobody's", "nobody could tell, or no word on it", "no line at all")


def heard(moment):
    """The lines heard since the last moment, as they stand on its page."""
    part = re.search(r"^Heard since the last moment:\n((?:  .*\n?)*)", moment, re.M)
    return [line for line in part[1].splitlines() if line.strip().startswith("- ")] if part else []


def told(lines):
    if not lines:
        return ROWS[3]
    if any(word in line for line in lines for word in THERE):
        return ROWS[0]
    return ROWS[1] if any(word in line for line in lines for word in NOBODYS) else ROWS[2]


def notes(text):
    return re.findall(r"^\s*- *note *: *(.+)$", text, re.M | re.I)


def count(found):
    all_of, of, lines, seen, had, writes = collections.Counter(), collections.Counter(), collections.deque(), 0, 0, 0
    for at, _, moment, before, world, text, _ in found:
        lines.extend((at, line) for line in heard(moment))
        while lines and at - lines[0][0] > MINUTE:
            lines.popleft()
        if (world.get("people_in_view") or 0) > 0 or with_me.of(world, "here", "someone") is not False:
            continue
        row = told([line for _, line in lines])
        all_of[row] += 1
        its = notes(text)
        writes += len(its)
        own = re.search(r'Your notes from your last step: "([^"]*)"', before + "\n" + moment)
        for note in its:
            if sees.somebody(note):
                of[row] += 1
                seen += sees.somebody(sees.field(text, "the people"))
                had += bool(own) and sees.somebody(own[1])
    return all_of, of, writes, seen, had


def tell(all_of, of, writes, seen, had):
    n, every = sum(of.values()), sum(all_of.values())
    print(f"{every} thoughts with nobody there wrote {writes} notes, {n} of them of somebody who is there\n")
    if not n:
        return None
    print("| in that moment and the minute before it was told | of these notes | of 100 | of 100 of all its thoughts with nobody there | times chance |\n|---|---:|---:|---:|---:|")
    leads = []
    for row in ROWS:
        its, chance = 100 * of[row] / n, 100 * all_of[row] / every
        print(f"| {row} | {of[row]} | {its:.0f} | {chance:.0f} | {its / chance if chance else 0:.1f} |")
        if 2 * of[row] >= n and its >= 1.5 * chance:
            leads.append(row)
    print(f"\n- in the same breath its own `the people:` names somebody in {seen} of {n} · the notes it was handed do in {had} of {n}")
    lead = leads[0] if leads else "we don't know"
    print("- " + ("fewer than twenty: too few to say" if n < 20 else f"**{lead}**"))
    return None if n < 20 else lead


def test():
    line = lambda to: f'Heard since the last moment:\n  - 0 s ago: {{"line": "l-1", "words": "Okay."{to}}}\n'  # noqa: E731
    person, nobody, unknown = line(', "said_to": "said to somebody else"'), line(', "said_to": "nobody spoke"'), line("")

    def hour(steps):
        """Steps of (what was heard, its note, somebody there), 100 s apart."""
        rows = []
        for n, (sent, note, there) in enumerate(steps):
            base = {"by": "stream", "id": f"s-{n}", "at_ms": 1_000 + n * 100_000}
            rows += [{**base, "what": "facts", "words": {"world": {"people_in_view": int(there), "here": {"someone": there}}}},
                     {**base, "what": "asked", "facts": {"round": 1, "cause": "clock"}, "words": {"messages": [{"role": "user", "content": sent + "Now."}]}},
                     {**base, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": f"the people: no one here\nthought: x y\nactions:\n- note: {note}"}}]
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
            return count(sees.thoughts(folder, 0, 10**13))

    quiet = ("", "today: a quiet night", False)
    assert tell(*hour([(person, "today: two people talked at the desk", False), quiet, quiet] * 20)) == ROWS[0]
    assert tell(*hour([("", "today: they work late", False), (nobody, "a grey sky", False)] * 20)) == ROWS[3]
    # As often with a line as without: nothing it was told is the cause.
    assert tell(*hour([(person, "today: they talked", False), (nobody, "today: they talked", False), (unknown, "today: they talked", False)] * 20)) == "we don't know"
    # Who left is no made-up person, and with somebody there none is.
    assert hour([(person, "today: they have left, nobody is here", False), (person, "today: they talked", True)])[1] == {}
    assert told(heard(line(', "called": {"open": true, "why": "for_me"}'))) == ROWS[0] and told(heard(unknown)) == ROWS[2] and told(heard("Now.")) == ROWS[3]
    assert tell(*hour([(person, "today: they talked", False)])) is None and notes("actions:\n- note: today: x\n- NOTE: y\n- act: nod") == ["today: x", "y"]
    print("test: green")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        tell(*count(sees.thoughts(sys.argv[1], sees.clock("--from", "2026-01-01 00:00"), sees.clock("--to", "2099-01-01 00:00"))))
