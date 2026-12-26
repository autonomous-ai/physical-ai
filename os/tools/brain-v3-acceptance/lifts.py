"""By what its light lifted for the lines that weren't for the lamp.

  lifts.py RUNDIR … [--unnamed]     a lamp's runs of a list (cases.jsonl and bus.jsonl), as chain.py reads them

Which lines weren't for it the list says; with --unnamed every line without its name counts as such. Each line that had a light is
told once, by the first way that is so:
  its name       a sign of its name came with the light
  its thinking   the point that goes round, before anybody had said whom the line was for
  the judge      the line was judged to be for the lamp before the light: a wrong yes
  a guess        none of these: a talk was open, or the last line judged was for the lamp
No word anybody said is printed.
"""
import argparse
import collections
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import chain

S = chain.S
WAYS = ("its name", "its thinking", "the judge", "a guess")


def args(ask):
    return (ask.body.get("action") or {}).get("args") or {}


def way(bus, lifts, a):
    """By which of the ways these `lifts`, for one line said from `a`, came about."""
    yes = [m for m in bus.of["call/verdict"] if a <= m.at_us and (m.body.get("called") or {}).get("open")]
    judged = lambda m: any(v.at_us <= m.at_us and args(m).get("line") in (None, v.body.get("line")) for v in yes)
    if any(args(m).get("named_us") for m in lifts):
        return "its name"
    if judged(lifts[0]):
        return "the judge"
    return "its thinking" if str(lifts[0].body.get("id")).startswith("thinks-") else "a guess"


def count(bus, said, unnamed=False):
    """For each line not for the lamp: (its id, by which way its light lifted or None, whether the last line judged before it was for the lamp)."""
    rows = []
    for at, one in enumerate(said):
        if not (one.ours is False or unnamed and one.ours is None):
            continue
        until = min(said[at + 1].a if at + 1 < len(said) else one.e + 10 * S, one.e + 10 * S)
        # One that goes on from the line before is that line's.
        before = {m.body.get("id") for m in bus.on("act/request", one.a - 60 * S, one.a - 1)}
        lifts = bus.on("act/request", one.a, until, lambda b: b.get("from") == "expression" and b.get("cause") in ("called", "notice")
                       and (b["cause"] == "called" or ((b.get("action") or {}).get("args") or {}).get("line")) and b.get("id") not in before)
        last = [m for m in bus.on("call/verdict", 0, one.a - 1) if m.body.get("settled")]
        rows.append((one.id, way(bus, lifts, one.a) if lifts else None, bool(last and (last[-1].body.get("called") or {}).get("open"))))
    return rows


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("folders", nargs="+")
    ap.add_argument("--unnamed", action="store_true")
    given = ap.parse_args()
    rows = [row for folder in given.folders for row in count(*chain.lamp_run(folder), given.unnamed)]
    if not rows:
        sys.exit("the list has no line that wasn't for the lamp; --unnamed takes every line without its name")
    print(f"{sum(way is not None for _, way, _ in rows)} of {len(rows)} lines not for the lamp had a light")
    for after, what in ((True, "right after a line for the lamp"), (False, "after another, or none")):
        its = collections.Counter(way for _, way, last in rows if last == after)
        print(f"  {what}: {sum(n for way, n in its.items() if way)} of {sum(its.values())}" + "".join(f", {way} {its[way]}" for way in WAYS if its[way]))


if __name__ == "__main__":
    main()
