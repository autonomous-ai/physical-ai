#!/usr/bin/env python3
"""It's known that a line was said to the lamp. How long is that kept back, until it's also known whether the word behind "Hey" was its name written down wrong?

    name_waits.py --journal JOURNAL [--journal ...] [--from HH:MM] [--to HH:MM] [BUS...]        BUS: call/verdict, for how often the word was its name
    name_waits.py --test

`whom_and` in `for_me.rs`: a line that is for the lamp waits for `confirm_name` too. By reading (f9b484312e), that answer changes no yes and no no. It only has the word put right in what the talk is told
("Hey Liam, ..."), and tells `pai-thought` that it was called by name. And where the answer had been begun at a pause with the wrong word, it's thrown away for the right one, "called_otherwise".

From the journal of pai-mind and pai-call alone (short-unix). It prints counts and times, no word anybody said and no line's id.

Bars, set before any run, over all of a night's lists or a day:
 - worth a piece: the yes was kept back for 0.5 s or more in at least one in twenty of the lines for the lamp that were asked about, and in ten of them at least
 - under that it's left alone"""
import argparse
import gzip
import os
import re
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import slow

# As `bdf4432363` writes them, and the builds after it: with "Some(Lamp)" or "Lamp", and with the ask's end or without (the PM's print 3916).
STAMP = r"^(\d+\.\d+) .*?"
ASK = re.compile(STAMP + r"an ask: (whether a word is its name|who a line is for), told .*; headers at \d+ ms, begun at (\d+) ms(?:, (?:whole at|not whole)(?: (\d+) ms)?)?")
SAID_TO = re.compile(STAMP + r"pai-call: line (\S+) was said to: (?:Some\()?(\w+)\)? \(asked, (\d+) ms\)")
THROWN = re.compile(STAMP + r"pai-mind: line (\S+): the talk begun beside the question is thrown away: (\w+)")
NEAR_MS, LONG_MS = 150, 500


def read(names, begins, ends):
    asks, lines, thrown = {"whether a word is its name": [], "who a line is for": []}, [], set()
    for name in names:
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            for text in file:
                if found := ASK.search(text):
                    at = float(found[1]) * 1000
                    # Told once it was whole; its one word was there as it began.
                    asked = at - int(found[4] or found[3])
                    asks[found[2]].append((asked, asked + int(found[3])))
                elif found := SAID_TO.search(text):
                    at = float(found[1]) * 1000
                    if begins <= slow.clock(at)[:5] < ends:
                        lines.append({"line": found[2], "to": found[3], "asked": at - int(found[4]), "known": at})
                elif (found := THROWN.search(text)) and found[3] == "called_otherwise":
                    thrown.add(found[2])
    return asks, lines, thrown


def nearest(asks, asked):
    some = [one for one in asks if abs(one[0] - asked) <= NEAR_MS]
    return min(some, key=lambda one: abs(one[0] - asked), default=None)


def held(asks, lines):
    """Of each line for the lamp that was asked about: how long its yes stood there and waited for the name, 0 where nobody asked for that."""
    out = []
    for one in lines:
        whom, name = (nearest(asks[kind], one["asked"]) for kind in ("who a line is for", "whether a word is its name"))
        if one["to"] != "Lamp" or whom is None and name is None:
            continue
        # Called by the sound of its name already, nobody is asked to whom: it was the lamp's as this was asked (`by_sound`, run.rs).
        there = whom[1] if whom else one["asked"]
        waited = name is not None and name[1] > there and one["known"] >= name[1] - NEAR_MS
        out.append({**one, "named": name is not None, "by_sound": whom is None, "ms": round(one["known"] - there) if waited else 0})
    return out


