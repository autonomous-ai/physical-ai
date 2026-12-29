"""At a line's last pause, how soon are the better reader's words there: where it listens live, and where the line goes out once more as one recording? (#13122,
problem 1, 29 Dec: "what would let the better reading begin sooner?")

  live_or_whole.py RUN ... [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM]     a run's folder, or the files of a day, a topic each; `hearing/turn hearing/line call/verdict`

In a talk the better reader hears each line live and is asked at the pause. A line in the room is heard by the quick one, and once it's called it is read again whole:
from the pause on, 0.2 s of quiet, or from when it's known to be called, if that is later. For each line that is over, from its last pause (`hearing/turn`, `pausing`):
  live     to the first words told of that pause (`hearing/line` with its `until_us`), of a line that `nova` heard
  quick    the same of one that `parakeet` heard
  whole    to its better words (`again: better`, `none`), told in that pause or once the line is over; by what called it (the
           last `call/verdict` that was open; the first print, 20:49, looked for it on `hearing/line` and found nobody called)
Only the last pause counts, so none is left out for being slow. No word is printed.

Set before any run, twenty at least on each side: live 0.4 s sooner in the middle than whole of a line called by its name. Then there's a way: those lines have a live
connection of the better reader from the name on already (`Sound::Following`), and it isn't asked at the pause. Whether its words are as good is another count.
"""
import base64, collections, datetime, gzip, json, os, statistics, sys

ZONE = datetime.timezone(datetime.timedelta(hours=7))


def files_of(run):
    """A file as it is; of a folder its bus.jsonl, else each file for a topic of its own (the day's record since 29 Dec)."""
    if os.path.isfile(run):
        return [run]
    names = sorted(name for name in os.listdir(run) if name.endswith((".jsonl", ".jsonl.gz")) and not name.startswith("cases."))
    bus = [name for name in names if name.startswith("bus.jsonl")]
    return [os.path.join(run, name) for name in bus[:1] or names]


def rows_of(runs, topics):
    rows = []
    for path in (path for run in runs for path in files_of(run)):
        with (gzip.open if path.endswith("gz") else open)(path, "rt") as stream:
            for text in stream:
                if not any(topic in text for topic in topics):
                    continue
                row = json.loads(text)
                head = row.get("header") or {}
                topic, body, at = head.get("topic", row.get("t")), row.get("payload", row.get("b")), head.get("at_unix_ms", row.get("at", row.get("at_unix_ms")))
                if topic in topics and body is None and row.get("payload_b64"):
                    body = json.loads(base64.b64decode(row["payload_b64"]))
                if topic in topics and isinstance(body, dict) and at is not None:
                    rows.append({"at": at, "t": topic, "b": body})
    return sorted(rows, key=lambda row: row["at"])


def measured(events):
    """(what, ms) of each line that was over."""
    paused, first, better, over, by, why = {}, {}, {}, set(), {}, {}
    for event in events:
        at, topic, body = event["at"], event["t"], event["b"]
        line = body.get("line")
        if not line:
            continue
        if topic == "call/verdict":
            if (body.get("called") or {}).get("open"):
                why[line] = body["called"].get("why") or "called"
        elif topic == "hearing/turn":
            if body.get("state") == "pausing" and (line not in paused or body["since_us"] > paused[line][0]):
                paused[line] = (body["since_us"], at)
                first.pop(line, None)
                better.pop(line, None)
        elif topic == "hearing/line" and not body.get("since_name"):
            again, of = body.get("again"), (body.get("sound") or {}).get("heard_by")
            by.setdefault(line, of) if of else None
            if body.get("final"):
                over.add(line)
            if again in ("better", "none") and line in paused:
                better.setdefault(line, at)
            elif again in (None, "coming") and body.get("words") and line in paused and (body.get("final") or body.get("until_us") == paused[line][0]):
                first.setdefault(line, at)
    for line in over & paused.keys():
        begun = paused[line][1]
        if line in first and by.get(line):
            yield ("live" if by[line] == "nova" else "quick"), first[line] - begun
        if line in better and by.get(line) == "parakeet":
            yield f"whole, {why.get(line, 'not called')}", better[line] - begun


def main(arguments):
    given, runs, take = {"--day": None, "--from": "00:00", "--to": "24:00"}, [], None
    for a in arguments:
        if take:
            given[take], take = a, None
        elif a in given:
            take = a
        else:
            runs.append(a)
    found = collections.defaultdict(list)
    events = rows_of(runs, ("hearing/turn", "hearing/line", "call/verdict"))
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE)
    inside = [e for e in events if (not given["--day"] or f"{clock(e['at']):%Y-%m-%d}" == given["--day"]) and given["--from"] <= f"{clock(e['at']):%H:%M}" < given["--to"]]
    for what, ms in measured(inside):
        found[what].append(ms / 1000)
    if not found:
        raise SystemExit("no line that was over behind a pause: it proves nothing")
    print("| from its last pause to the words | lines | the middle, s | nine in ten | over 1 s |\n|---|---:|---:|---:|---:|")
    for what in sorted(found):
        took = sorted(found[what])
        print(f"| {what} | {len(took)} | {statistics.median(took):.2f} | {took[-(-9 * len(took) // 10) - 1]:.2f} | {sum(one > 1 for one in took)} |")
    if not any(e["t"] == "call/verdict" for e in inside):
        raise SystemExit("\nno call/verdict in there: who was called isn't known, so there's no verdict")
    live, whole = found["live"], found["whole, name"]
    if min(len(live), len(whole)) < 20:
        print("\nfewer than twenty on one side: it says nothing")
    else:
        sooner = statistics.median(whole) - statistics.median(live)
        print(f"\nlive is {sooner:.2f} s sooner than whole of a line called by its name: " + ("THERE IS A WAY" if sooner >= 0.4 else "NOT ENOUGH"))


if __name__ == "__main__":
    main(sys.argv[1:]) if len(sys.argv) > 1 else sys.exit(__doc__)
