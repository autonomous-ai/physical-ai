#!/usr/bin/env python3
"""Does the voice say it is waiting when an answer stops and resumes?

    python3 -B -I silent_gaps.py RUN

One played list. Only aggregate counts. A hole as in holes.py, raised to
700 ms: consecutive sample ranges of one ask, on the playback clock. No
level threshold: quiet samples still play. Do not join separate asks.
voice/now reports on change and once a second. A negative requires the
same answer, fresh status and an unbroken sequence through resumption.
"""
from __future__ import annotations

import argparse
import base64
from bisect import bisect_right
from collections import Counter, defaultdict
import gzip
import json
from pathlib import Path
from typing import NamedTuple

GAP_US = 700_000
GOOD_US = 3_000_000  # VoiceNow::GOOD_FOR
TOPICS = ("voice/now", "speaker/played", "act/progress", "mind/decision")


class Now(NamedTuple):
    at: int
    answer: str | None
    silent: bool
    owed: bool
    boot: str | None
    seq: int | None


def metadata(msg):
    """pai-bus record may redeclare a topic midway through a file.
    record-all also has a recording preamble and source notices.
    """
    if set(msg) == {"topic", "declaration"}:
        return isinstance(msg["topic"], str) and isinstance(msg["declaration"], dict)
    if set(msg) == {"recording"}:
        return isinstance(msg["recording"], dict) and msg["recording"].get("format") == 1
    return (set(msg) == {"n", "recv_us", "topic", "notice"}
            and msg["notice"] in ("source_gone", "source_back", "late", "on_time"))


def messages(run):
    """Pipeline's per-topic records. Use the single bus file if unsplit."""
    folder = run / "lamp" if (run / "lamp").is_dir() else run
    files = []
    for topic in TOPICS:
        name = topic.replace("/", "_") + ".jsonl"
        for suffix in ("", ".gz"):
            path = folder / (name + suffix)
            if path.is_file():
                files.append(path)
                break
    if not files:
        files = [p for p in (folder / "bus.jsonl", folder / "bus.jsonl.gz") if p.is_file()][:1]
    if not files:
        raise SystemExit("Missing lamp topic files or bus.jsonl[.gz]")
    for path in files:
        with (gzip.open if path.suffix == ".gz" else open)(path, "rt") as f:
            for raw in f:
                try:
                    msg = json.loads(raw)
                    if not isinstance(msg, dict):
                        raise ValueError
                    if "header" not in msg and metadata(msg):
                        continue
                    header = msg["header"]
                    topic = header["topic"]
                    if topic in TOPICS:
                        body = json.loads(base64.b64decode(msg["payload_b64"], validate=True))
                        if not isinstance(body, dict):
                            raise ValueError
                        yield topic, header, body
                except (ValueError, KeyError, TypeError):
                    raise SystemExit("Unreadable recording. No count.") from None


def follows(a, b):
    return (a.boot is not None and a.boot == b.boot and a.seq is not None
            and b.seq == a.seq + 1 and 0 < b.at - a.at <= GOOD_US)


def classify(now, times, lines, start, end):
    """Intervals are half open. A silent report after onset proves overlap
    only. A stale hold, another answer or a lost report cannot prove a no.
    """
    first = bisect_right(times, start) - 1
    covered = first >= 0
    for i in range(max(first, 0), len(now)):
        cur = now[i]
        if cur.at >= end:
            break
        after = now[i+1] if i+1 < len(now) else None
        continuous = after is not None and follows(cur, after)
        matches = cur.answer in lines and not cur.owed
        if not continuous or not matches:
            covered = False
        if not matches or not cur.silent:
            continue
        if cur.at == start or (cur.at < start and continuous):
            return "held_at_start"
        if start < cur.at < end:
            return "held_later"
    return "no_hold" if covered else "unknown"


def count(records):
    now, blocks = [], defaultdict(list)
    causes, decisions = defaultdict(set), {}
    stats = Counter()
    for topic, h, b in records:
        stats[topic] += 1
        if topic == "voice/now":
            now.append(Now(b["at_us"], b.get("answers"), bool(b.get("silent")),
                           bool(b.get("owed")), h.get("boot"), h.get("seq")))
        elif topic == "speaker/played" and b.get("of") and b["to"] > b["from"]:
            blocks[b["of"]].append((b["start_us"], b["end_us"], b["from"], b["to"]))
        elif topic == "act/progress" and b.get("kind") == "speech" and b.get("cause"):
            causes[b["id"]].add(b["cause"])
        elif topic == "mind/decision":
            if b.get("cause") == "line":
                decisions.setdefault(b["id"], set()).update(
                    line for line in [b.get("cause_id"), *(b.get("also") or [])] if line)
            else:
                decisions[b["id"]] = None

    now.sort(key=lambda n: n.at)
    times = [n.at for n in now]
    answers, interrupted, matched = set(), set(), set()
    for ask, parts in blocks.items():
        parts.sort()
        cause = next(iter(causes[ask])) if len(causes[ask]) == 1 else None
        lines = decisions.get(cause)
        if lines:
            answers.add(cause)
            lo = max(0, bisect_right(times, parts[0][0]) - 1)
            for status in now[lo:bisect_right(times, parts[-1][1])]:
                if status.answer in lines and status.at + GOOD_US > parts[0][0] and not status.owed:
                    matched.add(cause)
                    break
        elif cause not in decisions or lines == set():
            stats["unlinked_asks"] += 1
        for a, b in zip(parts, parts[1:]):
            start, end = a[1], b[0]
            if end - start < GAP_US:
                continue
            if a[3] != b[2]:
                stats["missing_samples"] += 1
            elif not lines:
                stats["other_gaps" if cause in decisions and lines is None else "unlinked_gaps"] += 1
            else:
                interrupted.add(cause)
                stats["gaps"] += 1
                stats[classify(now, times, lines, start, end)] += 1
    stats.update(answers=len(answers), interrupted=len(interrupted), matched=len(matched))
    return stats


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    stats = count(messages(parser.parse_args().run))
    for keys in (TOPICS, ("answers", "matched", "interrupted"),
                 ("gaps", "held_at_start", "held_later", "no_hold", "unknown"),
                 ("unlinked_asks", "unlinked_gaps", "other_gaps", "missing_samples")):
        print(" ".join(f"{k}={stats[k]}" for k in keys))


if __name__ == "__main__":
    main()
