#!/usr/bin/env python3
"""What this build's `pai-world` would have said in an hour of a day's record, written out, so that another program's replay can be played behind it.

    cargo build --release --locked -p pai-world     (from os/)
    python3 -B -I world_says.py PAI_WORLD OUT --day YYYY-MM-DD --from HH:MM --to HH:MM [--whole] FILE...
    python3 -B -I world_says.py --test PAI_WORLD

OUT gets one JSON a line, {"t", "at", "b"}: `world/state` and `world/events`, by the program's own cadence. With `--whole` every other topic of the record is in it too, as it was,
in the order of its time, and the old world's word isn't: that file is the hour as it is, with another world in it. The world begins ten minutes before `--from`, so that it isn't
empty there, and nothing of those is written.

**OUT holds people's words, as the record does.** Only this user can read it, and it's for the machine the record lies on; delete it when the count is done.

What it can't do: whose a face is, `pai-world` asks the eyes, on no topic, so nobody is known by name in it and `known` is never told. What the eyes and ears themselves would say
differently today isn't in it.
"""
import argparse, collections, datetime, heapq, importlib.util, json, os, pathlib, subprocess, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("by_this_world", HERE.parent / "whose-sitting" / "by_this_world.py")
btw = importlib.util.module_from_spec(spec)
spec.loader.exec_module(btw)
ICT = datetime.timezone(datetime.timedelta(hours=7))
WARM_MS = 600_000
OWN = ("world/state", "world/events")


def write(program, names, ends, out, whole):
    """How many of each topic were written."""
    warm = (ends[0] - WARM_MS, ends[1]) if ends[0] is not None else ends
    count = collections.Counter()

    def others():
        for at, _, topic, body in heapq.merge(*map(btw.lines, names), key=lambda row: row[0]):
            if topic not in OWN and (ends[0] is None or ends[0] <= at <= ends[1]):
                yield at, 0, topic, json.dumps({"t": topic, "at": at, "b": json.loads(body)}, ensure_ascii=False) + "\n"

    def world(said):
        for line in said:
            at = int(line.split('"at":', 1)[1].split(",", 1)[0]) if line.startswith('{"t"') else json.loads(line)["at"]
            if ends[0] is None or ends[0] <= at <= ends[1]:
                yield at, 1, "world/events" if '"t":"world/events"' in line[-400:] or '"world/events"' in line[:40] else "world/state", line

    with tempfile.TemporaryDirectory(prefix="world-says-") as folder:
        recording = pathlib.Path(folder) / "rec.jsonl"
        _, _, topics = btw.record(names, warm, recording)
        run = subprocess.Popen([program, "replay", str(recording), "--says"], stdout=subprocess.PIPE, text=True)
        with open(os.open(out, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w") as to:
            both = heapq.merge(others(), world(run.stdout), key=lambda row: row[:2]) if whole else world(run.stdout)
            for _, _, topic, line in both:
                count[topic] += 1
                to.write(line)
        if run.wait():
            sys.exit("pai-world failed")
    return [topic for topic in btw.WANTED if topic not in topics], count


def test(program):
    face = {"id": "f1", "xmin": 0.3, "ymin": 0.1, "xmax": 0.5, "ymax": 0.4, "confidence": 0.9, "facing": True}
    rows, at = [], 1_798_000_000_000
    for second in range(200):
        now, there = at + second * 1000, 20 <= second < 60
        rows += [{"at": now, "t": "humans/faces/tracked", "b": {"faces": [face] if there else []}},
                 {"at": now, "t": "room/presence", "b": {"someone": there, "someone_now": there, "nobody_s": 0 if there else 60}},
                 {"at": now + 1, "t": "world/state", "b": {"people": ["the old world"], "quiet_hours": False}}, {"at": now + 2, "t": "voice/line", "b": {"text": "é"}}]
    with tempfile.TemporaryDirectory() as folder:
        file, out = pathlib.Path(folder) / "bus.jsonl", pathlib.Path(folder) / "out.jsonl"
        file.write_text("".join(json.dumps(row) + "\n" for row in rows))
        for whole in (False, True):
            _, count = write(program, [str(file)], (at + 10_000, at + 190_000), out, whole)
            said = [json.loads(line) for line in out.read_text().split("\n") if line]
            kinds = [one["b"]["kind"] for one in said if one["t"] == "world/events"]
            assert kinds.count("arrived") == 1 and kinds.count("left") == 1, kinds
            assert 170 <= count["world/state"] <= 400 and count["world/events"] == len(kinds), count
            assert all(at + 10_000 <= one["at"] <= at + 190_000 for one in said) and [one["at"] for one in said] == sorted(one["at"] for one in said)
            assert "the old world" not in out.read_text() and (count["voice/line"] == 180) is whole and (out.stat().st_mode & 0o777) == 0o600, count
            # The same day as one file a topic is the same day.
            parts = []
            for topic in sorted({row["t"] for row in rows}):
                parts.append(str(pathlib.Path(folder) / (topic.replace("/", "-") + ".jsonl")))
                pathlib.Path(parts[-1]).write_text("".join(json.dumps(row) + "\n" for row in rows if row["t"] == topic))
            apart = pathlib.Path(folder) / f"apart-{whole}.jsonl"
            write(program, parts, (at + 10_000, at + 190_000), apart, whole)
            assert apart.read_text() == out.read_text(), "file behind file, and not by time"
            # Each event stands in the list of the state right before it.
            state = None
            for one in said:
                if one["t"] == "world/state":
                    state = one["b"]
                elif one["t"] == "world/events" and one["b"]["kind"] == "arrived":
                    assert any(told["kind"] == "arrived" for told in state["happened"]["entries"])
    print("ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("program")
    parser.add_argument("out", nargs="?")
    parser.add_argument("files", nargs="*")
    for name in ("--day", "--from", "--to"):
        parser.add_argument(name, dest=name.strip("-") + "_")
    parser.add_argument("--whole", action="store_true")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test(args.program)
    if not (args.out and args.files and args.day_ and args.from_ and args.to_):
        parser.error("OUT, FILE, --day, --from and --to, please")
    if pathlib.Path(args.out).exists():
        parser.error("OUT is there already: another name, please")
    ends = [int(datetime.datetime.strptime(f"{args.day_} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ICT).timestamp() * 1000) for clock in (args.from_, args.to_)]
    missing, count = write(args.program, args.files, ends, args.out, args.whole)
    print(f"**Not in the record: {', '.join(missing)}**" if missing else "All it leans on is there.")
    hours = (ends[1] - ends[0]) / 3_600_000
    print(f"{count['world/state']} states and {count['world/events']} events, {count['world/events'] / hours:.0f} events an hour; {sum(count.values())} lines in all")


if __name__ == "__main__":
    main()
