#!/usr/bin/env python3
"""How often the lamp said that it can't make out sounds, while its gate said all along that its senses are open.

    ears_open.py [--from HH:MM --to HH:MM] BUS

BUS is a day's record (`bus.jsonl` or `.jsonl.gz`), each row `<arrival in ms> {header}{body}`. Read are `world/state`, for
`signals.listening`, and `gate/senses`. World says it at each turn of its own, about once a second, so a pause is counted, and
only as long as that is known. Prints counts, no words. Asks no model and writes nothing."""
import argparse, bisect, collections, gzip, json, time

BEFORE_MS, AFTER_MS = 3000, 1000  # the gate's words around a turn: six before it and two after

def rows(path, topics):
    """(arrival in ms, topic, body) of each row of these topics."""
    read, marks = json.JSONDecoder(), [f'"{topic}"' for topic in topics]
    with (gzip.open if path.endswith(".gz") else open)(path, "rt", errors="replace") as lines:
        for line in lines:
            if not any(mark in line[:900] for mark in marks):
                continue
            at, _, rest = line.partition(" ")
            try:
                rest = rest.lstrip()
                header, end = read.raw_decode(rest)
                if header.get("topic") in topics:
                    yield int(at), header["topic"], read.raw_decode(rest[end:].lstrip())[0]
            except (ValueError, AttributeError):
                continue

def count(told):
    """The hours seen, and for each reason: how often it began, how often with the gate open all the while, how long it was told."""
    gate, turns, was, first, last = [], [], None, None, None
    for at, topic, body in told:
        first, last = at if first is None else first, at
        if topic == "gate/senses":
            gate.append((at, body.get("open") is True))
            continue
        listening = (body.get("signals") or {}).get("listening")
        now = "nobody says" if listening is None else listening.get("cannot") or "it can"
        if now != was:
            turns.append((at, now))
            was = now
    clocks, out = [at for at, _ in gate], collections.defaultdict(lambda: [0, 0, 0])
    for (at, why), (over, _) in zip(turns, turns[1:] + [(last, None)]):
        if why == "it can":
            continue
        near = gate[bisect.bisect_left(clocks, at - BEFORE_MS):bisect.bisect_right(clocks, at + AFTER_MS)]
        one = out[why]
        one[0] += 1
        one[1] += bool(near) and all(open_ for _, open_ in near)
        one[2] += over - at
    return ((last - first) / 3_600_000 if first is not None else 0), out

def main():
    parse = argparse.ArgumentParser()
    parse.add_argument("--from", dest="since"), parse.add_argument("--to"), parse.add_argument("bus")
    args = parse.parse_args()
    clock = lambda at: time.strftime("%H:%M", time.localtime(at / 1000))
    told = (row for row in rows(args.bus, ("world/state", "gate/senses"))
            if (not args.since or clock(row[0]) >= args.since) and (not args.to or clock(row[0]) < args.to))
    hours, out = count(told)
    print(f"{hours:.1f} hours")
    for why, (times, open_, ms) in sorted(out.items(), key=lambda one: -one[1][0]):
        print(f"{why:12} {times:5} times, {times / hours if hours else 0:5.1f} an hour, {open_:5} with the gate open all the while, {ms / 60000:5.1f} min told")
    if not out:
        print("it could make out sounds all the while")

if __name__ == "__main__":
    main()
