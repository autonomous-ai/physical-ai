"""peak_times.py k2-namelook72 SESSION

Compare three ways to date the same name/heard messages on the 24 single
plays. Keep moving.py's [-300,2600] ms window for all three, then show
called.py's longer arrival window separately. Use the bus stamp and
verdict.at_us on the same lamp for ordering, not cross-host receipt times.
A report sent before the verdict need not have been read. The verdict's
own score is separate. No words, clock origins or speaker IDs are printed.
"""
import argparse
import json
import re
from pathlib import Path

from awake_misses import name_reports, packed, playback, read_stream


def times(start, reports):
    for h, b in reports:
        sent = h["at_unix_ms"] - start
        first = sent + (b["hearing"] - h["at_us"]) / 1000
        peak = sent - b["ago_ms"]
        yield first, peak, sent, h["at_us"], b["score"]


def best(samples, index, end=2600):
    # Prefer the earliest publication of a tied peak, not its closing repeat.
    return max((r for r in samples if -300 <= r[index] <= end),
               key=lambda r: (r[4], -r[3]), default=None)


def settled(rows, lines):
    ids = [key for key, readings in lines.items() if any(b.get("words") for b in readings)]
    if len(ids) != 1:
        return []
    return [b for _, topic, b in rows if topic == "call/verdict" and b.get("settled")
            and b.get("line") == ids[0]]


def score(report):
    return None if report is None else report[4]


def fmt(value):
    return "-" if value is None else str(round(value, 4))


def measure(case, reports):
    start, rows, lines, arrivals, _ = playback(case)
    samples = list(times(start, reports))
    picks = [best(samples, i) for i in range(3)] + [best(samples, 2, 3500)]
    scores = [score(x) for x in picks] + [max(arrivals, default=None)]
    votes = settled(rows, lines)
    parts = []
    for vote in votes:
        stamp = vote.get("at_us")
        prior = best([x for x in samples if x[3] <= stamp], 1) if stamp else None
        parts.append("/".join((fmt(score(prior)) if stamp else "?", fmt(vote.get("score")),
                               {True: "Y", False: "N"}.get((vote.get("called") or {}).get("open"), "?"))))
    selected = picks[1] or picks[3] or picks[0]
    offsets = "/".join(str(round(t)) for t in selected[:3]) if selected else "-"
    return scores, offsets, ">".join(parts) or "?"


def run(path, session):
    reports = list(name_reports(session))
    results = {}
    with read_stream(packed(path / "cases.jsonl") if path.is_dir() else path) as stream:
        for text in stream:
            case = json.loads(text)
            key = case.get("id", "")
            if not re.fullmatch(r"st-(sam|dan|kar)-[1-8]", key):
                continue
            if key in results:
                raise ValueError("Duplicate play " + key)
            results[key] = measure(case, reports)
    if len(results) != 24 or not any(s[3] is not None for s, _, _ in results.values()):
        raise ValueError("Check the 24 single plays and matching detector session")
    print("play first peak sent sent3500 case3500 | first/peak/sent ms of peak (fallback sent3500, first)"
          " | peak sent by verdict/verdict score/open (all settled on unique text line)")
    totals = [0] * 5
    for key, (scores, offsets, votes) in sorted(results.items()):
        print(key, *map(fmt, scores), "|", offsets, "|", votes)
        for i, value in enumerate(scores):
            totals[i] += value is not None and value >= .5
    print(">=.5 raw out of 24", *totals)
    print("first rounded as moving.py", sum(round(s[0] or 0, 2) >= .5 for s, _, _ in results.values()))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    parser.add_argument("session", type=Path)
    args = parser.parse_args()
    run(args.run, args.session)
