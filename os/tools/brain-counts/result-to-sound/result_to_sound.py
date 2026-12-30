"""For one controlled list on the lamp, once on each build. No transcripts.

python3 -IB result_to_sound.py --before PLAY [--after PLAY] --day DAY... [--typed N]

PLAY is bus.jsonl[.gz] or its folder. DAY is a matching day.*.jsonl[.gz]
or its folder. Give both sets of day files together. Use --typed only for
the SAME ordered list of N typed requests in each play. Without it the two
distributions stand separately. Use a separate invocation per list.
Omit --after to check coverage before the second play.

Lamp microseconds only. Origin = final result logged by the decision, after
the whole batch returns. Endpoint = bounds of the first nonzero speaker
block inside the first phrase. It approximates onset, not word recognition.
An answer already sounding, including a spoken lead-in, isn't a new start.
"""
import argparse
import base64
from collections import Counter, defaultdict
import gzip
import json
from pathlib import Path
from statistics import median


def rows(path):
    with path.open("rb") as raw:
        stream = gzip.GzipFile(fileobj=raw) if raw.peek(2)[:2] == b"\x1f\x8b" else raw
        for line in stream:
            if line.strip():
                yield json.loads(line)


def bus_path(path):
    if path.is_dir():
        plain = path / "bus.jsonl"
        return plain if plain.is_file() else path / "bus.jsonl.gz"
    return path


def messages(path):
    topics = {"hearing/line", "voice/line", "voice/saying", "speaker/played"}
    for row in rows(bus_path(path)):
        topic = (row.get("header") or {}).get("topic") or row.get("t") or row.get("topic")
        if topic in topics:
            body = row.get("b", row.get("body"))
            if "payload_b64" in row:
                body = base64.b64decode(row["payload_b64"])
            yield topic, body if isinstance(body, dict) else json.loads(body)


def records(paths):
    files = set()
    for path in paths:
        if path.is_dir():
            files.update(p for p in path.glob("day.*") if p.name.endswith((".jsonl", ".jsonl.gz")))
        else:
            files.add(path)
    if not files:
        raise ValueError
    for path in sorted(files):
        yield from rows(path)


def private(r):
    return any(r.get(k) for k in ("withheld", "private_read", "care", "scope"))


def first(phrases, blocks):
    # A repeated start at another sample may be a retry. Do not move the clock.
    starts = {lo for lo, _ in phrases}
    ends = {hi for _, hi in phrases if hi is not None}
    if len(starts) != 1 or len(ends) != 1:
        return "unclear-phrase"
    start, end = starts.pop(), ends.pop()
    cursor = start
    # A conflicting duplicate can otherwise make the answer depend on set order.
    if len({(b[0], b[1]) for b in blocks}) != len(blocks):
        return "unclear-samples"
    for lo, hi, level, begin, finish in sorted(blocks, key=lambda b: b[:2]):
        if hi <= start or hi == lo:
            continue
        if lo != cursor or not isinstance(level, (int, float)) or not 0 <= level <= 1:
            return "unclear-samples"
        if level:
            if hi > end or not isinstance(begin, int) or not isinstance(finish, int) or finish <= begin:
                return "unclear-block"
            return begin, finish
        if hi >= end:
            return "silent-phrase"
        cursor = hi
    return "missing-samples"


