#!/usr/bin/env python3
"""What became of the turn on a page in page_lines.py's 'with whom' table?

    turn_after.py --day YYYY-MM-DD --at HH:MM:SS --state pausing BUS
    turn_after.py --test

For clocks aligned as in print 3946. The table prints the second, not the
millisecond. Consider every possible last hearing/turn in that whole second
with the reader's 300 ms allowance. Never infer a verdict from a nearby
turn. Duration is until the turn was closed, including pauses, not sound.
Only fixed labels, counts and durations leave the recorder.
"""
import argparse
import bisect
import collections
import datetime
import pathlib

import world_true as w

TURN, LINE, VERDICT = "hearing/turn", "hearing/line", "call/verdict"
STATES = ("speaking", "pausing", "resumed", "goes_on", "ended")
TO = ("person", "phone", "self", "pet", "radio", "own", "nobody", "not_known")


def address(b):
    if (b.get("called") or {}).get("open") or b.get("kind") in ("stop", "pause"):
        return "lamp"
    target = b.get("said_to")
    return "not lamp / " + (target if target in TO else "unspecified")


def report(events, at, state):
    turns, starts, ends, settled = {}, collections.defaultdict(set), {}, collections.defaultdict(list)
    for topic, when, b in events:
        ref = b.get("line")
        if topic == TURN:
            turns[when] = (ref, b.get("state"))
            if b.get("state") == "ended" and b.get("since_us") is not None:
                ends[ref] = min(ends.get(ref, b["since_us"]), b["since_us"])
        elif topic == LINE and b.get("final") and b.get("start_us") is not None:
            starts[ref].add(b["start_us"])
        elif topic == VERDICT and b.get("settled"):
            settled[ref].append((when, address(b)))

    times = sorted(turns)
    # with_whom takes the last sample up to 300 ms after each page.
    first = at + 300
    last = first + 999
    left = max(0, bisect.bisect_right(times, first) - 1)
    candidates = {ref for t in times[left:bisect.bisect_right(times, last)]
                  for ref, status in [turns[t]] if status == state and ref}
    if len(candidates) != 1:
        return f"Matching turns: {len(candidates)}. Cannot identify a unique line."
    ref, = candidates
    calls = sorted(settled[ref], key=lambda pair: pair[0])
    result = calls[-1][1] if calls else "no settled verdict recorded"
    length = "unknown"
    if len(starts[ref]) == 1 and ref in ends:
        span = ends[ref] - next(iter(starts[ref]))
        if span >= 0:
            length = f"{span / 1_000_000:.3f} s"
    return (f"One matching turn. Start to closure incl. pauses: {length}. "
            f"Settled verdicts: {len(calls)}. Latest: {result}.")


def test():
    ref = "private-id"
    t = 5000
    events = [(TURN, t, dict(line=ref, state="speaking")),
              (TURN, t + 301, dict(line=ref, state="pausing")),
              (TURN, t + 1300, dict(line="near", state="pausing")),
              (VERDICT, t + 1400, dict(line="near", called=dict(open=True), settled=True)),
              (VERDICT, t + 1500, dict(line=ref, called=dict(open=True))),
              (TURN, t + 2300, dict(line=ref, state="ended", since_us=7_000_000)),
              (LINE, t + 2600, dict(line=ref, final=True, start_us=1_500_000, words="private")),
              (VERDICT, t + 2700, dict(line=ref, settled=True, called=dict(open=False), said_to="person"))]
    def run(data):
        value = report(data, t, "pausing")
        assert "private" not in value
        return value

    assert "no settled verdict" in run(events[:-1]) and "unknown" in run(events[:-2])
    assert "5.500 s" in run(events) and "Latest: not lamp / person." in run(events)
    assert "Latest: lamp." in run(events + [(VERDICT, t + 3000, dict(line=ref, settled=True, kind="stop"))])
    assert "Matching turns: 2" in run(events + [(TURN, t + 1299, dict(line="near", state="pausing"))])
    assert "Matching turns: 0" in run([])
    print("ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bus", type=pathlib.Path, nargs="?")
    parser.add_argument("--day")
    parser.add_argument("--at")
    parser.add_argument("--state", choices=STATES)
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    if not (args.bus and args.day and args.at and args.state):
        parser.error("need --day --at --state BUS")
    stamp = datetime.datetime.strptime(f"{args.day} {args.at}", "%Y-%m-%d %H:%M:%S").replace(tzinfo=w.page_lines.ZONE)
    first = stamp.replace(hour=0, minute=0, second=0)
    end = first + datetime.timedelta(days=1)
    data = w.read([args.bus], int(first.timestamp() * 1000), int(end.timestamp() * 1000),
                  (TURN, LINE, VERDICT))
    print(report(data, int(stamp.timestamp() * 1000), args.state))


if __name__ == "__main__":
    main()
