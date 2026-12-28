#!/usr/bin/env python3
"""How often the lamp said that it can't make out sounds, while its gate said all along that its senses are open.

    ears_open.py [--from HH:MM --to HH:MM] BUS

BUS is a record (`bus.jsonl` or `.jsonl.gz`), each row `<arrival in ms> {header}{body}` or `{"t", "at", "b"}`. Read are `world/state`, for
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
            try:
                if line.startswith("{"):  # a list of an evening: {"t", "at", "b"} a line
                    row = json.loads(line)
                    if row.get("t") in topics:
                        yield int(row["at"]), row["t"], row["b"]
                    continue
                at, _, rest = line.partition(" ")
                rest = rest.lstrip()
                header, end = read.raw_decode(rest)
                if header.get("topic") in topics:
                    yield int(at), header["topic"], read.raw_decode(rest[end:].lstrip())[0]
            except (ValueError, AttributeError, KeyError, TypeError):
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
    parse.add_argument("--from", dest="since"), parse.add_argument("--to"), parse.add_argument("bus", nargs="+")
    args = parse.parse_args()
    clock = lambda at: time.strftime("%H:%M", time.localtime(at / 1000))
    whole, by_itself, states, gates = 0, 0, 0, 0
    for bus in args.bus:
        told = [row for row in rows(bus, ("world/state", "gate/senses"))
                if (not args.since or clock(row[0]) >= args.since) and (not args.to or clock(row[0]) < args.to)]
        world, gate = (sum(topic == one for _, topic, _ in told) for one in ("world/state", "gate/senses"))
        hours, out = count(told)
        print(f"{bus.split('/')[-2] if '/' in bus else bus}: {hours:.2f} hours, {world} turns of the world, {gate} words of the gate")
        for why, (times, open_, ms) in sorted(out.items(), key=lambda one: -one[1][0]):
            print(f"  {why:12} {times:5} times, {times / hours if hours else 0:5.1f} an hour, {open_:5} with the gate open all the while, {ms / 60000:5.1f} min told")
        if not out and world and gate:
            print("  it could make out sounds all the while")
        if world and gate:
            whole, by_itself = whole + hours, by_itself + sum(open_ for _, open_, _ in out.values())
        states, gates = states + bool(world), gates + bool(gate)
    if states < len(args.bus) or gates < len(args.bus):
        print(f"NOT COUNTED: {len(args.bus) - min(states, gates)} of {len(args.bus)} files without the world's or the gate's words")
    print(f"in all {whole:.2f} hours: {by_itself} times by itself, {by_itself / whole if whole else 0:.1f} an hour")
    raise SystemExit(0 if whole else 2)

if __name__ == "__main__":
    main()
