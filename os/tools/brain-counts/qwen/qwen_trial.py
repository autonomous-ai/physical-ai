#!/usr/bin/env python3
"""Two offline times from #13270 (8227614174, 8227709808). No model or text output.

    qwen_trial.py RECORD DAY --witness BUILD_START WITNESS_START
    qwen_trial.py RECORD DAY --actions FROM TO --bus BUS ...
    qwen_trial.py --test

Use actual ICT HH:MM[:SS] times on DAY, not scheduled starts. Include files
on both sides. The PM's two hours can straddle builds. The second baseline
begins at the actual start of the build still running when the witness starts.
Use --exclude FROM TO for earlier witness rehearsals (repeatable). Use
closed exports: truncated gzip files invalidate the run. Record edges
are necessary but don't prove that there are no gaps.
Medians of clock/change steps by ask time, not all auxiliary questions.
Compare first text (even if cut) separately from whole answer time.

For actions supply act/request and act/progress through the last outcome.
The clock starts at the recorded ask, NOT an earlier event in the room.
Separate actions-first prompts by the final message, even on a cut, and by
which of the two sentences asked for it. An
explicit move/light request is linked by step cause AND numbered ID.
No speech, mood (-feel), timer or inferred matches. A done without a start
can prove an upper bound only. This measures what the bus reported. It
cannot say that a person saw it, that it was appropriate or that an action
was wanted where none was sent. Check capture continuity independently.
"""
import argparse
import base64
import gzip
import json
import pathlib
import zlib
from collections import Counter, defaultdict
from statistics import median

from door_lag import Index, number
from lamp_d4 import timestamp, with_me
from qwen_hours import HOUR, windows


def timing(index, start, stop, exclude):
    first, whole = [], []
    counts = Counter()
    for key, at in index.asks.items():
        if not start <= at < stop:
            continue
        if any(left <= at < right for left, right in exclude):
            counts["excluded"] += 1
            continue
        counts["starts"] += 1
        state, ms = index.timing(key)
        if ms is not None:
            first.append(ms)
        if state in ("missing end", "conflict"):
            counts["unlinked"] += 1
            continue
        end, outcome, recorded_first, _, took = index.ends[key]
        if outcome == "whole":
            if number(took) and number(end) and end >= at and (recorded_first is None or ms is not None):
                whole.append(took)
            else:
                counts["invalid duration"] += 1
        else:
            counts["cut or other"] += 1
    return counts, first, whole


