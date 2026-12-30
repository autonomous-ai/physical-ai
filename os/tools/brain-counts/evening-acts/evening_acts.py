"""Follow act/request IDs to act/progress. Counts and times only, never payloads.

One continuous build per invocation. Select requests by first observed ID
in [--from, --until), ICT. Read progress through --through (exclusive),
including any supplied trailing record on that same build. Input is a bus
JSONL file or a tree of per-topic files, optionally gzip with any suffix.
"""
import argparse
import base64
from collections import Counter, defaultdict
from datetime import datetime, timedelta, timezone
import gzip
import json
from pathlib import Path
import zlib

ICT = timezone(timedelta(hours=7))
Q, P = "act/request", "act/progress"
ENDS = ("done", "failed", "stopped")
# No RobotOutcome for these (Bus every_ask.py at f08a075248).
EXEMPT = {"feel", "note", "withdraw", "stop", "intention", "search"}
KINDS = EXEMPT | {"act", "body", "light", "timer", "skill", "task", "talk", "call"}
FROM = set("thought attention expression talk app computer skill gate agent part program".split())


def time_ms(text):
    return int(datetime.strptime(text, "%Y-%m-%dT%H:%M").replace(tzinfo=ICT).timestamp() * 1000)


def clock(ms):
    return datetime.fromtimestamp(ms / 1000, ICT).isoformat(timespec="milliseconds")


def events(path, issues):
    with path.open("rb") as raw:
        stream = gzip.GzipFile(fileobj=raw) if raw.peek(2)[:2] == b"\x1f\x8b" else raw
        try:
            for line in stream:
                if not line.strip():
                    continue
                # Skip unrelated payloads in mixed bus files before decoding.
                if b'act/' not in line and b'declaration' not in line and b'\\/' not in line:
                    continue
                try:
                    record = json.loads(line)
                    if "declaration" in record:
                        if record.get("topic") and record["topic"] not in (Q, P):
                            return
                        continue
                    if "header" in record:
                        h = record["header"]
                        topic = h["topic"]
                        if topic not in (Q, P):
                            continue
                        at = h["at_unix_ms"]
                        key = (topic, h["source"], h["boot"], h["seq"])
                        b = json.loads(base64.b64decode(record["payload_b64"]))
                    else:
                        topic = record.get("t", record.get("topic"))
                        if topic not in (Q, P):
                            continue
                        at, b = record["at"], record["b"]
                        if isinstance(b, str):
                            b = json.loads(b)
                        key = None
                    if not isinstance(at, (int, float)) or not isinstance(b, dict) or not isinstance(b.get("id"), str) or not b["id"]:
                        raise ValueError
                    yield at, topic, b, key
                except (AttributeError, ValueError, TypeError, KeyError):
                    issues["unreadable rows"] += 1
        except (EOFError, gzip.BadGzipFile, zlib.error):
            issues["incomplete archives"] += 1


def load(names, until, start=0):
    issues, rows, seen = Counter(), [], {}
    paths = {item.resolve() for name in names
             for item in ([name] if name.is_file() else
                          [p for p in name.rglob("*") if p.name.endswith((".jsonl", ".jsonl.gz"))])}
    for path in sorted(paths):
        for at, topic, b, key in events(path, issues):
            if at >= until:
                continue
            if key is not None:
                if key in seen:
                    issues["repeated capture" if seen[key] == (at, b) else "sequence collision"] += 1
                    continue
                seen[key] = at, b
            elif at >= start:
                issues["rows without writer sequences"] += 1
            rows.append((at, topic, b))
    numbers = defaultdict(list)
    for (*writer, seq), (at, _) in seen.items():
        if start <= at < until:
            numbers[tuple(writer)].append(seq)
    for (topic, _, _), seqs in numbers.items():
        missing = max(seqs) - min(seqs) + 1 - len(seqs)
        if missing:
            issues[topic + " sequence holes"] += missing
    # Without writer sequence numbers we cannot distinguish copies from
    # true double ends. Never erase them by matching payloads or times.
    return sorted(rows, key=lambda r: r[0]), issues


def group(body):
    kind = (body.get("action") or {}).get("kind")
    source = body.get("from")
    return source if source in FROM else "other", kind if kind in KINDS else "other"


