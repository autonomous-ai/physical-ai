#!/usr/bin/env python3
"""A question whether a skill fits thinks aloud before it says one name: 5 s in the middle and 42 at the longest, and that is 39 of 100 of all the time a busy lamp has our Qwen (the PM, 8250098997 on #13331, 31 December). Do those that name a skill
need the long thinking, or only those that end with "none"? So: given up at which second would no skill have been lost, and how much of the time would that spare?
No model is asked, no word is printed but the names of skills, nothing is written.

    python3 -B how_long_it_thinks.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM [--bound S]       RECORD: the folder with `day.*.jsonl`
    python3 -B how_long_it_thinks.py --test

**The bound is found on one stretch and judged on another.** Without `--bound` the print names the longest a pick took there: that loses none there by the way it's made, and says nothing yet. With `--bound`, taken from that, another stretch is read.
**Bars, set on 31 December, 16:50, before any run,** for the second stretch: 0 of the picks took longer than the bound; and all that is given up there spares at least a tenth of the time. Under 20 picks there: no verdict.
**What it can't say:** how much of the time was our Qwen's own load. The record has no count of what was thought, only when the first letter of the answer came; a bound that is built would count what is thought, not seconds. *A pick asked for its kind in a second question
has both in its time, so it reads longer than it was: that makes the bound wider, never narrower.*"""
import argparse, datetime, json, pathlib, sys, tempfile  # noqa: E401

import a_skill_by_its_own as own
import why_a_skill_again as again
from with_me import ZONE, of, rows

FEW, SPARES = 20, 10


def took(folder, since, until):
    """{when asked: ms} of each whole question about the skills."""
    began, out = {}, {}
    for row in rows(folder):
        name = row.get("id")
        if row.get("what") == "asked" and of(row, "facts", "cause") == "skills" and since <= row["at_ms"] < until:
            began[name] = row["at_ms"]
        elif row.get("what") == "answered" and name in began:
            at, ms = began.pop(name), of(row, "facts", "took_ms")
            if of(row, "facts", "ended") == "whole":
                out[at] = ms if isinstance(ms, int) else row["at_ms"] - at
    return out


def at_most(times, share):
    return sorted(times)[min(len(times) - 1, int(share * len(times)))] / 1000


def show(each, hours, bound=None):
    """`each`: [(ms, the skill or None)]. Whether it held; none without a verdict."""
    picks, nones = [one for one in each if one[1]], [one for one in each if not one[1]]
    whole = sum(ms for ms, _ in each)
    print(f"{len(each)} whole questions in {60 * hours:.0f} min, {whole / 60_000:.0f} min of thinking and answering\n\n| | how many | the middle | nine in ten | the longest | of the time |\n|---|---:|---:|---:|---:|---:|")
    for name, some in (("names a skill", picks), ("\"none\"", nones)):
        if some:
            times = [ms for ms, _ in some]
            print(f"| {name} | {len(some)} | {at_most(times, 0.5):.1f} s | {at_most(times, 0.9):.1f} s | {max(times) / 1000:.1f} s | {100 * sum(times) / whole:.0f} % |")
    if not picks:
        return print("\nno pick, no verdict")
    longest = sorted(picks, reverse=True)[:5]
    print("\nthe longest picks: " + " · ".join(f"{name} {ms / 1000:.1f} s" for ms, name in longest))
    print("\n| given up at | picks lost | of the time spared |\n|---:|---:|---:|")
    spares = lambda s: 100 * sum(max(0, ms - 1000 * s) for ms, _ in each) / whole
    lost = lambda s: sum(ms > 1000 * s for ms, _ in picks)
    for s in sorted({5, 8, 10, 15, 20, 30} | {at for at in (bound, max(picks)[0] / 1000) if at}):
        print(f"| {s:.1f} s{' ← the bound' if s == bound else ' ← the longest pick here' if s == max(picks)[0] / 1000 else ''} | {lost(s)} | {spares(s):.0f} % |")
    if bound is None:
        return print(f"\nthe bound for another stretch: --bound {max(picks)[0] / 1000 + 0.05:.1f}")
    if len(picks) < FEW:
        return print(f"\n{len(picks)} picks: under {FEW}, no verdict")
    held = lost(bound) == 0 and spares(bound) >= SPARES
    print(f"\n{'HELD' if held else 'MISSED'}: {lost(bound)} of {len(picks)} picks lost, bar 0; {spares(bound):.0f} % spared, bar {SPARES}")
    return held


def read(folder, since, until):
    ms = took(folder, since, until)
    return [(ms[at], skill if how == again.PICK else None) for at, _, how, skill in own.asked(folder, since, until) if how != again.LET_GO and at in ms]


def test():
    day = []
    ask = "Your skills:\n- stand-up: a break\n- sip-of-water: a sip"
    for n, (answer, ended, ms) in enumerate([("none", "whole", 30_000), ("sip-of-water: now", "whole", 4_000), ("stand-up", "whole", 6_000), (None, "over_facts_changed", 9_000)]):
        day += [{"what": "asked", "id": f"r-{n}", "at_ms": n * 50_000, "facts": {"cause": "skills", "round": 1}, "words": {"messages": [{"role": "system", "content": ask}, {"role": "user", "content": "Now:\n"}]}},
                {"what": "answered", "id": f"r-{n}", "at_ms": n * 50_000 + ms, "facts": {"ended": ended, "took_ms": ms, "round": 1}, "words": {"text": answer}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        each = read(folder, 0, 10**9)
    assert each == [(30_000, None), (4_000, "sip-of-water"), (6_000, "stand-up")], each
    assert show(each, 1) is None and show(each, 1, 8) is None
    assert show(each * 10, 1, 8) is True and show(each * 10, 1, 5) is False and show(each * 10, 1, 29) is False
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--bound", type=float)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    at = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    each = read(given.record, at(given.begin), at(given.to))
    if not each:
        sys.exit("NOTHING READ: no question on skills in that time")
    show(each, (at(given.to) - at(given.begin)) / 3_600_000, given.bound)


if __name__ == "__main__":
    main()
