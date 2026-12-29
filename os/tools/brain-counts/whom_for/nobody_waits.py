#!/usr/bin/env python3
"""P4 #13165, 8189963561. How many lines could a Nobody have cost?

    nobody_waits.py BUS... [--journal JOURNAL...] [--earlier]
    nobody_waits.py --test

One lamp and build, a sorted day bus or one played folder per run. --earlier
is for 9f9ff6e4af (only ANSWERS); default bdf4432363 (also TALKS_ON).
Count distinct settled lines, not verdict messages. 'Open' means the latest
fresh world was open at a worded pause or final up to the settled verdict.
If several readings qualify, count the line once, even if only one was open.

A candidate had a reason to ask answers_it in the recorded history. The bus
doesn't show the exact world read, so_far, stop or suppression during speech.
The journal says when the second ask was abandoned without a word, but not
which line it belonged to or whether the missing answer would have been yes.
Even a unique time overlap is a lead only. No words, IDs or times printed.
"""
import argparse
from collections import Counter, defaultdict
from datetime import datetime
import gzip
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pause_question as pq

TOPICS = (*pq.TOPICS, "call/verdict", "voice/line")
JUDGE = re.compile(r"pai-call: line (\S+) was said to: (\w+) \(asked, (\d+) ms\)")
DROPPED = re.compile(r"pai-mind: an ask was given up at (\d+) ms, without a word yet: whether it was answered,")


def daily(events, counts, earlier=False):
    world, previous = (None, {}), 0
    samples, settled, replies = defaultdict(list), {}, set()
    for at, topic, b in events:
        if at < previous:
            raise ValueError("unordered bus")
        previous = at
        if topic == "world/state":
            world = at, b
            counts["states"] += 1
            continue
        if topic == "voice/line":
            if b.get("source") == "reply" and b.get("answers"):
                replies.add(b["answers"])
            continue
        key = b.get("line")
        if not key:
            continue
        if topic == "call/verdict":
            if b.get("settled"):
                settled[key] = at, b
            continue
        if b.get("since_name") or not (b.get("final") or b.get("until_us") is not None):
            continue
        counts["reports"] += 1
        if not b.get("words") or b.get("care") or b.get("harm"):
            continue
        opened, wait = pq.context(world, at, b)
        if opened and earlier:
            # The old build asks about its last question only, even in an open talk.
            _, wait = pq.context((world[0], dict(world[1], conversation_open=False)), at, b)
        samples[key].append((at, opened, wait[0] if wait else None))

    candidates = set()
    counts["settled"] = len(settled)
    for key, (at, verdict) in settled.items():
        if (verdict.get("called") or {}).get("open") is not False or verdict.get("kind"):
            continue
        counts["let go"] += 1
        if not verdict.get("said_to"):
            counts["no target"] += 1
        if verdict.get("said_to") != "nobody":
            continue
        counts["Nobody"] += 1
        if key in replies:
            counts["reply recorded"] += 1
            continue
        seen = [(o, w) for t, o, w in samples[key] if t <= at]
        open_kinds = {w for o, w in seen if o}
        if not seen:
            counts["no worded report"] += 1
        elif not open_kinds:
            counts["unknown state" if any(o is None for o, _ in seen) else "closed"] += 1
        else:
            counts["open"] += 1
            if any(o is False for o, _ in seen):
                counts["also closed"] += 1
            possible = open_kinds & {pq.ASK, pq.TALK}
            if possible:
                candidates.add(key)
                counts["both kinds" if len(possible) == 2 else next(iter(possible))] += 1
            elif None in open_kinds or any(o is None for o, _ in seen):
                counts["incomplete context"] += 1
            else:
                counts["no question"] += 1
    counts["candidates"] = len(candidates)
    return candidates


def journal(lines, candidates, counts):
    intervals, dropped = [], []
    for line in lines:
        who, drop = JUDGE.search(line), DROPPED.search(line)
        if not who and not drop:
            continue
        stamp = line.split()[0]
        try:
            end = float(stamp)*1000 if re.fullmatch(r"\d+\.\d+", stamp) else datetime.fromisoformat(stamp).timestamp()*1000
        except ValueError:
            counts["unknown timestamp"] += 1
            continue
        if who:
            intervals.append((end-int(who[3]), end, who[1], who[2]))
        else:
            dropped.append((end-int(drop[1]), end))
    counts["judge replies"] = len(intervals)
    counts["abandoned asks"] = len(dropped)
    known = {key for _, _, key, to in intervals if to == "Nobody"} & candidates
    counts["Nobody in journal"] = len(known)
    alone, shared = set(), set()
    for start, end in dropped:
        overlap = [(key, to) for a, b, key, to in intervals if a <= end and b >= start]
        hit = {key for key, to in overlap if key in known and to == "Nobody"}
        (alone if len(overlap) == 1 else shared).update(hit)
    counts["sole overlap"] = len(alone)
    counts["ambiguous only"] = len(shared - alone)
    counts["no recorded overlap"] = len(known - shared - alone)


