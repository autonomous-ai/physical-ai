#!/usr/bin/env python3
"""Nobody is in the room, and `pai-hear` tells lines all the same. Whose are they? (the PM on #13392, 8264251380, 5: 13 in 105 minutes)

    python3 -B -I said_by_nobody.py [--from HH:MM] [--to HH:MM] RUN...      a folder with bus.jsonl(.gz), or such a file; no model, no sound, no word printed
    python3 -B -I said_by_nobody.py --test

One row for each line that is over, with what the record has beside it, and the first of these that fits:
  its own voice    the loudspeaker sounded in it, or up to 0.5 s before it
  its own motors   a joint moved by 0.01 rad and more in it, or up to 0.3 s before it
  a sound          `pai-ears` was sure below 50 of 100 that a person speaks in it
  a voice          50 and more: a person outside, a television, or the model is wrong
  not known        `pai-ears` said nothing of it
Beside it: how long, how loud over the room's quiet, how many words the reader made of it, and what the lamp took it for.
No bar: this says where to look. Whether anybody was there it can't know; give it hours in which nobody was."""
import collections, datetime, gzip, json, os, statistics, sys, tempfile

ZONE = datetime.timezone(datetime.timedelta(hours=7))
SOUNDS, MOVED = 0.02, 0.01
TOPICS = ("hearing/line", "call/verdict", "speaker/played", "body/joint_states")
ROWS = ("its own voice", "its own motors", "a sound", "a voice", "not known")


def read(path):
    if os.path.isdir(path):
        path = next(one for one in (os.path.join(path, name) for name in ("bus.jsonl", "bus.jsonl.gz")) if os.path.exists(one))
    with (gzip.open(path, "rt", errors="replace") if path.endswith(".gz") else open(path, errors="replace")) as file:
        for text in file:
            topic = next((one for one in TOPICS if f'"{one}"' in text[:200]), None)
            if topic:
                try:
                    row = json.loads(text)
                    yield row["t"], row["at"], row["b"]
                except (ValueError, KeyError):
                    continue


def lines_of(path):
    lines, verdicts, played, joints, offs, seen = {}, {}, [], [], [], set()
    for topic, at, body in read(path):
        seen.add(topic)
        if topic == "speaker/played":
            if (body.get("level") or 0) > SOUNDS and body["end_us"] > body["start_us"]:
                played.append((body["start_us"], body["end_us"]))
        elif topic == "body/joint_states":
            joints.append((at, body.get("position") or []))
        elif topic == "call/verdict":
            if body.get("at_us"):
                offs.append(at * 1_000 - body["at_us"])
            verdicts[body["line"]] = body
        elif body.get("final") and body.get("start_us"):
            before = lines.get(body["line"])
            # Told again with better words: when it was over stays.
            lines[body["line"]] = (before[0] if before else at, body)
    if not offs:
        return [], sorted(set(TOPICS) - seen)
    off, out = statistics.median_low(offs), []
    for name, (at, body) in lines.items():
        sound = body.get("sound") or {}
        since = body["start_us"]
        end = since + sound.get("for_ms", 0) * 1_000
        own = any(a < end and b > since - 500_000 for a, b in played)
        near = [position for when, position in joints if (since + off) / 1_000 - 300 <= when <= (end + off) / 1_000 and position]
        moved = max((max(axis) - min(axis) for axis in zip(*near)), default=0)
        sure = body.get("person_sure")
        verdict = verdicts.get(name) or {}
        kind = ROWS[0] if own else ROWS[1] if moved >= MOVED else ROWS[4] if sure is None else ROWS[3] if sure >= 50 else ROWS[2]
        out.append({"at": (since + off) / 1_000, "kind": kind, "ms": sound.get("for_ms"), "dB": sound.get("over_room_db"), "sure": sure, "moved": moved,
                    "words": "not read" if body.get("words_unknown") else len((body.get("words") or "").split()), "for": "the lamp" if (verdict.get("called") or {}).get("open") else verdict.get("said_to") or "nobody's"})
    return sorted(out, key=lambda one: one["at"]), sorted(set(TOPICS) - seen)


clock = lambda at: datetime.datetime.fromtimestamp(at / 1_000, ZONE).strftime("%H:%M:%S")


def report(lines, gone, out=print):
    if gone:
        out(f"NOT IN THIS RECORD: {', '.join(gone)}: what hangs on it stands as if it weren't so\n")
    out("| when | what it was | how long, s | dB over the quiet | a person, of 100 | the joints moved, rad | words | taken for |\n|---|---|---:|---:|---:|---:|---:|---|")
    dash = lambda value: "-" if value is None else value
    for one in lines:
        out(f"| {clock(one['at'])} | {one['kind']} | {(one['ms'] or 0) / 1_000:.1f} | {dash(one['dB'])} | {dash(one['sure'])} | {one['moved']:.2f} | {one['words']} | {one['for']} |")
    count = collections.Counter(one["kind"] for one in lines)
    out(f"\n**{len(lines)} lines: " + " · ".join(f"{row} {count[row]}" for row in ROWS if count[row]) + "**")


def test():
    start = 1_798_430_000_000
    with tempfile.TemporaryDirectory() as run:
        rows = [{"t": "call/verdict", "at": start, "b": {"line": "0", "at_us": 1_000}}]
        for n, (sure, words) in enumerate(((90, "a b"), (20, None), (20, "x"), (80, "y"), (None, None))):
            at = (n + 1) * 60_000
            rows += [{"t": "body/joint_states", "at": start + at + ms, "b": {"position": [0.0, 0.5 * (n == 1 and ms > 0)]}} for ms in (-200, 200, 400)]
            rows += [{"t": "hearing/line", "at": start + at + 1_500, "b": {"line": str(n), "final": True, "start_us": (at + 1) * 1_000, "words": words, "sound": {"for_ms": 600, "over_room_db": 9}, **({} if sure is None else {"person_sure": sure})}}]
        rows += [{"t": "speaker/played", "at": start, "b": {"level": .2, "start_us": 59_000_000, "end_us": 59_800_000}}, {"t": "call/verdict", "at": start + 242_000, "b": {"line": "3", "at_us": 242_001_000, "called": {"open": True}}}]
        with gzip.open(os.path.join(run, "bus.jsonl.gz"), "wt") as file:
            file.write("\n".join(map(json.dumps, rows)) + "\n")
        got, gone = lines_of(run)
    assert [one["kind"] for one in got] == list(ROWS) and not gone, (got, gone)
    assert [one["for"] for one in got] == ["nobody's"] * 3 + ["the lamp", "nobody's"] and [one["words"] for one in got] == [2, 0, 1, 1, 0]
    told = []
    report(got, ["speaker/played"], told.append)
    assert told[0].startswith("NOT IN THIS RECORD: speaker/played") and "5 lines: its own voice 1 · its own motors 1" in told[-1], told
    print("all as it should be")


if __name__ == "__main__":
    args, since, until = sys.argv[1:], "00:00", "99:99"
    while args and args[0] in ("--from", "--to"):
        since, until = (args[1], until) if args[0] == "--from" else (since, args[1])
        args = args[2:]
    if args == ["--test"]:
        test()
    elif args:
        parts = [lines_of(path) for path in args]
        report([one for lines, _ in parts for one in lines if since <= clock(one["at"])[:5] < until], sorted({one for _, gone in parts for one in gone}))
    else:
        sys.exit(__doc__)
