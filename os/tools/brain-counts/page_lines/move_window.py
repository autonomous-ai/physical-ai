#!/usr/bin/env python3
"""Why was a completed move absent? Use world_true's own cases and score, unchanged.

    python3 move_window.py --day 2026-12-29 --from 10:44 --to 12:16 BUS
    python3 move_window.py --test

Include act/turns from earlier that day where available. Only the diagnostic sees
those earlier turns. A parent must be an act, given or following, still among
the most recent eight at the end (world/view.rs, WorldSelf::LAST_MOST).
This reconstructs the recorded turn order, not the world's internal state.
Only counts, relative times and fixed labels leave the reader.
"""
import argparse
import bisect
import collections
import datetime
import pathlib

import page_lines
import world_true as w


def parents(turns, moves, since):
    active = collections.deque(maxlen=8)
    eligible = [(at, b["id"]) for at, b in turns if b.get("id") and b.get("kind") == "act"
                and b.get("turn") in ("given", "follows")]
    known = set()
    n = 0
    result = {}
    for _, at, test in moves:
        while n < len(eligible) and eligible[n][0] <= at:
            ref = eligible[n][1]
            known.add(ref)
            if ref not in active:
                active.append(ref)
            n += 1
        if test.line in active:
            result[test] = "in last eight"
        elif test.line is None:
            result[test] = "no cause"
        elif test.line in known:
            result[test] = "older parent"
        else:
            result[test] = "unseen"
    return sum(at < since for at, _ in eligible), result


def inspect(said, states, since):
    scored = collections.defaultdict(list)
    for topic in ("act/progress", "act/turns"):
        scored[topic] = [(at, row) for at, row in said[topic] if at >= since]
    moves = [(test, at, test) for _, at, test in w.cases(scored)
             if isinstance(test, w.ENDED) and test.kind == "move" and test.end == "did"]
    prior, cause = parents(said["act/turns"], moves, since)
    ends = [at for _, at, _ in moves]
    times, nearby = [], collections.defaultdict(set)

    def sample():
        for at, state in states:
            entries = (state.get("happened") or {}).get("entries")
            last = (state.get("self") or {}).get("last")
            if entries is not None and last is not None:
                times.append(at)
            left = bisect.bisect_left(ends, at - w.WAITS)
            right = bisect.bisect_right(ends, at + w.WAITS)
            for _, end, test in moves[left:right]:
                when = "before" if at < end - w.BEFORE else "in time" if at <= end + w.HALF else "late"
                if test.in_last(state):
                    nearby[test].add("last " + when)
                elif any(a.get("ask") == test.ask for a in last or ()):
                    nearby[test].add("other last")
                if test(state):
                    nearby[test].add("outcome " + when)
                elif any(a.get("ref") == test.ask and a.get("went") for a in entries or ()):
                    nearby[test].add("other outcome")
                if test.line and any(a.get("ref") == test.line and a.get("went") for a in entries or ()):
                    nearby[test].add("cause outcome")
            yield at, state

    # A distinct key for each case preserves its identity even if two moves end together.
    results = w.held(moves, sample())
    misses = []
    for _, end, test in moves:
        if test not in results:
            continue
        delay, = results[test]
        if delay is not None and delay <= w.HALF:
            continue
        i, j = bisect.bisect_left(times, end), bisect.bisect_right(times, end + w.HALF)
        # A missing neighbour gives no upper bound for the sampling gap.
        gap = max(b - a for a, b in zip(times[i-1:j], times[i:j+1])) if i > 0 and j < len(times) else None
        misses.append((cause[test], end - since, j - i, gap, sorted(nearby[test])))
    return prior, len(results), misses


def report(prior, total, misses):
    print(f"Earlier eligible turns: {prior}. Completed moves scored: {total}. Misses: {len(misses)}.")
    if misses:
        print("| Cause in recorded turns | ms from window start | Full states, 0 to 500 ms | Largest bracketing gap, ms | Evidence within ±2.5 s |")
        print("|---|---:|---:|---:|---|")
        for cause, offset, samples, gap, evidence in misses:
            print(f"| {cause} | {offset} | {samples} | {gap if gap is not None else 'unknown'} | {', '.join(evidence) or 'none'} |")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("bus", nargs="?", type=pathlib.Path)
    parser.add_argument("--test", action="store_true")
    parser.add_argument("--day", default="2026-12-29")
    parser.add_argument("--from", dest="since", default="10:44")
    parser.add_argument("--to", dest="until", default="12:16")
    args = parser.parse_args()
    if args.test or not args.bus:
        return test()

    def stamp(clock):
        start = datetime.datetime.fromisoformat(f"{args.day}T{clock}:00")
        return int(start.replace(tzinfo=page_lines.ZONE).timestamp() * 1000)

    since, until = stamp(args.since), stamp(args.until)
    said = collections.defaultdict(list)
    for topic, at, b in w.read([args.bus], stamp("00:00"), until, ("act/turns", "act/progress")):
        if topic == "act/turns" or at >= since:
            said[topic].append((at, b))
    for events in said.values():
        events.sort(key=lambda pair: pair[0])
    states = ((at, body) for _, at, body in w.read([args.bus], since, until, (w.WORLD,)))
    report(*inspect(said, states, since))


def test():
    import contextlib
    import io
    start = 1_767_000_000_000
    move = dict(id="private-m", kind="move", what="move.private", cause="private-p", status="done")
    parent = dict(id="private-p", kind="act", turn="given")
    outcome = dict(ref="private-m", went={"outcome": "did"})
    last = dict(ask="private-m", cause="private-p", outcome="did", act="move.private")

    def trial(turns=(), entry=None, offset=0, holes=(), recent=None):
        said = {"act/turns": [(start + delay, b) for delay, b in turns],
                "act/progress": [(start + 3_000, move), (start + 3_001, move)]}
        states = [(start + 3_000 + i, {"happened": {"entries": [entry] if entry and i == offset else []},
                                     "self": {"last": [recent] if recent and i == offset else []}})
                  for i in range(-3_000, 3_001, 100) if i not in holes]
        return inspect(said, iter(states), start)

    prior = [(-1, parent)]
    assert trial(prior) == (1, 1, [("in last eight", 3_000, 6, 100, [])])
    assert trial([(1, parent)]) == (0, 0, [])
    assert trial([(-1, dict(parent, kind="move"))]) == (0, 1, [("unseen", 3_000, 6, 100, [])])
    assert trial([(-1, dict(parent, turn="follows"))] * 2)[2][0][0] == "in last eight"
    more = [(i, dict(parent, id=str(i))) for i in range(8)]
    assert trial(prior + more[:-1])[2][0][0] == "in last eight"
    assert trial(prior + more)[2][0][0] == "older parent"
    assert trial(entry=outcome, offset=500) == (0, 1, [])
    assert trial(entry=outcome, offset=600)[2][0][-1] == ["outcome late"]
    assert trial(entry=outcome, offset=-200)[2][0][-1] == ["outcome before"]
    assert trial(recent=last)[2][0][-1] == ["last in time"]
    assert trial(recent=dict(last, outcome="cut"))[2][0][-1] == ["other last"]
    assert trial(entry=dict(outcome, ref="private-p"))[2][0][-1] == ["cause outcome"]
    assert trial(holes=range(0, 501))[2][0][2:4] == (0, 700)
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        report(*trial(prior, recent=last))
    assert "private" not in out.getvalue()
    print("ok")


if __name__ == "__main__":
    main()
