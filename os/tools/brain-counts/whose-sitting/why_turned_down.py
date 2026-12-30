#!/usr/bin/env python3
"""The eyes say of a new face that it was here before (`again`), and the visit begins anew all the same. By which place in `pai-world` was it turned down?

    cargo build --release --locked -p pai-world     (from os/ on this branch alone: `pai-world replay FILE --why` is in no other)
    python3 -B -I why_turned_down.py PAI_WORLD [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] FILE...
    python3 -B -I why_turned_down.py --test PAI_WORLD

The day goes through that program as in `by_this_world.py`, with every topic it reads. Each pair of numbers is counted the first time the eyes name it. What a row says of the visit is how
it stood right after that look: "one visit" is right. **Not in it:** one that was right then and was taken away in a later look.

The recording lies in a folder that only this user can open, and is deleted at the end: people's words are in it. Counts alone are printed.
"""
import argparse, datetime, importlib.util, json, pathlib, subprocess, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("by_this_world", HERE / "by_this_world.py")
btw = importlib.util.module_from_spec(spec)
spec.loader.exec_module(btw)
ICT = datetime.timezone(datetime.timedelta(hours=7))


def count(program, names, ends):
    with tempfile.TemporaryDirectory(prefix="why-turned-") as folder:
        recording = pathlib.Path(folder) / "rec.jsonl"
        _, _, topics = btw.record(names, ends, recording)
        missing = [topic for topic in btw.WANTED if topic not in topics]
        run = subprocess.run([program, "replay", str(recording), "--why"], capture_output=True, text=True)
    if run.returncode:
        sys.exit("pai-world: " + run.stderr[-300:])
    return missing, run.stdout


def test(program):
    face = lambda name: {"id": name, "xmin": 0.3, "ymin": 0.1, "xmax": 0.5, "ymax": 0.4, "confidence": 0.9, "facing": False}
    rows, at = [], 1_798_000_000_000

    def look(second, ids, **eyes):
        now = at + int(second * 1000)
        rows.append({"at": now, "t": "humans/faces/tracked", "b": {"faces": [face(one) for one in ids], **eyes}})
        rows.append({"at": now, "t": "room/presence", "b": {"someone": bool(ids), "nobody_s": 0}})
        rows.append({"at": now + 1, "t": "world/state", "b": {"people": [], "quiet_hours": False}})

    # Two are lost, and two found: one is known at once. The other was away for over a minute.
    for second in range(1, 20):
        look(second, ["f1", "f2"])
    look(20, [])
    look(22, ["f3"], again={"f3": "f1"})
    for second in range(23, 90):
        look(second, ["f3"], again={"f3": "f1"})
    look(90, ["f3", "f4"], again={"f3": "f1", "f4": "f2"})
    # Two more are lost, and found under numbers of which no print is read; one is lost once more, and then a print says who it was 74 s ago.
    for second in range(301, 394):
        ids = ["f11", "f12"] if second < 320 else [] if second < 322 else ["f13", "f14"] if second < 393 else ["f14"]
        look(second, ids)
    look(394, ["f14", "f15"], again={"f15": "f11"})
    with tempfile.TemporaryDirectory() as folder:
        file = pathlib.Path(folder) / "bus.jsonl"
        file.write_text("".join(json.dumps(row) + "\n" for row in rows))
        _, told = count(program, [str(file)], (None, None))
    assert "| near | seen within the minute | one visit | 1 |" in told, told
    assert "| near | last seen over a minute ago | away for over a minute | 1 |" in told, told
    assert "| near | last seen over a minute ago | away by its number, there meanwhile under another | 1 |" in told, told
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
