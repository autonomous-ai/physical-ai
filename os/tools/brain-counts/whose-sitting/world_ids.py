#!/usr/bin/env python3
"""Compare visit.id, track and face.n in the same published world/state rows.

    world_ids.py --day 2026-12-29 --from 10:45 --to 11:30 FILE...
    world_ids.py --test

One World run, local times inclusive as in new_once.py. Accept bus.jsonl and
pai-bus record, plain or gzip. No names, IDs or words printed. Compare distinct
values without eviction. The first row counts every visit for the cross-check
with new_once. Use the complete rows to compare the three columns.

Changes are between consecutive World publications, not individual frames.
A face number newly in view may have appeared earlier. Count which visits
survive a change of face numbers without guessing a pairing. A number changing
does not prove a person's identity changed or a real visit ended.
"""
import argparse
import base64
import collections
import datetime
import gzip
import json
import sys
import tempfile
import zlib
from pathlib import Path

ZONE = datetime.timezone(datetime.timedelta(hours=7))
WORLD = "world/state"


def observations(files, start, stop):
    """Keep only the fields counted. Refuse restarts and inconsistent duplicates."""
    rows, boots = {}, set()
    for path in files:
        with open(path, "rb") as raw:
            packed = raw.read(2) == b"\x1f\x8b"
        with (gzip.open if packed else open)(path, "rt", encoding="utf-8") as stream:
            for text in stream:
                if not text.strip():
                    continue
                msg = json.loads(text)
                header = msg.get("header")
                if header is not None:
                    if header["topic"] != WORLD:
                        continue
                    at = header["at_unix_ms"]
                elif "t" in msg:
                    if msg["t"] != WORLD:
                        continue
                    at = msg["at"]
                elif any(k in msg for k in ("recording", "notice", "declaration")):
                    continue
                else:
                    raise ValueError
                if not start <= at <= stop:
                    continue
                if header is not None:
                    boots.add(header["boot"])
                    state = json.loads(base64.b64decode(msg["payload_b64"], validate=True))
                else:
                    state = msg["b"]
                seq = state.get("seq")
                if type(seq) is not int or seq < 1:
                    sys.exit("Need world/state with its sequence number. No count.")
                people = tuple(((p.get("visit") or {}).get("id"), p.get("track"),
                                (p.get("face") or {}).get("n"), p.get("facing") is True)
                               for p in state.get("people") or [])
                row = at, people
                if len(boots) > 1 or rows.setdefault(seq, row) != row:
                    sys.exit("More than one World run or conflicting rows. No count.")
    if not rows:
        sys.exit("No world/state in the window.")
    ordered = sorted(rows.items())
    if any(a[1][0] > b[1][0] for a, b in zip(ordered, ordered[1:])):
        sys.exit("World clock and sequence disagree. No count.")
    return [(seq, people) for seq, (_, people) in ordered]


def complete(person):
    visit, track, face, _ = person
    return bool(visit and track and face is not None)


def distinct(people):
    return (len(people), *(len({p[i] for p in people if p[i] is not None and p[i] != ""}) for i in range(3)))


def unique(people):
    return all(complete(p) for p in people) and all(n == len(people) for n in distinct(people)[1:])


def count(rows):
    all_people = [p for _, people in rows for p in people]
    full = [p for p in all_people if complete(p)]
    tables = {"all": distinct(all_people), "facing": distinct([p for p in all_people if p[3]]),
              "all three present": distinct(full),
              "all three, facing": distinct([p for p in full if p[3]])}
    changes, skipped = collections.Counter(), collections.Counter()
    retained, switched = set(), set()
    for (a, before), (b, now) in zip(rows, rows[1:]):
        if b != a + 1:
            skipped["sequence gap"] += 1
            continue
        if not unique(before) or not unique(now):
            skipped["missing or repeated ID"] += 1
            continue
        old = {p[2]: p[0] for p in before}
        new = {p[2]: p[0] for p in now}
        for face in old.keys() & new.keys():
            retained.add(face)
            if old[face] != new[face]:
                switched.add(face)
        lost, gained = old.keys() - new.keys(), new.keys() - old.keys()
        if not lost or not gained:
            continue
        kind = "one out, one in" if len(lost) == len(gained) == 1 else "several out or in"
        carried = {old[f] for f in lost} & {new[f] for f in gained}
        changes[kind, "steps"] += 1
        changes[kind, "out"] += len(lost)
        changes[kind, "in"] += len(gained)
        changes[kind, "carried"] += len(carried)
    return tables, changes, skipped, len(retained), len(switched)


