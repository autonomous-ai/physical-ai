#!/usr/bin/env python3
"""The stretches of a negatives recording that may hold a call, as times only (the PM on #11876,
21 Dec 11:06: the wake retrain's negatives, recorded as mic2/audio on the main test lamp, are
replayed through `pai-name check`, and no stretch that holds a call may count as one).

    wake_exclude.py --tally TALLY.jsonl [--tally ...] --live OUT [--live ...] --from WHEN --to WHEN [--json]

--tally: the reads wake_day.py kept (`wake_day.py ... --tally FILE`, every 5 minutes): pai-name's
hearings and the voice's lines, times and scores only. --live: the live test's output folders.
--from and --to: the recording's hours, Unix seconds or ISO 8601 with its offset.

A stretch is left out when it holds:
- a hearing of the installed pai-name, at its bar or near it (0.5 and over), PAD_S each side of its start;
- a line the voice knew as a call (let out as one, the name alone, or a call found partway in; see
  called_lines);
- a line the live test played, PAD_S each side;
- a live pass that voided after it began playing (its calls kept nowhere): the whole pass;
- an hour the reads didn't cover (the journal had rotated past it, or no read ran): the whole stretch.

Prints the stretches merged, on the lamp's clock in Unix ms (the bus recording's own clock), with
what each holds, and the counts: events of each kind, stretches, and minutes left out and kept.
"""
import argparse
import datetime
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import wake_day  # noqa: E402  (beside this file: the tally, the live passes and wake_side's events)

side = wake_day.side
PAD_S = 10
LINE_BEFORE_S = 40
# A called line's words come back before it is let out; pair them within this.
CALLED_AFTER_HEARD_S = 120


def called_lines(ev):
    """(from, to) of each line the voice knew as a call, to leave out. Request numbers start again at a
    restart, so a call is paired with its own number's line nearest it.
    - let out as a call, or the name alone: from LINE_BEFORE_S before its words came back (logged
      before the verdict) to PAD_S after the verdict;
    - a call found partway into a line: from PAD_S before the line began (the log says how far in) to
      PAD_S after its words came back (logged after), or LINE_BEFORE_S after the call when they never did."""
    near_ms, pad, before = CALLED_AFTER_HEARD_S * 1000, PAD_S * 1000, LINE_BEFORE_S * 1000
    heard = ev.get("lines_heard", [])
    out = []
    for at, request in ev.get("lines_called", []):
        back = [h for h, r in heard if r == request and at - near_ms <= h <= at]
        out.append(((max(back) if back else at) - before, at + pad))
    for at, request, into in ev.get("calls_partway", []):
        back = [h for h, r in heard if r == request and at <= h <= at + near_ms]
        out.append((at - into - pad, (min(back) + pad) if back else at + before))
    return sorted(out)


def stretches(reads, folders, from_ms, to_ms, voids=None, near_pad_s=PAD_S):
    """[(start_ms, end_ms, {why: count})] merged, and the events counted by kind."""
    ev = side.merge(reads)
    pad, raw, counts = PAD_S * 1000, [], {}

    def add(a, b, why):
        a, b = max(a, from_ms), min(b, to_ms)
        counts[why] = counts.get(why, 0) + 1
        if b > a:
            raw.append((a, b, why))

    for began, _ in ev["wakes"]:
        if from_ms - pad <= began < to_ms + pad:
            add(began - pad, began + pad, "heard")
    near_pad = None if near_pad_s is None else near_pad_s * 1000
    for began, _ in ev["nears"] if near_pad is not None else []:
        if from_ms - near_pad <= began < to_ms + near_pad:
            add(began - near_pad, began + near_pad, "near")
    for a, b in called_lines(ev):
        if b > from_ms and a < to_ms:
            add(a, b, "called")
    for p in wake_day.played_calls(folders, from_ms - pad, to_ms + pad):
        add(p["start_ms"] - pad, p["end_ms"] + pad, "played")
    for a, b in (wake_day.void_spans(folders) if voids is None else voids):
        if b > from_ms and a < to_ms:
            add(a, b, "void_pass")
    # The hours no read covered.
    covered = [(a, b) for a, b, _ in wake_day.spans(reads)]
    for a, b in wake_day.without(from_ms, to_ms, covered):
        add(a, b, "not_read")
    raw.sort()
    merged = []
    for a, b, why in raw:
        if merged and a <= merged[-1][1]:
            merged[-1][1] = max(merged[-1][1], b)
            merged[-1][2][why] = merged[-1][2].get(why, 0) + 1
        else:
            merged.append([a, b, {why: 1}])
    return [(a, b, w) for a, b, w in merged], counts


def summary(merged, counts, from_ms, to_ms):
    out_ms = sum(b - a for a, b, _ in merged)
    return {"from_ms": from_ms, "to_ms": to_ms, "events": counts, "stretches": len(merged),
            "minutes_left_out": round(out_ms / 60000, 1), "minutes_kept": round((to_ms - from_ms - out_ms) / 60000, 1)}


def stamp(ms):
    return datetime.datetime.fromtimestamp(ms / 1000).isoformat(timespec="seconds")


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--tally", action="append", required=True)
    p.add_argument("--live", action="append", default=[])
    p.add_argument("--from", dest="from_", required=True)
    p.add_argument("--to", required=True)
    p.add_argument("--near-pad-s", type=float, default=PAD_S,
                   help="seconds each side of a near hearing (default %(default)s; 0 keeps only the hearing's instant)")
    p.add_argument("--bar-only", action="store_true", help="leave near hearings in: only hearings at the bar")
    p.add_argument("--json", action="store_true")
    args = p.parse_args(argv)
    try:
        from_ms, to_ms = wake_day.when(args.from_), wake_day.when(args.to)
    except ValueError as e:
        p.error(str(e))
    reads = [r for path in args.tally for r in wake_day.read_tally(path)]
    merged, counts = stretches(reads, args.live, from_ms, to_ms,
                               near_pad_s=None if args.bar_only else args.near_pad_s)
    s = summary(merged, counts, from_ms, to_ms)
    if args.json:
        print(json.dumps(dict(s, left_out=[[a, b, w] for a, b, w in merged])))
        return 0
    print("# left out of the negatives: start_ms\tend_ms\tstart\tend\twhat it holds")
    for a, b, w in merged:
        print("%d\t%d\t%s\t%s\t%s" % (a, b, stamp(a), stamp(b), ",".join("%s:%d" % kv for kv in sorted(w.items()))))
    print("# %s" % json.dumps(s))
    return 0


if __name__ == "__main__":
    sys.exit(main())
