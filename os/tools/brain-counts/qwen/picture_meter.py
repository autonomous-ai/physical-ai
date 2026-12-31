#!/usr/bin/env python3
r"""Measure Qwen picture traffic from the lamp's private day record. No network.

    python3 -B picture_meter.py --old OLD_SHA 2026-12-30T18:00 2026-12-30T19:00 OLD_RECORD \
        --new NEW_SHA 2026-12-30T19:20 2026-12-30T20:20 NEW_RECORD

Times in ICT, start inclusive and end exclusive. Supply a separate complete
recording for each build, including both boundaries. Use --old alone for
a baseline. Rates use the declared play duration, including idle periods.

day_rows::given stores the sum of the newest message's image URL lengths
divided by 1024, rounded down per request. These KiB measure encoded URLs, including their prefixes. Each first ask counts even if abandoned. Retries under round 2 in
fits.rs have no picture field. Other vision jobs have no stream ask row.
The journal counts at completion and has no join key, so never match by
nearest time or add journal counts to recorded starts.
"""
import argparse
from collections import Counter
from dataclasses import dataclass, field
from datetime import datetime, timedelta, timezone
import gzip
import json
import lzma
from pathlib import Path
import re
import sys
import zlib

ICT = timezone(timedelta(hours=7))
STEP = "a step"
QUESTIONS = {"clock": STEP, "change": STEP, "skills": "whether a skill fits",
             "once": "whether what they wait for is so"}


# What a build may write down of its own small questions: a look, and since 31 December how somebody near seems (`face.rs`).
LOOKS = ("look", "face")


@dataclass
class Sample:
    start: int
    end: int
    first: int = None
    last: int = None
    hours: set = field(default_factory=set)
    asks: Counter = field(default_factory=Counter)
    sizes: Counter = field(default_factory=Counter)
    missing: Counter = field(default_factory=Counter)
    causes: Counter = field(default_factory=Counter)
    outcomes: dict = field(default_factory=dict)
    skill_bytes: Counter = field(default_factory=Counter)
    retries: Counter = field(default_factory=Counter)
    audit: Counter = field(default_factory=Counter)

    def rate(self, total):
        return total * 3_600_000 / (self.end - self.start)

    def covers(self):
        return self.first is not None and self.first <= self.start and self.last >= self.end

    def usable(self):
        excluded = ("bad rows", "bad asks", "unknown model", "other cause",
                    "conflicts", "no stream asks", "empty hours")
        return self.covers() and not any(self.audit[k] for k in excluded)


def records(folder, audit):
    paths = sorted(Path(folder).glob("day.*.jsonl*"))
    if not paths:
        raise ValueError("No day records")
    for path in paths:
        with path.open("rb") as raw:
            first = raw.peek(6)[:6]
            source = gzip.GzipFile(fileobj=raw) if first[:2] == b"\x1f\x8b" else lzma.open(raw) if first == b"\xfd7zXZ\0" else raw
            with source:
                for line in source:
                    try:
                        row = json.loads(line)
                    except (ValueError, UnicodeError):
                        row = None
                    if not isinstance(row, dict):
                        audit["bad rows"] += 1
                        continue
                    if row.get("what") == "part":
                        yield row
                        continue
                    if type(row.get("at_ms")) is not int:
                        if row.get("by") == "stream" and row.get("what") == "asked":
                            audit["bad asks"] += 1
                        continue
                    yield row


def encoded(value):
    return len(json.dumps(value, ensure_ascii=False, separators=(",", ":")).encode())


def skill_sizes(row):
    """fits::asked has exactly two text messages. Store sizes and part keys only."""
    words = row.get("words")
    messages = words.get("messages") if isinstance(words, dict) else None
    if not isinstance(messages, list) or len(messages) != 2:
        return None
    sizes = []
    for role, msg in zip(("system", "user"), messages):
        if not isinstance(msg, dict) or msg.get("role") != role:
            return None
        value = msg.get("content")
        if isinstance(value, str):
            sizes.append(encoded(value))
        elif isinstance(value, dict) and isinstance(value.get("part"), str):
            sizes.append(value["part"])
        else:
            return None
    return sizes


# As in model::sized, each serialized message counts once, without list brackets.
SKILL_BASE = sum(encoded({"role": role, "content": ""}) - 2 for role in ("system", "user"))