def logs(paths):
    for name in paths:
        with (gzip.open if name.endswith(".gz") else open)(name, "rt", errors="replace") as f:
            yield from f


def show(c, with_log):
    groups = [
        ("states", "reports", "bad rows", "settled", "let go", "no target"),
        ("Nobody", "reply recorded", "no worded report", "closed", "unknown state", "open"),
        ("also closed", "incomplete context", "no question", "candidates"),
        (pq.ASK, pq.TALK, "both kinds"),
    ]
    if with_log:
        groups.extend([("judge replies", "abandoned asks", "unknown timestamp"),
                       ("Nobody in journal", "sole overlap", "ambiguous only", "no recorded overlap")])
    for group in groups:
        print(" | ".join(f"{k}: {c[k]}" for k in group))
    print("Abandoned or late yes by line: not identifiable. Overlap counts are leads only.")
    if with_log and not c["judge replies"]:
        print("No timed judge entries. Check journal coverage before interpreting any overlaps.")


def test():
    if not __debug__:
        sys.exit("Run controls without -O")
    original = dict(n=1, at_us=1, ref="x", heard=dict(words="Synthetic."))
    answer = dict(n=2, at_us=2, ref="y", said=dict(text="Example.", answers="x"))
    entries = [original, answer]

    def world(at, opened=True, history=entries):
        return at, "world/state", dict(conversation_open=opened, happened={"entries": history})

    def heard(at, **kw):
        line = dict(line="z", start_us=3, words="Next.", final=True)
        return at, "hearing/line", dict(line, **kw)

    def verdict(**kw):
        v = dict(line="z", settled=True, called={"open": False}, said_to="nobody")
        return 5000, "call/verdict", dict(v, **kw)

    base = [world(1), heard(2), verdict()]
    assert daily(base, Counter()) == {"z"}
    assert not daily(base, Counter(), earlier=True)
    question = [dict(answer, said={"text": "More?"})]
    assert daily([world(1, True, question), heard(2), verdict()], Counter(), earlier=True) == {"z"}
    for v in (verdict(settled=False), verdict(said_to="person"), verdict(said_to="not_known"),
              verdict(called={"open": True}), verdict(kind="stop")):
        prefix = base if v[2]["settled"] else base[:2]
        assert not daily(prefix + [v], Counter())
    reply = (5300, "voice/line", dict(source="reply", answers="z"))
    assert not daily(base + [reply], Counter())
    for rows, why in [
        ([world(1, False), heard(2)], "closed"),
        ([world(1), heard(4999)], "unknown state"),
        ([world(1), heard(2, since_name=True)], "no worded report"),
        ([world(1, True, None), heard(2)], "incomplete context"),
        ([world(1, True, []), heard(2)], "no question"),
    ]:
        c = Counter()
        assert not daily(rows+[verdict()], c) and c[why] == 1
    c = Counter()
    assert daily([world(1), heard(2, final=False, until_us=4), world(3, False),
                  heard(4), verdict(), verdict()], c) == {"z"}
    assert c["also closed"] == c["settled"] == c["candidates"] == 1
    ask = "100.100 pai-call: line z was said to: Nobody (asked, 100 ms)"
    drop = "100.105 pai-mind: an ask was given up at 95 ms, without a word yet: whether it was answered, told"
    for extra, key in [([], "sole overlap"), ([ask.replace("line z", "line q")], "ambiguous only")]:
        c = Counter()
        journal([ask, drop, drop]+extra, {"z"}, c)
        assert c[key] == 1 and c["abandoned asks"] == 2
    print("OK: build, history, repeats, target, timing and ambiguity controls")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bus", nargs="*")
    parser.add_argument("--journal", nargs="+")
    parser.add_argument("--earlier", action="store_true")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    if not args.bus:
        parser.error("give the sorted bus before --journal")
    c = Counter()
    try:
        candidates = daily(pq.rows(args.bus, c, TOPICS), c, args.earlier)
        if args.journal:
            journal(logs(args.journal), candidates, c)
    except (ValueError, TypeError, AttributeError, OSError, EOFError):
        sys.exit("Unreadable or unordered input. Use one lamp's sorted bus and matching journal.")
    print("Earlier question only" if args.earlier else "Both question types")
    show(c, bool(args.journal))
    if not min(c["states"], c["reports"], c["settled"]) or (c["let go"] and c["no target"] == c["let go"]):
        sys.exit("Insufficient coverage. Check world/state, hearing/line and settled call/verdict with said_to.")


if __name__ == "__main__":
    main()
