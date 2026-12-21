#!/usr/bin/env python3
"""The real calls on a test lamp, as times only: the positives for the next name model (the PM's
16:12 backlog on #11258, 21 Dec: the next wake candidate, with real calls as positives).

    wake_positives.py --tally TALLY.jsonl [--tally ...] [--live OUT ...] --from WHEN --to WHEN [--json]

--tally: the reads wake_day.py kept every 5 minutes (`wake_day.py ... --tally FILE`). --live: the live
test's output folders. --from and --to: the recording's hours, Unix seconds or ISO 8601 with its offset.

A real call is:
- a line the voice let out as a call, or took as the name alone (`person`): it begins where the
  line's speech began (the voice's own line at the confirming moment); the call is its opening;
- a call the voice found partway into a line (`partway`): it begins at the best hearing in the line
  up to when the voice knew it (the 2.5 s before then if none), and its line isn't listed again;
- a line the live test played (`played`), when its bench kept play times.
A call inside a live pass that kept no play times is the bench's, not a person's (`pass`).

For each, the best hearing of the installed pai-name that began within the call's first CALL_S
(from LEAD_S before it): `bar` (heard), `near` (0.5 up to the bar) or `missed`. The missed and near
ones are what the played sets don't show. Times are Unix ms on the lamp's clock (cut the recording by
each frame's wall-clock time, never at_us); a call whose line's start wasn't logged is listed with no
start and can't be cut.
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
LEAD_S = 0.5
CALL_S = 2.5  # attention::HEY_AT_THE_START_US: the call opens a line within its first 2.5 s
LINE_BEFORE_CALLED_S = 180  # a line began at most this long before it was let out


def calls(reads, folders, from_ms, to_ms):
    """[{start_ms, end_ms, source, class, score, request}] of the real calls in [from_ms, to_ms)."""
    ev = side.merge(reads)
    starts = ev.get("line_starts", [])
    out = []
    near_s = LINE_BEFORE_CALLED_S * 1000
    partway = ev.get("calls_partway", [])
    for at, request in ev.get("lines_called", []):
        # A line with a partway call is listed from the call. Request numbers start again when the voice
        # restarts, so the partway call must be the same line's: its number, and within the same minutes.
        if any(r == request and abs(at - p_at) <= near_s for p_at, r, _into in partway):
            continue
        mine = [s for s, r, _speech, dropped in starts
                if r == request and at - LINE_BEFORE_CALLED_S * 1000 <= s <= at and dropped == 0]
        out.append({"start_ms": max(mine) if mine else None, "source": "person", "request": request, "at_ms": at})
    lead, length = LEAD_S * 1000, CALL_S * 1000
    for at, request, into in partway:
        # The voice says how far into the line the call came when it knew (quiet_line.rs: now less the
        # line's start), so at - into is the line's start, and the call is the hearing that made it one:
        # the best in the line up to then, or the 2.5 s before it when none was.
        a, b = at - into - lead, at + lead
        best = max([(1, s, t) for t, s in ev["wakes"] if a <= t <= b]
                   + [(0, s, t) for t, s in ev["nears"] if a <= t <= b], default=None)
        start = best[2] if best else at - length
        out.append({"start_ms": start, "end_ms": start + length, "source": "partway", "request": request,
                    "at_ms": at, "line_start_ms": at - into})
    for p in wake_day.played_calls(folders, from_ms, to_ms):
        out.append({"start_ms": p["start_ms"], "end_ms": p["end_ms"], "source": "played", "request": None,
                    "at_ms": p["start_ms"]})
    holes = wake_day.void_spans(folders)
    played = [c for c in out if c["source"] == "played"]
    kept = []
    for c in sorted(out, key=lambda c: c["at_ms"]):
        if not from_ms <= c["at_ms"] < to_ms:
            continue
        start = c["start_ms"]
        if start is not None and c["source"] != "played":
            # A line the voice took as a call over a played call is the played call, listed once.
            if any(p["start_ms"] - lead <= start <= p["end_ms"] for p in played):
                continue
            if any(a <= start < b for a, b in holes):
                c["source"] = "pass"
        if start is None:
            c.update({"end_ms": None, "class": "no_start", "score": None})
            kept.append(c)
            continue
        c.setdefault("end_ms", start + length)
        a, b = start - lead, c["end_ms"]
        heard = [s for t, s in ev["wakes"] if a <= t <= b]
        near = [s for t, s in ev["nears"] if a <= t <= b]
        if heard:
            c.update({"class": "bar", "score": max(heard)})
        elif near:
            c.update({"class": "near", "score": max(near)})
        else:
            c.update({"class": "missed", "score": None})
        kept.append(c)
    return kept


def counts(found):
    out = {}
    for c in found:
        row = out.setdefault(c["source"], {})
        row[c["class"]] = row.get(c["class"], 0) + 1
    return out


def stamp(ms):
    return datetime.datetime.fromtimestamp(ms / 1000).isoformat(timespec="seconds") if ms else "-"


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--tally", action="append", required=True)
    p.add_argument("--live", action="append", default=[])
    p.add_argument("--from", dest="from_", required=True)
    p.add_argument("--to", required=True)
    p.add_argument("--json", action="store_true")
    args = p.parse_args(argv)
    try:
        from_ms, to_ms = wake_day.when(args.from_), wake_day.when(args.to)
    except ValueError as e:
        p.error(str(e))
    reads = [r for path in args.tally for r in wake_day.read_tally(path)]
    found = calls(reads, args.live, from_ms, to_ms)
    summary = {"from_ms": from_ms, "to_ms": to_ms, "calls": len(found), "by_source_and_class": counts(found)}
    if args.json:
        print(json.dumps(dict(summary, found=found)))
        return 0
    print("# real calls: start_ms\tend_ms\tstart\tsource\tclass\tscore\trequest")
    for c in found:
        print("%s\t%s\t%s\t%s\t%s\t%s\t%s" % (
            "%d" % c["start_ms"] if c["start_ms"] is not None else "-", "%d" % c["end_ms"] if c["end_ms"] is not None else "-",
            stamp(c["start_ms"]), c["source"], c["class"],
            "%.3f" % c["score"] if c["score"] is not None else "-", c["request"] if c["request"] is not None else "-"))
    print("# %s" % json.dumps(summary))
    return 0


if __name__ == "__main__":
    sys.exit(main())
