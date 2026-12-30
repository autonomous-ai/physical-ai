#!/usr/bin/env python3
"""What became of the turn on a page in page_lines.py's 'with whom' table?

    turn_after.py --day YYYY-MM-DD --at HH:MM:SS --state pausing BUS
    turn_after.py --test

For clocks aligned as in print 3946. The table prints the second, not the
millisecond. Consider every possible last hearing/turn in that whole second
with the reader's 300 ms allowance. Never infer a verdict from a nearby
turn. Duration is until the turn was closed, including pauses, not sound.
Track explicit changes in call/pause.to_others by the line's own clock
before closure. At the page use recording order. A missing signal has
no implication about the intended recipient.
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
PAUSE = "call/pause"
TO = ("person", "phone", "self", "pet", "radio", "own", "nobody", "not_known")


def address(b):
    if (b.get("called") or {}).get("open") or b.get("kind") in ("stop", "pause"):
        return "lamp"
    target = b.get("said_to")
    return "not lamp / " + (target if target in TO else "unspecified")


def early(events, ref, at, end):
    """Only explicit changes of addressee count. No value means no news.
    Compare bus receipt times with the page and publisher times with closure.
    """
    if end is None:
        return "Turn closure unknown."
    news = []
    for topic, when, b in events:
        if b.get("line") != ref or topic != PAUSE or not isinstance(b.get("to_others"), bool):
            continue
        sent = b.get("at_us")
        if sent is not None and sent < end:
            news.append((when, b["to_others"]))
    news.sort(key=lambda row: row[0])
    before = [value for when, value in news if when < at]
    during = any(at <= when < at + 1000 for when, _ in news)
    if during:
        status = "change within second"
    elif before:
        status = "others" if before[-1] else "withdrawn"
    else:
        status = "no earlier signal"
    return (f"Before closure, others / withdrawals: {sum(x for _, x in news)} / "
            f"{sum(not x for _, x in news)}. At page: {status}.")


def report(events, at, state):
    pauses = []
    turns, starts, ends, settled = {}, collections.defaultdict(set), {}, collections.defaultdict(list)
    for topic, when, b in events:
        ref = b.get("line")
        if topic == TURN:
            turns[when] = (ref, b.get("state"))
            if b.get("state") == "ended" and b.get("since_us") is not None:
                ends[ref] = min(ends.get(ref, b["since_us"]), b["since_us"])
        elif topic == PAUSE:
            pauses.append((topic, when, b))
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
            f"Settled verdicts: {len(calls)}. Latest: {result}. "
            + early(pauses, ref, at, ends.get(ref)))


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
    changes = [(PAUSE, t-1, dict(line=ref, to_others=True, at_us=3000000)),
               (PAUSE, t, dict(line=ref, at_us=4000000)),
               (PAUSE, t, dict(line="near", to_others=False, at_us=4500000)),
               (PAUSE, t+2000, dict(line=ref, to_others=False, at_us=6000000)),
               (PAUSE, t+2300, dict(line=ref, to_others=True, at_us=7000000))]
    assert "1 / 1. At page: others." in run(events + changes)
    assert "At page: change within second." in run(events + [(PAUSE, t+900, dict(line=ref, to_others=True, at_us=4900000))])
    assert "At page: no earlier signal." in run(events)
    assert "At page: withdrawn." in run(events + [(PAUSE, t-1, dict(line=ref, to_others=False, at_us=3000000))])
    assert "Turn closure unknown." in run(events[:2])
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
                  (TURN, LINE, VERDICT, PAUSE))
    print(report(data, int(stamp.timestamp() * 1000), args.state))


if __name__ == "__main__":
    main()
