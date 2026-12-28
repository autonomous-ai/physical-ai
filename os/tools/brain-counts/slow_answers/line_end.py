#!/usr/bin/env python3
"""Split among.py's 'line over' on the same answered lines. Run with a bus folder.

Only numbers leave the process. Matching text is a hindsight upper bound, never
a reason to decide someone has finished. All elapsed times below are in ms.
"""
import argparse
import sys
from collections import Counter, defaultdict
from pathlib import Path
from statistics import median

sys.path.insert(0, str(Path(__file__).resolve().parent))
import among
from among import slow


def words(body):
    return " ".join((body.get("words") or "").split())


def inspect(events):
    """Single line, recorder order. Use the first final, never the reread's arrival."""
    end = final = None
    readings, pauses, calls = [], [], []
    for at, topic, b in events:
        if topic == "hearing/turn":
            if b["state"] == "ended" and end is None:
                end = at, b.get("since_us")
            if b["state"] == "pausing":
                pauses.append((at, b["since_us"]))
        elif topic == "hearing/line":
            if b.get("final"):
                if final is None:
                    final = at, b
            elif b.get("until_us") and words(b) and not b.get("since_name"):
                readings.append((at, b))
        elif topic == "call/pause":
            calls.append(b)
    if not final or not end or not end[1] or "for_ms" not in (final[1].get("sound") or {}):
        return None
    sent, line = final
    seen, closed = end
    # line.rs truncates the duration to whole ms. Do not merge adjacent pauses.
    last = line["start_us"] + 1000 * line["sound"]["for_ms"]
    if last > closed:
        return None

    def same(until):
        return last <= until < last + 1000

    result = {"open": (closed - last) / 1000, "read": sent - seen}
    # The recorder and the device have different clocks. Compare only differences
    # within a clock. Allow tied recorder stamps, but never count them as early.
    matching = [b for b in calls if same(b["until_us"]) and b["at_us"] <= closed]
    if matching:
        call = max(matching, key=lambda b: b["at_us"])
        result["finished"] = call["finished"]
        result["after decision"] = (closed - call["at_us"]) / 1000
    else:
        result["finished"] = "unobserved"
    pausing = next((at for at, until in pauses if same(until) and at <= seen), None)
    if pausing is not None:
        result["to pause"] = result["open"] - (seen - pausing)
        result["pause to close"] = seen - pausing
    early = [(at, b) for at, b in readings if at < seen and same(b["until_us"])]
    # Earlier pauses with text are intentional counterexamples to 'end on words'.
    result["more speech"] = len({b["until_us"] for at, b in readings
                                 if at < seen and b["until_us"] < last})
    result["other"] = any(b.get("another_voice") for _, b in readings) or any(
        b.get("theirs") or b.get("others_follow") for b in calls)
    if early:
        at, first = early[0]
        result["words before close"] = seen - at
        result["same first"] = words(first) == words(line)
        result["same last"] = words(early[-1][1]) == words(line)
        result["same settled"] = None
        # A missing better reading isn't evidence that the words stayed the same.
        settled = next((b for _, t, b in events if t == "hearing/line" and b.get("final")
                        and b.get("again") != "coming"), None)
        if settled and settled.get("again") == "better" and words(settled):
            result["same settled"] = words(first) == words(settled)
        if pausing is not None:
            result["pause to words"] = at - pausing
    return result


