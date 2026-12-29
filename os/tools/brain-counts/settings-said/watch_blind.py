#!/usr/bin/env python3
"""While the lamp keeps watch over a desk it counts nobody as long as its blue mark doesn't show on its ring. How much of a watch is that, and what covers the mark?

    watch_blind.py --try
    watch_blind.py FILE.jsonl[.gz] […]      # `skills/events` of any list or day; no model, no word anybody said

In `settings24` on 29 December it was asked "are you watching my things now?" and said that without its mark it counts nobody. `guard-mode` tells each change on `skills/events`: on, "its mark shows", "its mark is
not shown (outranked by …)", off. A `cases.jsonl` is read too. `light/show`, `light/reached` and `light/outranked` say what the ring did meanwhile. `--day` says of a whole day how much of it a light of each name had the ring: `light` is its own idea,
`skill:guard-mode` the mark. No bar: it is only shown, for the owners of the skill and the light."""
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


def ring(topic, body):
    """What the ring says of who has it, in short: colours, levels, names and ranks alone."""
    if topic == "light/show":
        its = body.get("request")
        if not its:
            return "SHOWS the person's own light"
        claim = its.get("claim") or {}
        return f"SHOWS {claim.get('source')} ({claim.get('priority')}) {(its.get('light') or {}).get('colour')} {(its.get('light') or {}).get('level')}"
    if topic == "light/reached":
        return f"drew {body.get('source')}"
    if topic == "light/outranked":
        return f"{body.get('source')} is under {body.get('by')}"
    return None


def over_the_day(paths):
    """Of all the time in the record: who had the ring, by its name."""
    has, last, had = collections.Counter(), None, None
    for ms, topic, body in sorted(lines_of(paths), key=lambda one: one[0]):
        if topic != "light/show":
            continue
        # It is said once a second and holds 3 s: a longer hole is nobody's time.
        if last is not None:
            has[had if ms - last <= 3_000 else "(a hole in the record)"] += ms - last
        last, had = ms, ((body.get("request") or {}).get("claim") or {}).get("source") or "the person's own light"
    whole = sum(has.values())
    if not whole:
        raise SystemExit("light/show isn't in the record.")
    print(f"{whole / 60_000:.0f} min: " + " · ".join(f"{name} {100 * ms / whole:.1f} of 100" for name, ms in has.most_common()))
    return has


def count(paths):
    seen, rows, signs = set(), [], []
    for ms, topic, body in sorted(lines_of(paths), key=lambda one: one[0]):
        if (sign := ring(topic, body)) and (not signs or signs[-1][1] != sign):
            signs.append((ms, sign))
        if topic == "skills/events" and body.get("skill") == "guard-mode" and (ms, str(body.get("why"))) not in seen:
            seen.add((ms, str(body.get("why"))))
            rows.append((ms, str(body.get("why"))))
    if not rows:
        raise SystemExit("No word of guard-mode on skills/events: nothing is counted.")
    print("The ring meanwhile, each change once:")
    for ms, sign in signs:
        if rows[0][0] - 2_000 <= ms <= rows[-1][0]:
            print(f"{(ms - rows[0][0]) / 1000:8.1f} s      {sign}")
    print("The watch:" if signs else "Nothing: light/show, light/reached and light/outranked aren't in the record.")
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
    show = lambda ms, source: json.dumps({"t": "light/show", "at": ms, "b": {"request": {"claim": {"source": source, "priority": "skill"}, "light": {"colour": "blue", "level": 1}}} if source else {}}) + "\n"
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file:
        file.write("".join(show(1_000 * n, "light" if n < 3 else None) for n in range(10)) + show(60_000, None))
        file.flush()
        assert over_the_day([file.name]) == {"light": 3_000, "the person's own light": 6_000, "(a hole in the record)": 51_000}
    assert ring("light/show", json.loads(show(1, "skill:guard-mode"))["b"]) == "SHOWS skill:guard-mode (skill) blue 1"
    print("ok")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--try", dest="tries", action="store_true")
    parser.add_argument("--day", action="store_true", help="who had the ring over all the time in the record, watch or none")
    parser.add_argument("files", nargs="*")
    args = parser.parse_args()
    if not args.tries and not args.files:
        parser.error("which record?")
    try_out() if args.tries else over_the_day(args.files) if args.day else count(args.files)