def witness(index, build, on, exclude):
    if build >= on or any(end > on for _, end in exclude):
        raise ValueError("Build and exclusions must precede the witness")
    print("Window | starts | excluded | first timed | median ms | whole timed | median ms | cut or other | unlinked | invalid duration")
    medians = []
    for name, left, right in (("prior 2 h", on - 2 * HOUR, on),
                              ("same build", build, on), ("witness 10 min", on, on + HOUR // 6)):
        counts, first, whole = timing(index, left, right, exclude)
        times = [median(x) if x else None for x in (first, whole)]
        medians.append(times)
        print(name, counts["starts"], counts["excluded"], len(first), times[0], len(whole), times[1],
              counts["cut or other"], counts["unlinked"], counts["invalid duration"], sep=" | ")
    for label, (prior, same, during) in zip(("first", "whole"), zip(*medians)):
        print(label, "change in ms vs prior 2 h and same build",
              *("unknown" if None in (during, ref) else during - ref for ref in (prior, same)))


def prompt(row):
    messages = with_me.of(row, "words", "messages")
    if not isinstance(messages, list) or not messages:
        return "unknown"
    content = with_me.of(messages[-1], "content")
    if not isinstance(content, str) or not content:
        return "unknown"
    # Two sentences ask for it: one since 29 December, where somebody waits for its answer, and the new one, where something has happened.
    for before, group in (("They are waiting for you. ", ", they wait"), ("Something has just happened. ", ", it happened"), ("", "")):
        if before + "This once write your actions first," in content:
            return "actions-first" + group
    return "ordinary"


def opened(path):
    with path.open("rb") as raw:
        packed = raw.read(2) == b"\x1f\x8b"
    return (gzip.open if packed else open)(path, "rb")


def bus(files):
    for name in files:
        path = pathlib.Path(name)
        if path.is_dir():
            path = next((path / f for f in ("bus.jsonl", "bus.jsonl.gz", "rec.jsonl") if (path / f).is_file()), path)
        with opened(path) as stream:
            for line in stream:
                if b'act/request' not in line and b'act/progress' not in line:
                    continue
                row = json.loads(line)
                if "header" in row:
                    header = row["header"]
                    topic, at = header["topic"], header["at_unix_ms"]
                    body = json.loads(base64.b64decode(row["payload_b64"]))
                else:
                    topic, at, body = row["t"], row["at"], row["b"]
                if topic in ("act/request", "act/progress"):
                    if not number(at) or not isinstance(body, dict):
                        raise ValueError("Malformed bus row")
                    yield at, topic, body


def actions(asks, rows, window=None):
    requests, progress = defaultdict(set), defaultdict(set)
    seen = Counter()
    for at, topic, body in rows:
        if window is None or window[0] <= at < window[1]:
            seen[topic] += 1
        key = body.get("id")
        if not isinstance(key, str):
            continue
        step, _, pos = key.rpartition("-")
        if step not in asks or not pos.isdecimal():
            continue
        if topic == "act/request":
            if body.get("from") == "thought" and body.get("cause") == step:
                kind = with_me.of(body, "action", "kind")
                timed_light = kind == "call" and with_me.of(body, "action", "what") == "light"
                if kind in ("act", "body", "light") or timed_light:
                    requests[step, key].add(at)
        elif body.get("kind") in ("move", "light"):
            progress[step, key].add((at, body.get("status"), body.get("began", True)))
    if not seen["act/request"] or not seen["act/progress"]:
        raise ValueError("Missing act/request or act/progress")
    evidence = defaultdict(set)
    for pair, sent in requests.items():
        step, _ = pair
        start = asks[step]
        found = evidence[step]
        if len(sent) != 1 or min(sent) < start:
            found.add("unknown")
            continue
        updates = progress[pair]
        if not updates or any(at < min(sent) for at, _, _ in updates):
            found.add("unknown")
            continue
        starts = [at for at, status, began in updates if began is True and status == "started"]
        done = [at for at, status, began in updates if began is True and status == "done"]
        if (starts and done and min(starts) > min(done)) or len(set(starts)) > 1:
            found.add("unknown")
        elif any(began is False and status != "waits" for _, status, began in updates):
            found.add("unknown" if starts or done else "never")
        elif starts:
            found.add("started" if min(starts) - start <= 2000 else "later")
        elif done and min(done) - start <= 2000:
            found.add("by completion")
        else:
            found.add("unknown")
    # An unresolved sibling could have started first.
    order = ["started", "by completion", "unknown", "later", "never"]
    return {key: min(states, key=order.index) for key, states in evidence.items()}


def report(rows, start, stop, files):
    groups = defaultdict(set)

    def classified():
        for row in rows:
            if (with_me.of(row, "by") == "stream" and row.get("what") == "asked"
                    and (row.get("facts") or {}).get("round", 1) == 1):
                groups[row.get("id")].add(prompt(row))
            yield row

    index = Index.read(classified())
    asks = {k: at for k, at in index.asks.items() if start <= at < stop}
    result = actions(asks, bus(files), (start, stop + 2000))
    table = defaultdict(Counter)
    for key in asks:
        group = next(iter(groups[key])) if len(groups[key]) == 1 else "unknown"
        state = result.get(key, "no request")
        if key in index.conflicts:
            state = "conflicting step"
        table[group][state] += 1
    if not asks:
        raise ValueError("No steps in window")
    print("Ask to move/light, one per step. Within 2 s = started + by completion.")
    for group, counts in sorted(table.items()):
        sent = sum(counts.values()) - counts["no request"] - counts["conflicting step"]
        print(group, sum(counts.values()), "steps,", sent,
              "with request,", counts["started"] + counts["by completion"], "within 2 s", dict(counts))


def test():
    import io
    import tempfile
    from contextlib import redirect_stdout

    def ask(key, at, delay):
        step = dict(by="stream", id=key)
        return [dict(step, at_ms=at, what="asked", facts=dict(model="qwen", cause="change")),
                dict(step, at_ms=at + 4000, what="answered", facts=dict(
                    ended="whole", first_ms=delay, took_ms=delay + 1000))]

    on = 2 * HOUR
    data = ask("a", 0, 100) + ask("b", HOUR, 500) + ask("c", on, 1000)
    data += ask("d", on + 600_000, 2000)
    index = Index.read(data[::-1] + data)
    buf = io.StringIO()
    with redirect_stdout(buf):
        witness(index, HOUR, on, [])
    assert buf.getvalue().count("700.0 500") == 2
    assert timing(index, 0, on, [(0, HOUR)])[1:] == ([500], [1500])
    data[5]["facts"]["ended"] = "cut"
    assert timing(Index.read(data), on, on + 1, [])[1:] == ([1000], [])
    assert prompt({}) == "unknown"
    assert prompt(dict(words=dict(messages=[dict(content="This once write your actions first, as ...")]))) == "actions-first"
    for before, group in (("They are waiting for you.", "they wait"), ("Something has just happened.", "it happened")):
        said = f"A moment.\n{before} This once write your actions first, as they stand in the record"
        assert prompt(dict(words=dict(messages=[dict(content=said)]))) == f"actions-first, {group}"
    assert prompt(dict(words=dict(messages=[dict(content="A moment (clock)")]))) == "ordinary"

    def pair(n, ms, status, **extra):
        key = f"s-{n}"
        action = dict(kind="call", what="light") if n == 1 else dict(kind="body")
        request = {"from": "thought", "id": key, "cause": "s", "action": action}
        return [(100, "act/request", request),
                (ms, "act/progress", dict(id=key, kind="light" if n == 1 else "move", status=status, **extra))]

    def check(expected, events):
        assert actions({"s": 0}, events[::-1] + events).get("s") == expected

    late = pair(0, 2001, "started")
    check("later", late)
    check("unknown", late + pair(0, 1999, "done"))
    check("unknown", late + pair(0, 1999, "started"))
    check("started", pair(0, 2000, "started"))
    check("by completion", late + pair(1, 1999, "done"))
    check("unknown", late + pair(1, 2001, "done"))
    check("never", pair(0, 101, "done", began=False))
    check("unknown", pair(0, 99, "started"))
    check("unknown", pair(0, 100, "waits"))
    check(None, pair("feel", 120, "started"))
    other = pair(0, 500, "started")
    other[0][2]["cause"] = "unrelated"
    check(None, other)
    with tempfile.TemporaryDirectory() as folder:
        path = pathlib.Path(folder) / "bus.jsonl"
        for raw in (True, False):
            lines = []
            for at, topic, body in late:
                row = dict(t=topic, at=at, b=body)
                if raw:
                    row = dict(header=dict(topic=topic, at_unix_ms=at),
                               payload_b64=base64.b64encode(json.dumps(body).encode()).decode())
                lines.append(json.dumps(row))
            content = "\n".join(lines).encode()
            for packed in (True, False):
                path.write_bytes(gzip.compress(content) if packed else content)
                assert list(bus([folder])) == late
        source = ask("s", 0, 900)
        source[0]["words"] = {"messages": [{"content": "private. This once write your actions first, as ..."}]}
        buf = io.StringIO()
        with redirect_stdout(buf):
            report(source + source + ask("s2", 500, 1000), 0, 1000, [folder])
        assert "actions-first 1 steps, 1 with request, 0 within 2 s" in buf.getvalue()
        assert "unknown 1 steps, 0 with request" in buf.getvalue()
        assert "private" not in buf.getvalue()
    print("qwen_trial tests passed")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("record", nargs="?")
    parser.add_argument("day", nargs="?")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--test", action="store_true")
    mode.add_argument("--witness", nargs=2, metavar=("BUILD_START", "WITNESS_START"))
    mode.add_argument("--actions", nargs=2, metavar=("FROM", "TO"))
    parser.add_argument("--bus", nargs="+")
    parser.add_argument("--exclude", nargs=2, action="append", default=[])
    args = parser.parse_args()
    if args.test:
        if not __debug__:
            parser.error("Run tests with assertions enabled")
        return test()
    if not args.day or (args.actions and (not args.bus or args.exclude)) or (args.witness and args.bus):
        parser.error("Need RECORD DAY and for actions --bus with no exclusions")

    def observed(start, stop):
        low = high = None
        for path in sorted(pathlib.Path(args.record).glob("day.*.jsonl*")):
            with opened(path) as stream:
                for line in stream:
                    if not line.strip():
                        continue
                    row = json.loads(line)
                    at = with_me.of(row, "at_ms")
                    if number(at):
                        low = at if low is None else min(at, low)
                        high = at if high is None else max(at, high)
                    yield row
        if low is None or low > start or high < stop:
            raise ValueError("Short record")

    if args.witness:
        build, on = (timestamp(args.day, clock) for clock in args.witness)
        start, stop = min(build, on - 2 * HOUR), on + HOUR // 6
        exclude = [windows(args.day, *pair) for pair in args.exclude]
        witness(Index.read(observed(start, stop)), build, on, exclude)
    else:
        start, stop = windows(args.day, *args.actions)
        report(observed(start, stop), start, stop, args.bus)


if __name__ == "__main__":
    try:
        main()
    except (OSError, EOFError, zlib.error, ValueError, KeyError, TypeError, AttributeError) as error:
        raise SystemExit(f"Incomplete input ({type(error).__name__}). Check files and windows.") from None