def play(bus, day, typed=None):
    lines, voices = {}, defaultdict(set)
    phrases, blocks = defaultdict(set), defaultdict(set)
    hidden, cut = set(), set()
    for topic, b in bus:
        if topic == "hearing/line":
            key = b.get("line")
            if key and b.get("final") and (not typed or key.startswith("typed-")
                    or b.get("opened") == "typed" or (b.get("called") or {}).get("why") == "typed"):
                lines.setdefault(key, None)
                if private(b):
                    hidden.add(key)
        elif topic == "voice/line" and b.get("answers"):
            key, ask = b["answers"], b.get("ask")
            voices[key].add(ask)
            if private(b) or b.get("own"):
                hidden.add(key)
            if b.get("cut"):
                cut.add(key)
        elif topic == "voice/saying":
            if private(b):
                hidden.add(b["of"])
            if b["at"] == 0:
                phrases[b["of"]].add((b["from"], b.get("to")))
        elif topic == "speaker/played" and b.get("of"):
            blocks[b["of"]].add((b["from"], b["to"], b.get("level"),
                                  b.get("start_us"), b.get("end_us")))
    if not lines or typed and len(lines) != typed:
        raise ValueError

    ids, results, ended = defaultdict(set), defaultdict(dict), set()
    for r in day:
        if r.get("by") not in ("mind", "talker"):
            continue
        f = r.get("facts") or r
        key = f.get("cause_id")
        if f.get("cause") != "line" or key not in lines:
            continue
        ids[key].add(r.get("id"))
        if private(r) or private(f):
            hidden.add(key)
        if r.get("what") == "ended":
            ended.add(key)
        if r.get("what") == "result":
            ask, at = f.get("ask"), r.get("at_us")
            if not ask or not isinstance(at, int) or not f.get("call"):
                hidden.add(key)
                continue
            item = (at, f["call"])
            if results[key].setdefault(ask, item) != item:
                hidden.add(key)

    def measure(key):
        if key in hidden:
            return "excluded"
        if not ids[key]:
            return "no-record"
        if len(ids[key]) != 1 or None in ids[key]:
            return "ambiguous-decision"
        if key not in ended:
            return "incomplete-day"
        if not results[key]:
            return "no-result"
        if key in cut:
            return "cut"
        if not voices[key]:
            return "no-voice-link"
        ask = next(iter(ids[key])) + "-s1"
        if voices[key] != {ask} or ask in hidden:
            return "unclear-voice"
        sound = first(phrases[ask], blocks[ask])
        if isinstance(sound, str):
            return sound
        calls = sorted(results[key].values())
        last = calls[-1][0]
        lo, hi = sound
        if hi <= last:
            return "already-speaking"
        if lo < last:
            return "overlaps-result"
        return tuple(c for _, c in calls), lo - last, hi - last

    return [measure(key) for key in lines]


def describe(label, values):
    counts = Counter(v if isinstance(v, str) else "measured" for v in values)
    print(label, len(values), " ".join(f"{k}={n}" for k, n in sorted(counts.items())))
    spans = [v[1:] for v in values if not isinstance(v, str)]
    if spans:
        lower, upper = zip(*spans)
        print(f"  median ms [{median(lower)/1000:.3f}, {median(upper)/1000:.3f}]")


def report(before, after, typed):
    describe("before", before)
    if after is None:
        return
    describe("after", after)
    if typed:
        pairs = []
        for n, (a, b) in enumerate(zip(before, after), 1):
            if isinstance(a, str) or isinstance(b, str):
                pairs.append("incomplete")
            elif a[0] != b[0]:
                pairs.append("different-calls")
            else:
                pairs.append(((), b[1]-a[2], b[2]-a[1]))
                print(f"  {n:02d} ms [{a[1]/1000:.3f}, {a[2]/1000:.3f}]"
                      f" -> [{b[1]/1000:.3f}, {b[2]/1000:.3f}]")
        describe("paired after minus before", pairs)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--before", type=Path, required=True)
    p.add_argument("--after", type=Path)
    p.add_argument("--day", type=Path, nargs="+", required=True)
    p.add_argument("--typed", type=int)
    args = p.parse_args()
    try:
        if args.after and bus_path(args.before).samefile(bus_path(args.after)):
            raise ValueError
        a = play(messages(args.before), records(args.day), args.typed)
        b = play(messages(args.after), records(args.day), args.typed) if args.after else None
        report(a, b, args.typed)
    except (OSError, EOFError, ValueError, KeyError, TypeError, AttributeError, RuntimeError):
        p.exit(1, "Cannot compare. Check the two plays, day files, schema and typed count.\n")


if __name__ == "__main__":
    main()
