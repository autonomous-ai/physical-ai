#!/usr/bin/env python3
"""Did a program stand still? The longest time each one said nothing at all, over whole recordings.

    silent.py [--from 09:00] [--to 18:00] RECORDING…     (.jsonl or .jsonl.gz, one after another)

A program that hangs is still there: nobody starts it again, and only its silence shows it. Most say something at least
once a second. Beside it: the rows a recording never got, by the writers' own numbers.
Reads the first part of each row alone. Prints names of programs and topics, numbers and clocks.
"""
import argparse
import gzip
import re
import sys
import time
from collections import Counter, defaultdict

HOURS = 7 * 3600  # Hanoi
# The day's recording of 28 Dec, and the bus's own `record-all`.
SHORT = re.compile(r'^\{"t": ?"([^"]+)", ?"at": ?(\d+), ?"by": ?"([^"]*)", ?"boot": ?"([^"]*)", ?"seq": ?(\d+)')
OWN = re.compile(r'"header":\{"topic":"([^"]+)".*?"source":"([^"]*)","boot":"([^"]*)","seq":(\d+),"at_us":\d+,"at_unix_ms":(\d+)')
HEAD = 900


def row(line):
    """`(topic, at_ms, program, run, number)` of a message, none of anything else."""
    if m := SHORT.match(line[:HEAD]):
        return m[1], int(m[2]), m[3], m[4], int(m[5])
    if m := OWN.search(line[:HEAD]):
        return m[1], int(m[5]), m[2], m[3], int(m[4])
    return None


def lines(paths):
    for path in paths:
        with (gzip.open if path.endswith(".gz") else open)(path, "rt", encoding="utf-8", errors="replace") as rows:
            yield from rows


def clock(ms):
    return time.strftime("%H:%M:%S", time.gmtime(ms / 1000 + HOURS))


def seconds(said):
    h, m, *s = (int(part) for part in said.split(":"))
    return h * 3600 + m * 60 + (s[0] if s else 0)


def look(rows, frm=0, to=86_400, hole_ms=1_500):
    """`(first, last, holes, silences, count, lost)`: a silence in which the whole recording was silent is the recording's."""
    said, numbers, count, lost, silences, holes = {}, {}, Counter(), Counter(), defaultdict(list), []
    first = newest = None
    for one in rows:
        if one is None:
            continue
        topic, at, program, run, number = one
        if not frm <= (at / 1000 + HOURS) % 86_400 < to:
            continue
        first = at if first is None else first
        if newest is not None and at - newest > hole_ms:
            holes.append((newest, at))
        newest = at if newest is None else max(newest, at)
        count[program] += 1
        before = said.get(program)
        if before is not None and at > before:
            silences[program].append((at - before, before))
        said[program] = at if before is None else max(before, at)
        was = numbers.get((topic, run))
        if was is not None and number > was + 1:
            lost[topic] += number - was - 1
        numbers[topic, run] = number if was is None else max(was, number)
    for program, at in said.items():
        if newest - at > 0:
            silences[program].append((newest - at, at))
    whole = lambda start, long: any(start < b and start + long > a for a, b in holes)
    kept = {p: sorted((s for s in all_ if not whole(s[1], s[0])), reverse=True) for p, all_ in silences.items()}
    return first, newest, holes, kept, count, lost


def show(found, out=print):
    first, last, holes, silences, count, lost = found
    if first is None:
        return out("No message in it.")
    hours = (last - first) / 3.6e6
    out(f"{hours:.1f} h, {sum(count.values())} messages, {len(holes)} holes in the recording itself")
    # One that speaks only when it does something can be silent for hours and be well.
    steady = {p for p in count if hours and count[p] >= hours * 1_800}
    out(f"{'program':<16}{'messages':>10}   the longest it said nothing, s @ clock")
    for program in sorted(steady, key=lambda p: -(silences.get(p) or [(0, 0)])[0][0]):
        top = ", ".join(f"{ms / 1000:.1f} @ {clock(at)}" for ms, at in silences.get(program, [])[:3])
        out(f"{program:<16}{count[program]:>10}   {top}")
    out("speak only now and then, not judged: " + (", ".join(sorted(set(count) - steady)) or "none"))
    out("never got: " + (", ".join(f"{t} {n}" for t, n in lost.most_common(8)) or "nothing"))


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--from", dest="frm", default="00:00")
    ask.add_argument("--to", default="24:00")
    ask.add_argument("recording", nargs="+")
    said = ask.parse_args()
    show(look((row(line) for line in lines(said.recording)), seconds(said.frm), seconds(said.to)))


if __name__ == "__main__":
    sys.exit(main())
