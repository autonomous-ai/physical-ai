#!/usr/bin/env python3
"""While the lamp keeps watch over a desk it counts nobody as long as its blue mark doesn't show on its ring. How much of a watch is that, and what covers the mark?

    watch_blind.py --try
    watch_blind.py FILE.jsonl[.gz] […]      # `skills/events` of any list or day; no model, no word anybody said

In `settings24` on 29 December it was asked "are you watching my things now?" and said that without its mark it counts nobody. `guard-mode` tells each change on `skills/events`: on, "its mark shows", "its mark is
not shown (outranked by …)", off. A `cases.jsonl` is read too. No bar: it is only shown, for the skill's owners."""
import argparse
import collections
import re
import tempfile

import stands


def lines_of(paths):
    """`(ms, topic, body)`, from cases with their events as well as from a sorted record."""
    import gzip
    import json
    for path in paths:
        with (gzip.open(path, "rt") if str(path).endswith(".gz") else open(path)) as lines:
            first = json.loads(next((line for line in lines if line.strip()), "{}"))
        if "events" not in first:
            yield from stands.rows_of([path])
            continue
        with (gzip.open(path, "rt") if str(path).endswith(".gz") else open(path)) as lines:
            for case in (json.loads(line) for line in lines if line.strip()):
                yield from ((one["at"], one["t"], one["b"]) for one in case.get("events") or [] if isinstance(one.get("b"), dict))


def count(paths):
    seen, rows = set(), []
    for ms, topic, body in sorted(lines_of(paths), key=lambda one: one[0]):
        if topic == "skills/events" and body.get("skill") == "guard-mode" and (ms, str(body.get("why"))) not in seen:
            seen.add((ms, str(body.get("why"))))
            rows.append((ms, str(body.get("why"))))
    if not rows:
        raise SystemExit("No word of guard-mode on skills/events: nothing is counted.")
    began = shows = last = None
    kept, blind, by = 0, 0, collections.Counter()
    for ms, why in rows:
        if began is not None:
            kept += ms - last
            blind += 0 if shows else ms - last
        last = ms
        if re.match(r"on\b", why):
            began, shows = ms, False if began is None else shows
        elif why.startswith("its mark shows"):
            shows = True
        elif why.startswith("its mark is not shown"):
            shows = False
            by[(re.search(r"\((.*?)\)", why) or [why, "?"])[1]] += 1
        elif re.match(r"(off|ended)\b", why):
            began = None
        print(f"{(ms - rows[0][0]) / 1000:8.1f} s  {why[:110]}")
    print(f"\non for {kept / 1000:.0f} s, its mark not shown for {blind / 1000:.0f} s of them" + (f", {100 * blind / kept:.0f} of 100" if kept else ""))
    print("covered: " + (", ".join(f"{why} {many}" for why, many in by.most_common()) or "never"))
    return kept, blind, dict(by)


def try_out():
    import json
    line = lambda ms, why: json.dumps({"t": "skills/events", "at": ms, "b": {"skill": "guard-mode", "stage": "done", "why": why}}) + "\n"
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file:
        file.write(line(1_000, "on, asked at the lamp") + line(3_000, "its mark shows: counting visits") + line(13_000, "its mark is not shown (outranked by light): no visit counted until it is")
                   + line(18_000, "its mark shows: counting visits") + line(21_000, "off, as asked") + line(90_000, "the desk is empty: keeping watch"))
        file.flush()
        assert count([file.name]) == (20_000, 7_000, {"outranked by light": 1})
    print("ok")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--try", dest="tries", action="store_true")
    parser.add_argument("files", nargs="*")
    args = parser.parse_args()
    if not args.tries and not args.files:
        parser.error("which record?")
    try_out() if args.tries else count(args.files)
