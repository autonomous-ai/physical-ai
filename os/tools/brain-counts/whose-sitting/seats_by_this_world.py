#!/usr/bin/env python3
"""The real `pai-seen` over a day, with the numbers *this* build's `pai-world` gives: both halves as they run together on the lamp.

    python3 -B -I seats_by_this_world.py PAI_WORLD SEAT_REPLAY [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] FILE...
    python3 -B -I seats_by_this_world.py PAI_WORLD SEAT_REPLAY --test

`../seat-replay` (Rooms 16) runs the real `Seat`, but on the `world/state` the lamp's world said that day. `by_this_world.py` gives the day to this build's
world, but then goes through a likeness of `Seat` in Python. Here the day goes through this build's world, and what that says through the real `Seat`.

SEAT_REPLAY is `seat-replay` as it was sent for the PM's Mac, or built there with Cargo. It is run twice: on the world that day, and on this build's.

What the eyes said stays as it was that day, `again` and `unlike` too. The files made here lie in a folder that only this user can open, and are deleted at
the end. Of the world's words only numbers, passing ids and `near` are written to the second one. Only counts are printed.

Bars, before any run:
- on the world that day it gives what `seat-replay` gave for that day by itself: else the day was read differently here
- by this build's world at most 1 in 10 openings begins anew, at each of the four offsets: `pai-seen` is green, whose sitting it is
"""
import argparse, datetime, importlib.util, json, pathlib, subprocess, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("by_this_world", HERE / "by_this_world.py")
btw = importlib.util.module_from_spec(spec)
spec.loader.exec_module(btw)
ws = btw.ws

READER = HERE.parent / "seat-replay" / "replay.py"
KEPT = (ws.FACES, ws.PRESENCE, ws.WORLD, "room/stood_up", "memory/forgot")


def numbers(state):
    """What `pai-seen` reads of `world/state`, and nothing else of it."""
    return {"people": [{key: one[key] for key in ("track", "ids", "near") if key in one} for one in state.get("people") or []]}


def seats(program, lines, name):
    """The counter's own table for these messages."""
    with open(name, "w") as to:
        to.writelines(json.dumps({"t": topic, "at": at, "b": body}) + "\n" for at, topic, body in lines)
    run = subprocess.run([sys.executable, "-B", "-I", str(READER), "--binary", str(program), str(name)], capture_output=True, text=True)
    if run.returncode:
        sys.exit("seat-replay: " + run.stderr[-300:])
    head, *rows = run.stdout.strip().splitlines()[2:]
    return [dict(zip(head.split(), map(int, row.split()))) for row in rows]


def both(world, program, names, ends):
    """The table by the world that day, and by this build's."""
    with tempfile.TemporaryDirectory(prefix="this-world-") as folder:
        folder = pathlib.Path(folder)
        ahead, _, topics = btw.record(names, ends, folder / "rec.jsonl")
        with open(folder / "said", "w+") as said:
            run = subprocess.run([world, "replay", str(folder / "rec.jsonl")], stdout=said, stderr=subprocess.PIPE, text=True)
            if run.returncode:
                sys.exit("pai-world: " + run.stderr[-300:])
            said.seek(0)
            new = [numbers(json.loads(line)["replayed"]) for line in said]
        that_day = [(at, topic, json.loads(body)) for name in names for at, _, topic, body in btw.lines(name)
                    if topic in KEPT and (ends[0] is None or at >= ends[0]) and (ends[1] is None or at < ends[1])]
        that_day = [(at, topic, numbers(body) if topic == ws.WORLD else body) for at, topic, body in that_day]
        asked = sum(topic == ws.WORLD for _, topic, _ in that_day)
        # `record` keeps a message at the very last millisecond, the counter doesn't.
        if not asked or not 0 <= len(new) - asked <= 1:
            sys.exit(f"the world was asked {asked} times and answered {len(new)}")
        fresh = iter(new)
        anew = [(at, topic, next(fresh) if topic == ws.WORLD else body) for at, topic, body in that_day]
        missing = [topic for topic in btw.WANTED if topic not in topics]
        return seats(program, that_day, folder / "that-day.jsonl"), seats(program, anew, folder / "anew.jsonl"), missing


def show(that_day, anew, missing):
    print("All the world leans on is in the record." if not missing else f"**Not in the record: {', '.join(missing)}**")
    for name, rows in (("the world that day", that_day), ("this build's world", anew)):
        print(f"\n**The real `pai-seen`, by {name}**\n")
        print("| offset, ms | " + " | ".join(key.replace("_", " ") for key in rows[0] if key != "phase_ms") + " | anew, of 100 |")
        print("|---" * (len(rows[0]) + 1) + "|")
        for row in rows:
            print("| " + " | ".join(str(value) for value in row.values()) + f" | {100 * row['fresh'] / row['openings']:.1f} |")
    held = all(row["fresh"] * 10 <= row["openings"] for row in anew)
    print(f"\n- by this build's world at most 1 in 10 anew at each offset: {'held' if held else '**missed**'}")


def test(world, program):
    """One face leaves and is back under a new passing id, which the eyes know again; the lamp's world that day gave them a new number each time."""
    start = 1_798_110_000_000
    with tempfile.TemporaryDirectory(prefix="this-world-test-") as folder:
        name = pathlib.Path(folder) / "bus.jsonl"
        with open(name, "w") as to:
            def say(at, topic, body):
                to.write(json.dumps({"t": topic, "at": at, "b": body}) + "\n")
            for second in range(120):
                visit, away = second // 12, second % 12 >= 9
                for quarter in range(4):
                    at, face = start + second * 1000 + quarter * 250, f"f{visit + 1}"
                    say(at, ws.PRESENCE, {"someone": True, "nobody_s": 0})
                    look = {"faces": [] if away else [{"id": face, "xmin": .3, "xmax": .5, "ymin": .3, "ymax": .6, "confidence": .95}]}
                    if visit and not away:
                        look["again"] = {face: f"f{visit}"}
                    say(at + 1, ws.FACES, look)
                    say(at + 2, ws.WORLD, {"people": [] if away else [{"track": face, "ids": [face], "near": True}]})
        that_day, anew, _ = both(world, program, [name], (None, None))
    assert all((row["openings"], row["fresh"]) == (9, 9) for row in that_day), that_day
    assert all(row["openings"] == 9 and row["fresh"] < 9 for row in anew), anew
    print(f"test: green, anew by the world that day {that_day[0]['fresh']} of 9, by this build's {[row['fresh'] for row in anew]} of 9")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("world")
    ask.add_argument("seats")
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to")
    ask.add_argument("--day")
    ask.add_argument("files", nargs="*")
    args = ask.parse_args()
    if args.test:
        return test(args.world, args.seats)
    day = args.day or datetime.datetime.now(ws.ZONE).date().isoformat()
    ends = [datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ws.ZONE).timestamp() * 1000 if at else None for at in (args.since, args.to)]
    show(*both(args.world, args.seats, sorted(args.files, key=lambda name: next(btw.lines(name), (0,))[0]), ends))


if __name__ == "__main__":
    main()
