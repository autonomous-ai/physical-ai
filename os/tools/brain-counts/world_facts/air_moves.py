#!/usr/bin/env python3
"""What of the air turns, and by which reading: how it feels, the dust, and that nobody can tell. Out of `world/state`, as a record or as `world_says.py` writes it.

    air_moves.py [--day YYYY-MM-DD --from HH:MM --to HH:MM] FILE...
    air_moves.py --test

A thought that waits for the air is begun by each turn of the first two from one known value to another; what nobody can tell is no turn, and is counted by itself.
No word, no name: the air's own numbers alone. Reads `world/state`.
"""
import argparse, collections, datetime, glob, sys

from facts_moved import ICT, read


def count(rows):
    was, since, turns, unknown, readings, span = {}, {}, collections.defaultdict(list), collections.Counter(), collections.defaultdict(list), [None, None]
    now = {}
    for topic, ms, body in rows:
        if topic != "world/state":
            continue
        span = [span[0] or ms, ms]
        air = body.get("air") or {}
        for part, reading in (("feel", "co2_ppm"), ("dust", "pm2_5_ug_m3")):
            value = air.get(part)
            if value in (None, "unknown"):
                unknown[part] += now.get(part) is not None
                now[part] = None
                continue
            if air.get(reading) is not None and readings[part][-1:] != [air[reading]]:
                readings[part].append(air[reading])
            now[part] = value
            if part in was and was[part] != value:
                turns[part].append((ms, was[part], value, air.get(reading), (ms - since[part]) / 1000))
            if was.get(part) != value:
                was[part], since[part] = value, ms
    if not span[0]:
        sys.exit("NOTHING READ: no world/state in that stretch")
    hours = max((span[1] - span[0]) / 3_600_000, 1e-9)
    out = [f"{hours:.2f} h", "", "| | turns | an hour | back within a minute | times nobody could tell | readings: least, middle, most |", "|---|---:|---:|---:|---:|---|"]
    for part in ("feel", "dust"):
        all_ = sorted(readings[part])
        told = f"{all_[0]} · {all_[len(all_) // 2]} · {all_[-1]}" if all_ else "none"
        short = sum(held < 60 for *_, held in turns[part])
        out.append(f"| {part} | {len(turns[part])} | {len(turns[part]) / hours:.1f} | {short} | {unknown[part]} | {told} |")
    out += ["", "| clock | what | from | to | the reading | it had held, s |", "|---|---|---|---|---:|---:|"]
    clock = lambda ms: datetime.datetime.fromtimestamp(ms / 1000, ICT).strftime("%H:%M:%S")
    for ms, part, before, value, reading, held in sorted((ms, part, *rest) for part, all_ in turns.items() for ms, *rest in all_):
        out.append(f"| {clock(ms)} | {part} | {before} | {value} | {reading} | {held:.0f} |")
    return "\n".join(out)


def test():
    state = lambda s, feel, ppm, dust, pm: ("world/state", 1_798_600_000_000 + s * 1000, {"air": {"feel": feel, "co2_ppm": ppm, "dust": dust, "pm2_5_ug_m3": pm}})
    told = count([state(0, "stuffy", 1900, "not_elevated", 34.0), state(5, "stuffy", 1910, "dusty", 35.5), state(10, "unknown", None, "not_elevated", 34.8), state(15, "stuffy", 1905, "not_elevated", 34.8),
                  state(200, "very_stuffy", 2001, "not_elevated", 30.0), ("world/state", 1_798_600_300_000, {})])
    assert "| feel | 1 | 12.0 | 0 | 2 | 1900 · 1910 · 2001 |" in told and "| dust | 2 | 24.0 | 2 | 1 |" in told, told
    assert "| dust | dusty | not_elevated | 34.8 | 5 |" in told, told
    print("ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("files", nargs="*")
    for name in ("--day", "--from", "--to"):
        parser.add_argument(name, dest=name.strip("-") + "_")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    start = end = None
    if args.day_:
        start, end = (datetime.datetime.strptime(f"{args.day_} {text}", "%Y-%m-%d %H:%M").replace(tzinfo=ICT).timestamp() * 1000 for text in (args.from_, args.to_))
    print(count(read(sorted(p for path in args.files for p in (glob.glob(path) or [path])), start, end)))


if __name__ == "__main__":
    main()
