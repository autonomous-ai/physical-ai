#!/usr/bin/env python3
"""What another `pai-world` would have put on the list of what happened, from a day's record: how many of each kind, and how far back a full list reaches.

    cargo build --release --locked -p pai-world     (from os/ on this branch alone: `pai-world replay FILE --list` is in no other)
    python3 -B -I list_made.py PAI_WORLD [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] FILE...
    python3 -B -I list_made.py --test PAI_WORLD

The recording lies in a folder that only this user can open, and is deleted at the end: people's words are in it. Counts and kinds alone are printed.
"""
import argparse, datetime, importlib.util, json, os, pathlib, subprocess, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("by_this_world", HERE.parent / "whose-sitting" / "by_this_world.py")
btw = importlib.util.module_from_spec(spec)
spec.loader.exec_module(btw)
ICT = datetime.timezone(datetime.timedelta(hours=7))


def count(program, names, ends):
    with tempfile.TemporaryDirectory(prefix="list-made-") as folder:
        recording = pathlib.Path(folder) / "rec.jsonl"
        _, _, topics = btw.record(names, ends, recording)
        missing = [topic for topic in btw.WANTED if topic not in topics]
        # Both ways a full list may let go, side by side: the oldest first, as today, and what is of the moment first.
        runs = [subprocess.Popen([program, "replay", str(recording), "--list"], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, env={**os.environ, **way}) for way in ({"OLDEST_FIRST": "1"}, {})]
        (old, wrong), (new, _) = [run.communicate() for run in runs]
    if any(run.returncode for run in runs):
        sys.exit("pai-world: " + wrong[-300:])
    return missing, "**the oldest goes first:** " + old.split("\n")[1] + "\n**what is of the moment goes first:** " + new.split("\n")[1] + "\n\n" + new


def test(program):
    face = lambda name: {"id": name, "xmin": 0.3, "ymin": 0.1, "xmax": 0.5, "ymax": 0.4, "confidence": 0.9, "facing": False}
    rows, at = [], 1_798_000_000_000
    # Somebody comes back after five minutes under another number, and the eyes know them three seconds later.
    looks = [(s, ["f1"], {}) for s in range(1, 20)] + [(s, [], {}) for s in range(20, 320)] + [(s, ["f2"], {}) for s in range(320, 323)]
    for second, ids, eyes in looks + [(s, ["f2"], {"again": {"f2": "f1"}}) for s in range(323, 330)]:
        now = at + second * 1000
        rows += [{"at": now, "t": "humans/faces/tracked", "b": {"faces": [face(one) for one in ids], **eyes}},
                 {"at": now, "t": "room/presence", "b": {"someone": bool(ids), "nobody_s": 0}},
                 {"at": now + 1, "t": "world/state", "b": {"people": [], "quiet_hours": False}}]
    with tempfile.TemporaryDirectory() as folder:
        file = pathlib.Path(folder) / "bus.jsonl"
        file.write_text("".join(json.dumps(row) + "\n" for row in rows))
        _, told = count(program, [str(file)], (None, None))
    assert "| PutRight: SameAsBefore | 1 |" in told, told
    print("ok")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("program")
    parser.add_argument("files", nargs="*")
    parser.add_argument("--day")
    parser.add_argument("--from", dest="start")
    parser.add_argument("--to", dest="end")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test(args.program)
    ends = (None, None)
    if args.day:
        clock = lambda text, last: int(datetime.datetime.strptime(f"{args.day} {text or last}", "%Y-%m-%d %H:%M").replace(tzinfo=ICT).timestamp() * 1000)
        ends = clock(args.start, "00:00"), clock(args.end, "23:59")
    missing, told = count(args.program, args.files, ends)
    print(f"**Not in the record: {', '.join(missing)}**\n" if missing else "All it leans on is there.\n")
    print(told)


if __name__ == "__main__":
    main()