def read_record(folder, start_ms, end_ms):
    """Read measurements only. Retain no text, frames or per-person data."""
    if end_ms <= start_ms:
        raise ValueError("End must follow start")
    result = Sample(start_ms, end_ms)
    seen, parts, sizes, ends = {}, {}, {}, {}
    earlier_skills = {}
    for row in records(folder, result.audit):
        if row.get("what") == "part":
            if isinstance(row.get("is"), str) and isinstance(row.get("text"), str):
                parts[row["is"]] = encoded(row["text"])
            continue
        at = row["at_ms"]
        if result.first is None or at < result.first:
            result.first = at
        if result.last is None or at > result.last:
            result.last = at
        # Join by request id even if its answer came after the end or in an earlier file.
        if row.get("by") == "stream" and row.get("what") == "answered" and at >= start_ms:
            key, facts = row.get("id"), row.get("facts")
            if isinstance(key, str) and isinstance(facts, dict) and facts.get("round", 1) == 1:
                ended = facts.get("ended")
                state = (ended if ended in ("whole", "failed") else
                         "other end" if ended else "unknown end")
                if key in ends and ends[key] != state:
                    result.audit["conflicts"] += 1
                ends[key] = state
        # Round two carries only an id and round. Its first question may be
        # before the window, or in another file encountered later.
        if at < start_ms and row.get("by") == "stream" and row.get("what") == "asked":
            facts, key = row.get("facts"), row.get("id")
            if (isinstance(key, str) and isinstance(facts, dict)
                    and facts.get("round") == 1 and facts.get("cause") == "skills"):
                earlier_skills[key] = facts.get("model")
        if not start_ms <= at < end_ms:
            continue
        result.hours.add(at // 3_600_000)
        if row.get("by") != "stream" or row.get("what") != "asked":
            continue
        facts = row.get("facts")
        key = row.get("id")
        if not isinstance(facts, dict) or not isinstance(key, str) or not key or type(facts.get("round")) is not int:
            result.audit["bad asks"] += 1
            continue
        turn = facts["round"]
        size = facts.get("pictures_kb")
        if type(size) is not int or size < 0:
            size = None
        model = facts.get("model")
        cause = facts.get("cause")
        if cause in LOOKS:
            # The door's build writes each look down as well (30 Dec). The journal has them on every build, by "what it sees": counted there, or one build would have them twice and the other not.
            result.audit["looks, by the journal"] += 1
            continue
        if not isinstance(cause, str) or cause not in QUESTIONS:
            cause = "other cause"
        service = ("unknown model" if not isinstance(model, str) or not model.strip() else
                   "Qwen" if "qwen" in model.lower() else "other model")
        signature = (at, cause, service, size)
        if (key, turn) in seen:
            result.audit["duplicates" if seen[key, turn] == signature else "conflicts"] += 1
            continue
        seen[key, turn] = signature
        if turn <= 0:
            result.audit["bad asks"] += 1
            continue
        if cause == "skills" or turn == 2:
            sizes[key, turn] = skill_sizes(row)
        if turn != 1:
            result.audit["other rounds"] += 1
            continue
        if service != "Qwen" or cause == "other cause":
            result.audit[service if service != "Qwen" else cause] += 1
            continue
        name = QUESTIONS[cause]
        result.asks[name] += 1
        result.causes[cause] += 1
        if size is None:
            result.missing[name] += 1
        else:
            result.sizes[name] += size
    for (key, turn), (_, cause, service, _) in seen.items():
        if turn == 2:
            parent = seen.get((key, 1))
            if parent is None:
                model = earlier_skills.get(key)
                if not isinstance(model, str) or not model.strip():
                    result.audit["bad asks"] += 1
                    continue
                if "qwen" not in model.lower():
                    continue
            elif parent[1] != "skills" or parent[2] != "Qwen":
                continue
            name = QUESTIONS["skills"]
            result.retries[name] += 1
        elif turn == 1 and service == "Qwen" and cause in QUESTIONS:
            name = QUESTIONS[cause]
        else:
            continue
        state = ends.get(key, "unmatched")
        if turn == 1:
            result.outcomes.setdefault(name, Counter())[state] += 1
        if name == QUESTIONS["skills"]:
            values = sizes.get((key, turn))
            lengths = [parts.get(n) if isinstance(n, str) else n for n in (values or [])]
            if len(lengths) != 2 or None in lengths:
                result.skill_bytes["unknown"] += 1
            else:
                result.skill_bytes[state] += SKILL_BASE + sum(lengths)
    expected = (end_ms - 1) // 3_600_000 - start_ms // 3_600_000 + 1
    if expected > len(result.hours):
        result.audit["empty hours"] = expected - len(result.hours)
    if not result.asks and not result.retries:
        result.audit["no stream asks"] += 1
    return result


def image_bound(question, told, lines, image_bytes=None):
    """Journal message bytes containing images. Return (bytes, exactness)."""
    if type(image_bytes) is int and image_bytes >= 0:
        return image_bytes, "exact"
    if question == "where a thing is":
        return told, "upper"
    if question in ("what it sees", "a moment kept", STEP):
        return lines, "upper"
    return None, "unknown"


def time_ms(stamp):
    return int(datetime.strptime(stamp, "%Y-%m-%dT%H:%M").replace(tzinfo=ICT).timestamp() * 1000)


def show_time(at):
    return "-" if at is None else datetime.fromtimestamp(at / 1000, ICT).isoformat(timespec="seconds")


def compare(samples):
    for label, s in samples:
        print(f"{label} | {show_time(s.start)} to {show_time(s.end)} | "
              f"record edges {show_time(s.first)} to {show_time(s.last)} | "
              f"{'edges covered' if s.covers() else 'edges unverified'}")
        print("Audit", dict(s.audit), "Step starts", s.causes["clock"], "clock", s.causes["change"], "change")
    print("| question | build | starts | starts/h | sizes missing | recorded KiB/h | KiB/h saved |")
    print("|---|---|---:|---:|---:|---:|---:|")
    for question in dict.fromkeys(QUESTIONS.values()):
        baseline = None
        for i, (label, s) in enumerate(samples):
            n = s.asks[question]
            available = s.usable() and not s.missing[question]
            rate = s.rate(s.sizes[question])
            saved = "–"
            if available and i == 0:
                baseline = rate
            if available and i and baseline:
                saved = f"{100 * (1 - rate / baseline):+.1f}%"
            size = f"{rate:.1f}" if available else "–"
            print(f"| {question} | {label} | {n} | {s.rate(n):.1f} | {s.missing[question]} | {size} | {saved} |")
    print("| question | build | whole | failed | other end | no known end | second asks |")
    print("|---|---|---:|---:|---:|---:|---:|")
    for label, s in samples:
        for name in sorted(s.outcomes.keys() | s.retries.keys()):
            c = s.outcomes.get(name, Counter())
            print(f"| {name} | {label} | {c['whole']} | {c['failed']} | {c['other end']} | "
                  f"{c['unknown end'] + c['unmatched']} | {s.retries[name]} |")
    for label, s in samples:
        if s.causes["skills"] or s.retries[QUESTIONS["skills"]]:
            b = s.skill_bytes
            total = sum(v for k, v in b.items() if k != "unknown")
            print(f"\n{label} skill checks, recorded message bytes including second asks: "
                  f"{total} known, {b['other end']} on other ends, {b['failed']} failed, "
                  f"{b['unmatched'] + b['unknown end']} without known ends. Missing sizes: {b['unknown']}.\n")
    print("Recorded first asks only. KiB is rounded down per ask. Check continuous capture independently.")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for side in ("old", "new"):
        parser.add_argument("--" + side, nargs=4, required=side == "old", metavar=("SHA", "BEGIN", "END", "RECORD"))
    args = parser.parse_args()
    samples = []
    try:
        for group in (args.old, args.new):
            if group:
                sha, start, end, folder = group
                if not re.fullmatch("[0-9a-f]{7,40}", sha):
                    raise ValueError("Bad SHA")
                samples.append((sha, read_record(folder, time_ms(start), time_ms(end))))
    except (ValueError, OSError, EOFError, zlib.error, lzma.LZMAError):
        parser.error("Check build SHA, ICT timestamps and complete readable day records.")
    compare(samples)
    return int(any(not s.usable() or any(s.missing.values()) for _, s in samples))


if __name__ == "__main__":
    sys.exit(main())