def analyze(rows, start, until):
    requests, progress = defaultdict(list), defaultdict(list)
    for at, topic, b in rows:
        (requests if topic == Q else progress)[b["id"]].append((at, b))
    excluded, counts, details = Counter(), defaultdict(Counter), []
    for key, asks in requests.items():
        at, first = asks[0]
        if not start <= at < until:
            continue
        who, kind = group(first)
        changes = progress.get(key, [])
        if kind in EXEMPT or (kind == "light" and first.get("cause") == "feeling"):
            excluded["feeling-light" if kind == "light" else kind] += 1
            continue
        row = counts[who, kind]
        row["ids"] += 1
        row["retries"] += len(asks) - 1
        flags = []
        if any(group(b) != (who, kind) or first.get("action") != b.get("action") for _, b in asks[1:]):
            flags.append("request-conflict")
        if "other" in (who, kind):
            flags.append("unknown-request")
        statuses = Counter(b.get("status") for _, b in changes)
        starts = statuses["started"]
        row["waited"] += bool(statuses["waits"])
        row["started"] += bool(starts)
        ends = [(t, b) for t, b in changes if b.get("status") in ENDS]
        if set(statuses) - {"started", "waits", *ENDS}:
            flags.append("unknown-progress")
        if starts > 1:
            flags.append("double-start")
        stamps = [b.get("at_us") for _, b in changes]
        if stamps and all(isinstance(s, int) for s in stamps):
            ordered = sorted(changes, key=lambda e: e[1]["at_us"])
            if first.get("at_us", 0) > ordered[0][1]["at_us"]:
                flags.append("progress-before-request")
            if ends and ordered[-1][1].get("status") not in ENDS:
                flags.append("progress-after-end")
        if len(ends) != 1:
            result = "multiple" if ends else "unresolved"
            flags.append(result)
        else:
            end_at, end = ends[0]
            result = end["status"]
            if result == "failed" and end.get("why") in ("not_known", "uncertain"):
                result = "uncertain"
            if not end.get("began", True):
                row["never-began"] += 1
                if starts:
                    flags.append("started-and-not-begun")
            row["after-window"] += end_at >= until
        row[result] += 1
        if flags:
            row["flagged"] += 1
        details.append((at, who, kind, len(asks), statuses["waits"], starts, len(ends),
                        result, ends[0][0] if ends else None, ",".join(flags) or "-"))
    separate = sum(key not in requests and start <= events[0][0] < until for key, events in progress.items())
    return counts, excluded, separate, details


def report(rows, issues, start, until, all_rows=False):
    for topic in (Q, P):
        times = [at for at, t, _ in rows if t == topic]
        print(topic, len(times), clock(min(times)) if times else "-", clock(max(times)) if times else "-")
    print("input notes", dict(issues))
    if not all(any(t == topic and start <= at for at, t, _ in rows) for topic in (P, Q)):
        print("INCOMPLETE: one or both topics absent during the observation")
    counts, excluded, separate, details = analyze(rows, start, until)
    print("exempt IDs", dict(excluded), "progress-only IDs (may be internal)", separate)
    fields = "ids retries waited started done failed uncertain stopped never-began unresolved multiple after-window flagged".split()
    print("from kind", *fields)
    total = Counter()
    for (who, kind), row in sorted(counts.items()):
        print(who, kind, *(row[k] for k in fields))
        total.update(row)
    print("total all", *(total[k] for k in fields))
    print("exactly one end", total["ids"] - total["unresolved"] - total["multiple"], "of", total["ids"])
    print("row request-time from kind sends waits starts ends result first-end-time flags")
    for n, (at, who, kind, sends, waits, starts, ends, result, end, flags) in enumerate(details, 1):
        if all_rows or flags != "-":
            print(n, clock(at), who, kind, sends, waits, starts, ends, result,
                  clock(end) if end is not None else "-", flags)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("records", nargs="+", type=Path)
    parser.add_argument("--from", dest="start", type=time_ms, required=True)
    parser.add_argument("--until", type=time_ms, required=True)
    parser.add_argument("--through", type=time_ms)
    parser.add_argument("--all", action="store_true", help="print each request ID as an anonymous row")
    parser.add_argument("--build", required=True)
    args = parser.parse_args()
    if not args.start < args.until <= (args.through or args.until):
        parser.error("need from < until <= through")
    print("build", args.build, "request window", clock(args.start), "to", clock(args.until),
          "progress through", clock(args.through or args.until))
    report(*load(args.records, args.through or args.until, args.start), args.start, args.until, args.all)
