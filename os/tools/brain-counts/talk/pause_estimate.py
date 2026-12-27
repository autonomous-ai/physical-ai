"""python3 -B pause_estimate.py RUNDIR [RUNDIR ...]

On the recorder, read compact bus.jsonl or bus.jsonl.gz (at in ms). No audio or model.
For each spoken pause with person_pending, measure from the first words
to the message releasing the question about whom the speaker addressed.
These are bus arrival intervals, not model latency. A pause superseded
before the result is not a wait for the next speaker or pause. No flag
on older builds means no measurements, never a measured zero.
Compare with the first yes/no to "finished?" for that exact pause.
Report how much of the estimate wait extended past that answer.
The addressee model still needs time to answer once it can start.

On either build also measure last speech to the first played reply block
for lines the judge accepted without a confirmed name. Use the same
unnamed requests on each build. This uses the lamp's own timestamps and
does not measure sound in the room. Report missing links separately.
"""
import gzip
import json
import math
import sys
from collections import Counter, defaultdict
from pathlib import Path
from statistics import median


HEARING = ("hearing/line", "hearing/turn", "call/pause")
REPLIES = ("hearing/line", "call/verdict", "voice/line", "speaker/played")


def events(path, topics=HEARING):
    tags = tuple(f'"{name}"' for name in topics)
    source = Path(path) / "bus.jsonl"
    if not source.is_file():
        source = source.with_suffix(".jsonl.gz")
    reader = gzip.open if source.suffix == ".gz" else open
    with reader(source, "rt", encoding="utf8", errors="replace") as stream:
        for line in stream:
            if not any(tag in line for tag in tags):
                continue
            try:
                row = json.loads(line)
            except ValueError:
                yield None, None, None
                continue
            if isinstance(row, dict) and row.get("t") in topics:
                yield row.get("at"), row["t"], row.get("b")


def measure(rows):
    waiting, seen, ended = {}, set(), set()
    counts, elapsed = Counter(), defaultdict(list)
    finished, released = {}, {}

    def release(line, at, why):
        until, start = waiting.pop(line)
        if at < start:
            counts["clock reversed"] += 1
        else:
            elapsed[why].append(at - start)
            released[line, until] = start, at

    for at, topic, body in rows:
        if not isinstance(body, dict) or not body.get("line") or not isinstance(at, (int, float)):
            counts["malformed"] += 1
            continue
        line = body["line"]
        if topic == "call/pause":
            # A heartbeat, an aside about the listener or a reading since the
            # name alone is not the answer to the ordinary pause question.
            if (body.get("finished") in ("yes", "no") and body.get("to_others") is None
                    and body.get("theirs") is None):
                finished.setdefault((line, body.get("until_us")), at)
            continue
        if topic == "hearing/turn":
            if body.get("state") == "resumed" and waiting.pop(line, None):
                counts["resumed"] += 1
            continue
        if body.get("since_name") or line in ended:
            continue
        scored = body.get("person_sure") is not None
        if body.get("final"):
            ended.add(line)
            if line in waiting:
                release(line, at, "final with score" if scored else "final without score")
            continue
        until = body.get("until_us")
        if until is None:
            continue
        pending = (body.get("sound") or {}).get("person_pending", False)
        key = line, until
        if key in seen:
            if line in waiting and waiting[line][0] == until and not pending:
                release(line, at, "estimate" if scored else "no estimate")
            continue
        if waiting.pop(line, None):
            counts["superseded"] += 1
        if not (body.get("words") or "").strip():
            continue
        seen.add(key)
        if pending:
            counts["pending"] += 1
            waiting[line] = until, at
        elif scored:
            counts["available at pause"] += 1
        else:
            counts["no score or flag"] += 1
    counts["incomplete"] = len(waiting)
    pairs = []
    for key, (start, end) in released.items():
        answer = finished.get(key)
        if answer is not None and answer >= start:
            pairs.append((end - start, answer - start))
    return counts, elapsed, pairs


def first_sound(rows):
    """Use identifiers across topics. voice/line can arrive after playback."""
    accepted, ends, requests, first = set(), {}, defaultdict(set), {}
    counts, waits = Counter(), []
    for _, topic, body in rows:
        if not isinstance(body, dict):
            counts["malformed"] += 1
            continue
        line = body.get("line")
        if topic == "call/verdict" and line and body.get("settled"):
            called = body.get("called") or {}
            if called.get("open") and called.get("why") == "for_me" and not body.get("name_confirmed"):
                accepted.add(line)
        elif topic == "hearing/line" and line and body.get("final") and not body.get("since_name"):
            start, duration = body.get("start_us"), (body.get("sound") or {}).get("for_ms")
            if isinstance(start, int) and isinstance(duration, int):
                ends[line] = start + 1000 * duration
        elif topic == "voice/line" and body.get("answers") and body.get("ask"):
            requests[body["answers"]].add(body["ask"])
        elif topic == "speaker/played" and body.get("of"):
            ask, start = body["of"], body.get("start_us")
            if isinstance(start, int) and (body.get("to") or 0) > (body.get("from") or 0):
                first[ask] = min(start, first.get(ask, start))

    counts["accepted without name"] = len(accepted)
    for line in accepted:
        if line not in ends:
            counts["missing speech end"] += 1
        elif not requests[line]:
            counts["no linked reply"] += 1
        else:
            start = min((first[a] for a in requests[line] if a in first), default=None)
            if start is None:
                counts["no linked playback"] += 1
            else:
                waits.append((start - ends[line]) / 1000)
    counts["overlap"] = sum(ms < 0 for ms in waits)
    return counts, sorted(waits)


def summary(name, times):
    p90 = sorted(times)[math.ceil(.90 * len(times)) - 1]
    print(f"  {name}: n={len(times)} median={median(times):g} p90={p90:g} max={max(times):g} ms")


def report(counts, elapsed, pairs):
    print("  " + ", ".join(f"{k} {v}" for k, v in sorted(counts.items())))
    all_times = [ms for group in elapsed.values() for ms in group]
    if not all_times:
        print("  no completed pending pauses observed")
        return
    for name, times in [*sorted(elapsed.items()), ("all releases", all_times)]:
        summary(name, times)
    print(f"  paired with first yes/no {len(pairs)} of {len(all_times)} releases")
    if pairs:
        summary("paired release", [wait for wait, _ in pairs])
        summary("paired yes/no", [answer for _, answer in pairs])
        summary("release after yes/no (zero if earlier)", [max(0, w - a) for w, a in pairs])
        print(f"  released by yes/no {sum(w <= a for w, a in pairs)} of {len(pairs)}")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    for index, folder in enumerate(sys.argv[1:], 1):
        print(f"run {index}")
        report(*measure(events(folder)))
        counts, waits = first_sound(events(folder, REPLIES))
        print("  " + ", ".join(f"{k} {v}" for k, v in sorted(counts.items())))
        if waits:
            summary("last speech to first reply block (signed ms)", waits)
        else:
            print("  no linked first sounds observed")
