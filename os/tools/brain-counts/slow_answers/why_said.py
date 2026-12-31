#!/usr/bin/env python3
"""Why `world/state` is said before its second is over: what differs from the word before it.

    python3 -B why_said.py [--one-in N] RUN...      a RUN is a folder of a record; --one-in: of every N minutes one is read, whole (10)
    python3 -B why_said.py --test

It prints names of fields and counts, and of `signals.now.silent` the topics: nothing of what the world says. "clocks" are the fields that only tell when, or how long ago: they differ each time and are no reason."""
import argparse
import base64
import collections
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from board_load import rows

CLOCKS = {"seq", "stamp", "at_ms", "watching_s", "window_left_ms", "lamp_last_spoke_ms_ago"}


def is_clock(path):
    last = path.rsplit(".", 1)[-1]
    return last in CLOCKS or last.endswith(("at_us", "_ago", "since_us", "looked_us", "_ms_ago"))


def paths(a, b, at=""):
    if a == b:
        return
    if isinstance(a, dict) and isinstance(b, dict) and at.count(".") < 5:
        for key in sorted(set(a) | set(b)):
            yield from paths(a.get(key), b.get(key), f"{at}.{key}")
    else:
        yield at[1:]


def why(said):
    """`said`: (ms, the world) in order. Of how many said before their second each field differed, and of how many it alone did, but for clocks."""
    got = {"said": 0, "early": 0, "differs": collections.Counter(), "alone": collections.Counter(), "clocks": collections.Counter(), "silent": collections.Counter()}
    last = None
    for at, now in said:
        if last and 0 <= at - last[0] < 5000:
            got["said"] += 1
            if at - last[0] < 990:
                got["early"] += 1
                differs = set(paths(last[1], now))
                real = {path for path in differs if not is_clock(path)}
                got["differs"].update(real)
                if len(real) == 1:
                    got["alone"].update(real)
                if not real:
                    got["clocks"][" + ".join(sorted(path for path in differs if path.startswith("signals"))) or "none of the signals"] += 1
                silent = [set(((one.get("signals") or {}).get("now") or {}).get("silent") or ()) for one in (last[1], now)]
                got["silent"].update(silent[0] ^ silent[1])
        last = (at, now)
    return got


def shown(got, most=16):
    print(f"  {got['said']:,} said, {got['early']:,} of them before their second")
    of = got["early"] or 1
    print(f"  only clocks differ: {sum(got['clocks'].values()):,} ({sum(got['clocks'].values()) / of:.0%})")
    for path, n in got["clocks"].most_common(6):
        print(f"      {n:7,}  {path[:200]}")
    print("  differs · alone")
    for path, n in got["differs"].most_common(most):
        print(f"      {n:7,} {n / of:4.0%} · {got['alone'][path]:7,}  {path}")
    for topic, n in got["silent"].most_common(12):
        print(f"      {n:7,}  comes into `silent` or goes: {topic}")


def read(run, one_in):
    for at, body in rows(run, "world/state"):
        if at // 60_000 % one_in == 0:
            yield at, json.loads(base64.b64decode(body))


def test():
    def world(n, look, share, silent=()):
        return {"seq": n, "signals": {"faces": {"at_us": look, "faces": []}, "now": {"silent": list(silent)}}, "self": {"posture": {"share": share}}}

    said = [(0, world(1, 1, 0.1)), (200, world(2, 2, 0.1)), (400, world(3, 2, 0.2)), (600, world(4, 3, 0.3, ["a/b"])), (1700, world(5, 3, 0.4)), (99_000, world(6, 4, 0.5))]
    got = why(said)
    assert (got["said"], got["early"]) == (4, 3), got  # the second over isn't early, and a hole isn't counted
    assert got["clocks"] == {"signals.faces.at_us": 1} and got["alone"] == {"self.posture.share": 1}, got
    assert got["differs"] == {"self.posture.share": 2, "signals.now.silent": 1} and got["silent"] == {"a/b": 1}, got
    print("why_said: every test is as it should be")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--one-in", type=int, default=10)
    parser.add_argument("--test", action="store_true")
    parser.add_argument("runs", nargs="*")
    asked = parser.parse_args()
    if asked.test:
        sys.exit(test())
    for run in asked.runs:
        print(os.path.basename(os.path.normpath(run)))
        shown(why(read(run, asked.one_in)))
