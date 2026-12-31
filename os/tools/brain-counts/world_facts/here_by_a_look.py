#!/usr/bin/env python3
"""Somebody is here by the lamp's own look alone (`here.looked_us`, contract 0.580). How often does that happen, does a face, a voice or a hand bear it out later, and how often did it greet nobody?

    here_by_a_look.py --day YYYY-MM-DD --from HH:MM --to HH:MM [--nobody-there] BUS...      `world/state` and `voice/saying` of that stretch, plain, .gz or .xz
    here_by_a_look.py --empty STRETCHES.json BUS...      only what began in the stretches that `empty_stretches.py` found; nobody was there, so bar 0
    here_by_a_look.py --test

A stay counts here from the first `world/state` with `here.someone` and `here.looked_us` to the end of `someone`. **Borne out:** `looked_us` goes while `someone` stays: a face near, words to the lamp or a hand on it have told of them.
**Never borne out** is no proof that nobody was there: who sits with an arm in the picture and is silent looks just the same. `--nobody-there` is for a stretch known to be empty, by somebody who knows it: there each one is wrong, bar 0.
Of each stay: how long, how old the picture was as the world first said it, whether the lamp spoke in it before it was borne out. Clock times are numbered and not told: prints are public. No words, no ids.
"""
import argparse, base64, datetime, json, sys

import a_loudspeakers_line as bus
from looked_there import ICT, middle

APART = 5_000_000  # us: `world/state` is said each second; a longer hole ends a stay without a word of how


def stays(rows):
    """[began, ended or None where the record stops, borne out at or None, the picture's age as it began, times it spoke before it was borne out], in us."""
    out, now, last = [], None, None
    for at, topic, body in rows:
        if topic == "voice/saying":
            if now and now[2] is None:
                now[4].append(at)
            continue
        here = body.get("here") or {}
        if now and at - last > APART:
            now = None
        last = at
        by_look = bool(here.get("someone")) and here.get("looked_us") is not None
        if now is None:
            if by_look:
                now = [at, None, None, at - here["looked_us"], []]
                out.append(now)
        elif not here.get("someone"):
            now[1], now = at, None
        elif not by_look and now[2] is None:
            now[2] = at
    return out


def show(found, hours, empty):
    borne = [one for one in found if one[2] is not None]
    alone = [one for one in found if one[2] is None]
    seconds = lambda values: f"{middle(values) / 1e6:.0f} · {max(values) / 1e6:.0f}" if values else "–"
    out = ["| here by a look alone | |", "|---|---:|", f"| stays that began so | {len(found)}, {len(found) / hours:.1f} an hour |", f"| **borne out later by a face, a voice or a hand** | **{len(borne)}** |",
           f"| after, s, the middle · the longest | {seconds([one[2] - one[0] for one in borne])} |", f"| never borne out | {len(alone)} |",
           f"| how long those were, s, the middle · the longest | {seconds([one[1] - one[0] for one in alone if one[1]])} |",
           f"| **it spoke in one that no sense had borne out yet** | **{sum(bool(one[4]) for one in found)}**, of them never borne out {sum(bool(one[4]) for one in alone)} |",
           f"| how old the picture was as the world had them, s, the middle · the oldest | {seconds([one[3] for one in found])} |"]
    if empty:
        out += ["", f"**Nobody was there, so 0 wanted: {'held' if not found else 'MISSED'}**"]
    return "\n".join(out)


def read(paths, start=None, end=None):
    host = {}

    def rows():
        for path in paths:
            with_time = bus.rows(path, ("world/state", "voice/saying"))
            yield from with_time
    # `at_us` is the lamp's own clock: how far the wall's is from it stands in each header, and the first will do.
    for path in paths:
        with (bus.lzma.open if path.endswith(".xz") else bus.gzip.open if path.endswith(".gz") else open)(path, "rt", errors="replace") as lines:
            for line in lines:
                try:
                    head = json.loads(line).get("header") or {}
                except ValueError:
                    continue
                if head.get("at_us") and head.get("at_unix_ms"):
                    host["off"] = head["at_unix_ms"] * 1000 - head["at_us"]
                    break
    if not host:
        sys.exit("NOTHING READ: no header with a time")
    off = host["off"]
    return sorted((row for row in rows() if start is None or start <= row[0] + off <= end), key=lambda row: row[0]), off