def tell(some, thrown, confirmed):
    asked = [one for one in some if one["named"]]
    times = [one["ms"] for one in asked]
    out = [f"{len(some)} times a line was said to the lamp by the judge's word; beside {len(asked)} of them it was asked whether a word was its name"]
    if asked:
        out.append(f"its yes was kept back for that: {slow.middle(times)} ms in the middle, {slow.middle(times, 0.9)} nine in ten, {max(times)} the longest; {sum(ms >= LONG_MS for ms in times)} of them {LONG_MS} ms and more, {sum(ms >= 1_000 for ms in times)} a second and more")
        by_sound = [one["ms"] for one in asked if one["by_sound"]]
        out.append(f"of these its sound had called already, and nothing else was asked: {len(by_sound)}" + (f", kept back {slow.middle(by_sound)} ms in the middle" if by_sound else ""))
        out.append(f"an answer begun for the wrong word was thrown away behind it: {len({one['line'] for one in asked} & thrown)}")
        if confirmed is not None:
            out.append(f"the word was its name, by the verdict: {len({one['line'] for one in asked} & confirmed)} of {len({one['line'] for one in asked})} lines")
    late = sum(ms >= LONG_MS for ms in times)
    return [*out, "**worth a piece**" if late >= 10 and late * 20 >= len(some) else "**left alone, by the bar**"]


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--journal", action="append", required=True)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="*")
    args = asks.parse_args(argv)
    every, lines, thrown = read(args.journal, args.begins, args.ends)
    slow.WANTED = ("call/verdict",)
    confirmed = {body.get("line") for run in args.runs for _, _, body in slow.rows(run) if body.get("name_confirmed")} if args.runs else None
    print("\n".join(tell(held(every, lines), thrown, confirmed)))


def test():
    base = 1_798_000_000.0
    ask = lambda at, kind, begun, whole: f"{base + (at + whole) / 1000:.3f} lamp pai-mind[1]: pai-mind: an ask: {kind}, told 900 bytes, functions 0, lines 1; 300 tokens, 0 known from before, 1 in the answer; headers at {begun - 5} ms, begun at {begun} ms, whole at {whole} ms; by m (llm)"
    said = lambda at, line, to, ms: f"{base + (at + ms) / 1000:.3f} lamp pai-mind[1]: pai-call: line {line} was said to: Some({to}) (asked, {ms} ms)"
    rows = [ask(0, "who a line is for", 300, 310), ask(2, "whether a word is its name", 3_200, 3_210), said(0, "a", "Lamp", 3_205),
            # Known before the other: nothing was kept back. Then one nobody asked about, and one for somebody else, which doesn't wait.
            ask(10_000, "who a line is for", 400, 410), ask(10_001, "whether a word is its name", 250, 260), said(10_000, "b", "Lamp", 405),
            ask(20_000, "who a line is for", 300, 310), said(20_000, "c", "Lamp", 305),
            ask(30_000, "who a line is for", 300, 310), ask(30_001, "whether a word is its name", 900, 910), said(30_000, "d", "Person", 305),
            # Its sound had called: this alone is waited for.
            ask(40_000, "whether a word is its name", 700, 710), said(40_000, "e", "Lamp", 705),
            f"{base + 3.3:.3f} lamp pai-mind[1]: pai-mind: line a: the talk begun beside the question is thrown away: called_otherwise"]
    # The build of 29 Dec: no "Some", and an ask told as its one word was there.
    older = [re.sub(r"Some\((\w+)\)", r"\1", row) for row in rows]
    older = [re.sub(r"^(\S+)(.* begun at (\d+) ms), whole at (\d+) ms.*", lambda one: f"{float(one[1]) - (int(one[4]) - int(one[3])) / 1000:.3f}{one[2]}", row) for row in older]
    assert not any("Some(" in row or "whole at" in row for row in older)
    every = []
    for told in (rows, older):
        with tempfile.NamedTemporaryFile("w+", suffix=".txt") as file:
            file.write("\n".join(told))
            file.flush()
            asks, lines, thrown = read([file.name], "00:00", "24:00")
        every.append([(one["line"], one["named"], one["ms"]) for one in held(asks, lines)])
    assert every[0] == every[1], every
    some = held(asks, lines)
    assert [(one["line"], one["named"], one["ms"]) for one in some] == [("a", True, 2_905), ("b", True, 0), ("c", False, 0), ("e", True, 705)], some
    text = "\n".join(tell(some, thrown, {"a"}))
    assert "beside 3 of them" in text and "2 of them 500 ms" in text and "nothing else was asked: 1, kept back 705" in text and "thrown away behind it: 1" in text and "1 of 3 lines" in text and "left alone" in text, text
    assert "worth a piece" in tell([{"line": str(n), "named": True, "by_sound": False, "ms": 900} for n in range(10)] + [{"line": f"x{n}", "named": False, "by_sound": False, "ms": 0} for n in range(190)], set(), None)[-1]
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
