#!/usr/bin/env python3
"""The eyes say of a new face that it was here before (`again`), and the visit begins anew all the same. By which place in `pai-world` was it turned down?

    cargo build --release --locked -p pai-world     (from os/ on this branch alone: `pai-world replay FILE --why` is in no other)
    python3 -B -I why_turned_down.py PAI_WORLD [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] FILE...
    python3 -B -I why_turned_down.py --test PAI_WORLD

With --paired run both passes on the same file. Pooled is 6eec64ef13, split is aec6761287.
Match starts by the position of a face in the original look before filtering, not by the number assigned to the visitor.
The table gives both totals and the last assignment on either side for each unpaired start. Neither proves identity.
A different beginning may be a correction to an earlier guess. A start on a later look is counted separately.
Give one chronological recording or one chronological file per topic. Equal millisecond timestamps follow input file order.
Compare both totals with the same input ordering before interpreting a difference. Earlier counts on concatenated topics need a rerun.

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


def count(program, names, ends, paired=False):
    with tempfile.TemporaryDirectory(prefix="why-turned-") as folder:
        recording = pathlib.Path(folder) / "rec.jsonl"
        _, _, topics = btw.record(names, ends, recording)
        missing = [topic for topic in btw.WANTED if topic not in topics]
        run = subprocess.run([program, "replay", str(recording), "--visit-pair" if paired else "--why"], capture_output=True, text=True)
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
    # Learn's two. One comes back after 74 s, so anew, is lost once more and named by the first number: no `unlike` anywhere.
    for second, ids, eyes in [(s, ["f21"], {}) for s in range(601, 620)] + [(694, ["f22"], {"again": {"f22": "f21"}}), (695, ["f22"], {}), (697, ["f23"], {"again": {"f23": "f21"}})]:
        look(second, ids, **eyes)
    # Two that the eyes themselves aren't sure of are nobody, and have no visit in common.
    tiny = lambda name: {**face(name), "ymax": 0.16, "confidence": 0.65}
    for second, name, eyes in ((900, "f31", {}), (902, "f32", {"again": {"f32": "f31"}})):
        rows.append({"at": at + second * 1000, "t": "humans/faces/tracked", "b": {"faces": [tiny(name)], **eyes}})
        rows.append({"at": at + second * 1000 + 1, "t": "world/state", "b": {"people": [], "quiet_hours": False}})
    with tempfile.TemporaryDirectory() as folder:
        file = pathlib.Path(folder) / "bus.jsonl"
        file.write_text("".join(json.dumps(row) + "\n" for row in rows))
        _, told = count(program, [str(file)], (None, None))
    assert "| near | seen within the minute | one visit | 1 |" in told, told
    assert "| near | last seen over a minute ago | away for over a minute | 2 |" in told, told
    # Turned down by `pai-world` as it is; one visit with the mend of `stage/one-stay-through-a-number` in it.
    meanwhile = ("away by its number, there meanwhile under another", "one visit")
    assert any(f"| near | last seen over a minute ago | {what} | 1 |" in told for what in meanwhile), told
    assert "their visit had begun anew before this look | 1 |" in told and "`unlike`" not in told, told
    assert "| far | not kept | the old number is not kept | 1 |" in told and "| far | not kept | one visit" not in told, told
    assert "Visits begun in all: " in told and " far" in told, told
    assert "under another name: 0 near, 0 far" in told, told
    # Somebody is known only in the second look, and was away for over a minute: the visit begun in the first has another name from then on.
    more = [{"at": at + s * 1000, "t": "humans/faces/tracked", "b": {"faces": [face(one)], **eyes}} for s, one, eyes in
            [(s, "f1", {}) for s in range(1, 20)] + [(100, "f2", {}), (101, "f2", {"again": {"f2": "f1"}})]]
    more = [row for one in more for row in (one, {"at": one["at"] + 1, "t": "world/state", "b": {"people": [], "quiet_hours": False}})]
    with tempfile.TemporaryDirectory() as folder:
        file = pathlib.Path(folder) / "bus.jsonl"
        file.write_text("".join(json.dumps(row) + "\n" for row in more))
        _, told = count(program, [str(file)], (None, None))
    assert "Visits begun in all: 3 near" in told and "under another name: 1 near, 0 far" in told, told
    # Sixteen far tracks push the near one out of a shared pool. With one pool per range
    # the later link can prevent a false start, rename one or correct a place-based guess.
    for late, follows, want in (
        (False, False, "| near | pooled | first for id | fresh | joined |"),
        (True, False, "| near | split | rename | separate stay | carried |"),
        (True, True, "| near | split | different beginning | separate stay | carried |"),
    ):
        rows = []
        look(1, ["original"])
        look(2, ["original"])
        look(3, [])
        for second in range(4, 20, 2):
            look(second, [f"far{second}", f"far{second + 1}"])
            for one in rows[-3]["b"]["faces"]:
                one["ymax"] = 0.16
        look(21, [])
        link = {"again": {"back": "original"}}
        look(100 if late else 23, ["back"], **({} if late else link))
        if follows:
            rows[-3]["b"]["faces"][0]["follows"] = "far19"
        look(101 if late else 24, ["back"], **link)
        with tempfile.TemporaryDirectory() as folder:
            file = pathlib.Path(folder) / "bus.jsonl"
            file.write_text("".join(json.dumps(row) + "\n" for row in rows))
            _, pair = count(program, [str(file)], (None, None), paired=True)
            # The day may come as one file per topic. World is last within each look but its file comes first here.
            parts = []
            for i, topic in enumerate(("world/state", "humans/faces/tracked", "room/presence")):
                part = pathlib.Path(folder) / f"{i}.jsonl"
                part.write_text("".join(json.dumps(row) + "\n" for row in rows if row["t"] == topic))
                parts.append(str(part))
            one, many = (pathlib.Path(folder) / name for name in ("one.jsonl", "many.jsonl"))
            btw.record([str(file)], (None, None), one)
            btw.record(parts, (None, None), many)
            assert one.read_bytes() == many.read_bytes(), "topic files changed the order of observations"
            assert count(program, parts, (None, None), paired=True)[1] == pair, "paired totals differ"
        assert want in pair and "the old number is forgotten" in pair, pair
        assert "original" not in pair and "far19" not in pair, pair
    print("ok")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("program")
    parser.add_argument("files", nargs="*")
    parser.add_argument("--day")
    parser.add_argument("--from", dest="start")
    parser.add_argument("--to", dest="end")
    parser.add_argument("--test", action="store_true")
    parser.add_argument("--paired", action="store_true")
    args = parser.parse_intermixed_args()
    if args.test:
        return test(args.program)
    ends = (None, None)
    if args.day:
        clock = lambda text, last: int(datetime.datetime.strptime(f"{args.day} {text or last}", "%Y-%m-%d %H:%M").replace(tzinfo=ICT).timestamp() * 1000)
        ends = clock(args.start, "00:00"), clock(args.end, "23:59")
    missing, told = count(args.program, args.files, ends, args.paired)
    print(f"**Not in the record: {', '.join(missing)}**\n" if missing else "All it leans on is there.\n")
    print(told)


if __name__ == "__main__":
    main()
