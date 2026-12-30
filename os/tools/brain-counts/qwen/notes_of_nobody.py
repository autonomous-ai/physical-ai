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
**By the newest line of the last minute** (Reviewer 5, 8197846723): by *any* line of it nearly every minute of that hour had one told as somebody's, 96 of 253, and chance stood at 66 of 100 (print 3527). And by the notes it writes for each hundred thoughts.
**Set before this run,** over twenty notes and more: a line told as if somebody were there is the cause if at least half of the notes lie behind one *and* it writes them there at least twice as often as elsewhere. *No line at all*, by the same: it makes them up.
None: we don't know. It can't tell a line wrongly somebody's from a real voice out of sight; the second lamp in that hour was one, mostly after 2:03, so each part apart.
"Others work and talk" is somebody, and who "went to sleep" isn't there (core-loop-m2, 8197807812: without the first word 17 of their 35 were missed)."""
import collections
import json
import pathlib
import re
import sys
import tempfile

import what_it_sees as sees
from what_it_sees import with_me

MINUTE = 60_000
OTHERS, ASLEEP = re.compile(r"(?<!\bno )\bothers?\b", re.I), re.compile(r"\b(?:went|gone|going) to (?:sleep|bed)\b", re.I)
THERE = ("said to somebody else", "said on the phone", "they spoke to themselves", "said to a pet", '"called": {"open": true', '"called":{"open":true')
NOBODYS = ("nobody spoke", "your own voice", "heard from a radio")
ROWS = ("as if somebody were there", "as nobody's", "nobody could tell, or no word on it", "no line at all")


def somebody(note):
    return (sees.somebody(note) or bool(OTHERS.search(note)) and not sees.NOBODY.search(note)) and not ASLEEP.search(note)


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
    all_of, of, lines, seen, had, writes, chain = collections.Counter(), collections.Counter(), collections.deque(), 0, 0, 0, collections.Counter()
    for at, _, moment, before, world, text, _ in found:
        lines.extend((at, line) for line in heard(moment))
        while lines and at - lines[0][0] > MINUTE:
            lines.popleft()
        if (world.get("people_in_view") or 0) > 0 or with_me.of(world, "here", "someone") is not False:
            continue
        row = told([lines[-1][1]] if lines else [])
        all_of[row] += 1
        its = notes(text)
        writes += len(its)
        own = re.search(r'Your notes from your last step: "([^"]*)"', before + "\n" + moment)
        # Does one bring the next (Reviewer 5)? By whether the note it was handed named somebody.
        handed = bool(own) and somebody(own[1])
        chain[handed, "of"] += 1
        wrote = any(map(somebody, its)) or somebody(sees.field(text, "my notes"))
        chain[handed, "wrote"] += wrote
        if not lines:
            chain[handed, "still", "of"] += 1
            chain[handed, "still", "wrote"] += wrote
        chain["first", row] += not handed and any(map(somebody, its))
        for note in its:
            if somebody(note):
                of[row] += 1
                seen += sees.somebody(sees.field(text, "the people"))
                had += bool(own) and somebody(own[1])
    return all_of, of, writes, seen, had, chain


def tell(all_of, of, writes, seen, had, chain):
    n, every = sum(of.values()), sum(all_of.values())
    print(f"{every} thoughts with nobody there wrote {writes} notes, {n} of them of somebody who is there\n")
    if not n:
        return None
    print("| the newest line of the last minute was told | of these notes | of 100 | thoughts with nobody there | such notes for a hundred thoughts | elsewhere |\n|---|---:|---:|---:|---:|---:|")
    leads = []
    for row in ROWS:
        rate = 100 * of[row] / all_of[row] if all_of[row] else 0.0
        other = 100 * (n - of[row]) / (every - all_of[row]) if every > all_of[row] else 0.0
        print(f"| {row} | {of[row]} | {100 * of[row] / n:.0f} | {all_of[row]} | {rate:.1f} | {other:.1f} |")
        if 2 * of[row] >= n and rate >= 2 * other:
            leads.append(row)
    print(f"\n- in the same breath its own `the people:` names somebody in {seen} of {n} · the notes it was handed do in {had} of {n}")
    for handed, name in ((True, "names somebody"), (False, "doesn't")):
        if chain[handed, "of"]:
            print(f"- handed a note that {name}: it writes one that does in {chain[handed, 'wrote']} of {chain[handed, 'of']}, {100 * chain[handed, 'wrote'] / chain[handed, 'of']:.0f} of 100; in a minute without any line in {chain[handed, 'still', 'wrote']} of {chain[handed, 'still', 'of']}")
    print("- those for the page, where the one it was handed named nobody, by the newest line: " + " · ".join(f"{row} {chain['first', row]}" for row in ROWS))
    lead = leads[0] if leads else "we don't know"
    print("- " + ("fewer than twenty: too few to say" if n < 20 else f"**{lead}**"))
    return None if n < 20 else lead


def test():
    line = lambda to: f'Heard since the last moment:\n  - 0 s ago: {{"line": "l-1", "words": "Okay."{to}}}\n'  # noqa: E731
    person, nobody, unknown = line(', "said_to": "said to somebody else"'), line(', "said_to": "nobody spoke"'), line("")

    def hour(steps, apart=100_000):
        """Steps of (what was heard, its note, somebody there)."""
        rows = []
        for n, (sent, note, there) in enumerate(steps):
            base = {"by": "stream", "id": f"s-{n}", "at_ms": 1_000 + n * apart}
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
    # Such a line in every minute, and the notes only right behind one (Reviewer 5): by the newest line it shows.
    often = []
    for n in range(300):
        often.append((person if n % 5 == 0 else nobody if n % 5 == 2 else "", "today: others talk at the desk" if n % 5 in (0, 1) and n % 3 == 0 else "today: a quiet night", False))
    assert tell(*hour(often, apart=8_000)) == ROWS[0]
    assert somebody("today: others work and talk") and not somebody("today: the others have left") and not somebody("today: no others about") and not somebody("today: they went to sleep")
    # One brings the next: handed one that names somebody it writes another, and else none.
    got = hour([('Your notes from your last step: "others talk"\n' if n % 4 else "", "today: others talk" if n % 4 else "today: a grey sky", False) for n in range(40)])
    assert (got[-1][True, "wrote"], got[-1][True, "still", "wrote"], got[-1][True, "of"], got[-1][False, "wrote"], got[-1][False, "still", "of"]) == (30, 30, 30, 0, 10), got[-1]
    assert told(heard(line(', "called": {"open": true, "why": "for_me"}'))) == ROWS[0] and told(heard(unknown)) == ROWS[2] and told(heard("Now.")) == ROWS[3]
    assert tell(*hour([(person, "today: they talked", False)])) is None and notes("actions:\n- note: today: x\n- NOTE: y\n- act: nod") == ["today: x", "y"]
    print("test: green")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        tell(*count(sees.thoughts(sys.argv[1], sees.clock("--from", "2026-01-01 00:00"), sees.clock("--to", "2099-01-01 00:00"))))