def show(rows):
    tables, changes, skipped, retained, switched = count(rows)
    print(len(rows), "World states. Distinct IDs across the window.")
    print("| people counted | observations | visits | tracks | face numbers |")
    print("|---|---:|---:|---:|---:|")
    for label, totals in tables.items():
        print("|", label, "|", " | ".join(map(str, totals)), "|")
    print("\n| changed face numbers | steps | out | in | visits carried from out to in |")
    print("|---|---:|---:|---:|---:|")
    for label in ("one out, one in", "several out or in"):
        print("|", label, "|", " | ".join(str(changes[label, k]) for k in ("steps", "out", "in", "carried")), "|")
    print(f"Among {retained} distinct face numbers seen in consecutive states, {switched} changed visit while still in view.")
    print("Adjacent steps excluded for sequence gaps:", skipped["sequence gap"],
          "and for missing or repeated IDs:", skipped["missing or repeated ID"])


def test():
    people = [(str(i), str(i), i, True) for i in range(49)]
    tables, _, _, _, _ = count([(i, [p]) for i, p in enumerate(people * 2, 1)])
    assert tables["all three, facing"] == (98, 49, 49, 49)
    a, b, c, d = people[:4]
    turned = (*a[:2], 4, False)
    later = ("new", a[1], 4, True)
    rows = [(1, [a, b]), (2, [b, a]), (3, [turned, b]), (4, [later, b]),
            (5, [c, d]), (7, [a]), (8, [a, a]), (9, [(None, "t", None, True)])]
    tables, changes, skip, kept, switched = count(rows)
    assert tables["all"] == (14, 5, 5, 5)
    assert tables["all three present"] == (13, 5, 4, 5)
    assert (kept, switched) == (3, 1)
    assert changes["one out, one in", "steps"] == changes["one out, one in", "carried"] == 1
    assert changes["several out or in", "in"] == 2 and not changes["several out or in", "carried"]
    assert skip == {"sequence gap": 1, "missing or repeated ID": 2}
    test_input()
    print("World ID checks passed.")


def test_input():
    """The same window split across files, one duplicated state, a restart outside it."""
    def line(seq, at, native, boot):
        state = {"seq": seq, "people": [{"track": "t", "visit": {"id": "v"}, "face": {"n": 1}}]}
        if native:
            header = {"boot": boot, "at_unix_ms": at, "topic": WORLD}
            body = base64.b64encode(json.dumps(state).encode()).decode()
            return json.dumps({"header": header, "payload_b64": body})
        return json.dumps({"at": at, "t": WORLD, "b": state})

    with tempfile.TemporaryDirectory() as folder:
        a, b = Path(folder) / "a", Path(folder) / "b"
        for native in (False, True):
            first = line(1, 1000, native, "a")
            second = line(2, 2000, native, "a")
            a.write_text(line(2, 999, native, "before") + "\n" + first + "\n")
            b.write_bytes(gzip.compress((first + "\n" + second + "\n").encode()))
            rows = observations([b, a], 1000, 2000)
            assert len(rows) == 2 and count(rows)[0]["all"] == (2, 1, 1, 1)
            b.write_text(line(3 if native else 1, 2000, native, "another"))
            try:
                observations([a, b], 1000, 2000)
            except SystemExit:
                pass
            else:
                raise AssertionError("mixed runs accepted")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--day", type=datetime.date.fromisoformat, required=True)
    parser.add_argument("--from", dest="start", required=True, type=datetime.time.fromisoformat)
    parser.add_argument("--to", required=True, type=datetime.time.fromisoformat)
    parser.add_argument("files", nargs="+")
    args = parser.parse_args()
    start, stop = [datetime.datetime.combine(args.day, t, ZONE).timestamp() * 1000 for t in (args.start, args.to)]
    if start >= stop:
        parser.error("Need increasing local times on one day.")
    try:
        rows = observations(args.files, start, stop)
    except (OSError, EOFError, zlib.error, ValueError, KeyError, TypeError, AttributeError):
        sys.exit("Incomplete or invalid recording. No count.")
    show(rows)


if __name__ == "__main__":
    main()