def within(found, stretches, off):
    """Those that began in one of the stretches, which are by the wall's clock, in ms."""
    return [one for one in found if any(began <= (one[0] + off) / 1000 <= until for began, until in stretches)]


def test():
    S = 1_000_000
    world = lambda s, someone, looked=None: (s * S, "world/state", {"here": {"someone": someone, **({"looked_us": looked * S} if looked else {})}})
    spoke = lambda s: (s * S, "voice/saying", {})
    rows = [world(s, False) for s in range(1, 10)] + [world(s, True, 8) for s in range(10, 20)] + [spoke(15)] + [world(s, True) for s in range(20, 60)] + [spoke(30)]
    rows += [world(s, False) for s in range(60, 100)] + [world(s, True, s - 1) for s in range(100, 140)] + [world(s, False) for s in range(140, 150)] + [world(s, True) for s in range(150, 160)]
    found = stays(sorted(rows, key=lambda row: row[0]))
    assert [(one[0] // S, one[1] and one[1] // S, one[2] and one[2] // S, one[3] // S, len(one[4])) for one in found] == [(10, 60, 20, 2, 1), (100, 140, None, 1, 0)], found
    told = show(found, 2, False)
    for row in ("| stays that began so | 2, 1.0 an hour |", "by a face, a voice or a hand** | **1** |", "| after, s, the middle · the longest | 10 · 10 |", "| never borne out | 1 |", "| how long those were, s, the middle · the longest | 40 · 40 |",
                "borne out yet** | **1**, of them never borne out 0 |", "s, the middle · the oldest | 2 · 2 |"):
        assert row in told, (row, told)
    assert show(found, 1, True).endswith("MISSED**") and show([], 1, True).endswith("held**")
    # They began at 10 s and at 100 s.
    assert [len(within(found, [stretch], off)) for stretch, off in (([5_000, 200_000], 0), ([70_000, 140_000], 0), ([70_000, 140_000], 50 * S), ([0, 9_000], 0))] == [2, 1, 0, 0]
    # A hole in the record: how it ended isn't known, and what comes after it is another.
    assert [one[1] for one in stays([world(1, True, 1), world(20, True, 19), world(21, False)])] == [None, 21 * S]
    print("ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("files", nargs="*")
    for name in ("--day", "--from", "--to"):
        parser.add_argument(name, dest=name.strip("-") + "_")
    parser.add_argument("--nobody-there", action="store_true")
    parser.add_argument("--empty", metavar="STRETCHES.json")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    if args.empty and args.files:
        with open(args.empty) as file:
            stretches = json.load(file)
        if not stretches:
            sys.exit("no stretch with nobody there, so nothing to judge")
        rows, off = read(args.files)
        heard = sum(any(began <= (at + off) / 1000 <= until for began, until in stretches) for at, topic, _ in rows if topic == "world/state")
        if not heard:
            sys.exit("NOTHING READ: no world/state in those stretches")
        return print(show(within(stays(rows), stretches, off), sum(until - began for began, until in stretches) / 3_600_000, True))
    if not (args.files and args.day_ and args.from_ and args.to_):
        parser.error("FILE, --day, --from and --to, please")
    start, end = (int(datetime.datetime.strptime(f"{args.day_} {text}", "%Y-%m-%d %H:%M").replace(tzinfo=ICT).timestamp() * 1_000_000) for text in (args.from_, args.to_))
    if end <= start:
        end += 86_400_000_000  # past midnight
    rows, _ = read(args.files, start, end)
    if not any(topic == "world/state" for _, topic, _ in rows):
        sys.exit("NOTHING READ: no world/state in that stretch")
    print(show(stays(rows), (end - start) / 3_600_000_000, args.nobody_there))


if __name__ == "__main__":
    main()