def evidence(events):
    """Audit missing stamps. A yes is observable separately, never a proxy for an end."""
    final = next(((t, b) for t, topic, b in events
                  if topic == "hearing/line" and b.get("final")), None)
    if not final or "for_ms" not in (final[1].get("sound") or {}):
        return {"match": "no first final with duration"}
    sent, b = final
    last = b["start_us"] + b["sound"]["for_ms"] * 1000
    turns = [turn for _, topic, turn in events if topic == "hearing/turn"]
    end = next((turn for turn in turns if turn["state"] == "ended"), None)
    if not turns:
        reason = "no turns"
    elif not end:
        reason = "turns without ended"
    elif not end.get("since_us"):
        reason = "no close stamp"
    elif end["since_us"] < last:
        reason = "close before last speech"
    else:
        reason = "both"
    result = {"match": reason}
    decisions = [(t, d) for t, topic, d in events if t < sent and topic == "call/pause"
                 and last <= d["until_us"] < last + 1000 and d["finished"] == "yes"]
    if decisions:
        at, yes = decisions[0]
        result["last to yes"] = (yes["at_us"] - yes["until_us"]) / 1000
        result["yes to final"] = sent - at
        times = [t for t, topic, line in events if t <= at and topic == "hearing/line"
                 and not line.get("final") and not line.get("since_name") and words(line)
                 and line.get("until_us") == yes["until_us"]]
        if times:
            result["text to yes"] = at - times[0]
    return result


def summary(label, rows):
    print(label, "n", len(rows))
    for k in ("baseline", "open", "read", "to pause", "pause to close",
              "pause to words", "words before close", "after decision",
              "last to yes", "text to yes", "yes to final"):
        data = [r[k] for r in rows if k in r]
        if data:
            print("  %-19s n %d median %.1f p90 %.1f" %
                  (k, len(data), median(data), slow.middle(data, 0.9)))


def report(events):
    events.sort(key=lambda row: row[0])
    answers, _ = among.lay_out(events)
    lines = defaultdict(list)
    for row in events:
        if row[1] in ("hearing/turn", "hearing/line", "call/pause"):
            lines[row[2]["line"]].append(row)
    checks = [evidence(lines[a["line"]]) for a in answers]
    print("turn coverage", dict(Counter(r["match"] for r in checks)))
    summary("independent of end stamp", checks)
    summary("missing end or duration", [r for r in checks if r["match"] != "both"])
    rows = []
    for answer in answers:
        one = inspect(lines[answer["line"]])
        if one is not None:
            rows.append(dict(one, baseline=answer["line over"], total=answer["all"]))
    print("answers", len(answers), "unmatched", len(answers) - len(rows),
          "recorded final before end", sum(r["read"] < 0 for r in rows))
    rows = [r for r in rows if r["read"] >= 0]
    summary("all ms", rows)
    print("larger part: open / read / tied", sum(r["open"] > r["read"] for r in rows),
          sum(r["open"] < r["read"] for r in rows), sum(r["open"] == r["read"] for r in rows))
    for k in ("yes", "no", "asked", "not_known", "unobserved"):
        summary("last call/pause " + k, [r for r in rows if r["finished"] == k])
    early = [r for r in rows if "words before close" in r]
    print("earlier text followed by speech: lines", sum(bool(r["more speech"]) for r in rows),
          "pauses", sum(r["more speech"] for r in rows))
    print("last pause had text before close", len(early))
    for key in ("same first", "same last", "same settled"):
        print(key, sum(r[key] is True for r in early), "of",
              sum(r[key] is not None for r in early))
    kept = [r for r in early if r["same first"] and r["same settled"] and not r["other"]]
    summary("unchanged first and settled, no other speaker flagged", kept)
    for r in rows:
        r["credit"] = 0
    for r in kept:
        r["credit"] = r["words before close"] + r["read"]
    print("unchanged words at least 300 ms before first final", sum(r["credit"] >= 300 for r in rows))
    print("over 4s", sum(r["total"] > 4000 for r in rows),
          "still over if unchanged words used immediately (upper bound on savings)",
          sum(r["total"] - r["credit"]
              > 4000 for r in rows))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("run")
    p.add_argument("--from", dest="start", default="00:00")
    p.add_argument("--to", dest="end", default="24:00")
    args = p.parse_args()
    # among uses world/state only for a separate people-in-view breakdown.
    slow.WANTED = tuple(t for t in slow.WANTED if t != "world/state")
    report([r for r in slow.rows(args.run) if args.start <= slow.clock(r[0])[:5] < args.end])
