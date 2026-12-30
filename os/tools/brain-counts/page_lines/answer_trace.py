#!/usr/bin/env python3
"""Why did page_lines flag 'nobody has answered'?

    answer_trace.py --day YYYY-MM-DD --from HH:MM --to HH:MM BUS RECORD
    answer_trace.py --test

Replay the same checks. For each candidate answer, distinguish an opening
since withdrawn on that very line from a still positive verdict. Compare the
first final line with the page's coarse speech time, not just verdict arrival.
Print only counts. Show coverage of both movement checks on the same pages
before comparing totals across recordings. No score changes.
"""
import argparse
import bisect
import collections
import datetime
import pathlib
import re
from typing import NamedTuple

import page_lines as p

WAIT = "that nobody has answered it"
MOVEMENT = ("how long ago it last moved", "that it hasn't moved")
SPOKE = re.compile(r"^You spoke (?:last, )?" + p.LONG + r" ago, and nobody has answered yet", re.M)


class Verdict(NamedTuple):
    at: int
    line: str
    positive: bool
    again: bool
    halt: bool


class Bus(p.Bus):
    def __init__(self):
        super().__init__()
        self.by_line = collections.defaultdict(list)
        self.answers = []

    def cut(self, topic, body):
        value = super().cut(topic, body)
        if topic == "call/verdict" and value is not None:
            item = Verdict(self.now, body.get("line"), value[0], bool(body.get("again")),
                           body.get("kind") in ("stop", "pause"))
            if item.line:
                self.by_line[item.line].append(item)
            if item.positive:
                self.answers.append(item)
        return value

    def settle(self):
        super().settle()
        for entries in [self.answers, *self.by_line.values()]:
            entries.sort(key=lambda item: item.at)
        assert self.to_it == [v.at for v in self.answers]


def reason(bus, item, at, low, high):
    if item.halt:
        return "stop or pause"
    if not item.line:
        return "no line id"
    # A correction after this page must not affect it. A second reading
    # acknowledging an opening is not a fresh answer.
    last = next(v for v in reversed(bus.by_line[item.line]) if v.at < at)
    if not last.positive:
        return "withdrawn on reread" if last.again else "later settled no"
    final = bus.over.get(item.line)
    if final is None or final > at:
        return "no final line by page"
    if final < at - high:
        return "final before speech boundary"
    if final <= at - low + 2_000:
        return "final near speech boundary"
    return "final after speech boundary"


def trace(bus, pages):
    reasons, groups = collections.Counter(), collections.Counter()
    totals, lines, withdrawn = collections.Counter(), set(), set()
    for at, text in pages:
        checks = p.check(text, at, bus)
        totals["pages"] += 1
        totals["any wrong"] += any(bool(bad) for _, bad in checks)
        totals["any wrong outside movement"] += any(bad for kind, bad in checks if kind not in MOVEMENT)
        for kind, bad in checks:
            if kind in MOVEMENT:
                totals[kind + (" unchecked" if bad is None else " checked")] += 1
                totals[kind + " wrong"] += bool(bad)
        seen = [bad for kind, bad in checks if kind == WAIT and bad is not None]
        if not seen:
            continue
        totals["checked"] += 1
        if not any(seen):
            continue
        totals["flagged"] += 1
        alone = not any(bad for kind, bad in checks if kind != WAIT)
        totals["only fault"] += alone
        low, high = p.span(SPOKE.search(text).groups(), coarse=True)
        # Same strict edges as page_lines.check for this one statement.
        left = bisect.bisect_right(bus.to_it, at - low + 2_000)
        right = bisect.bisect_left(bus.to_it, at - 1_000)
        evidence = set()
        for v in bus.answers[left:right]:
            why = reason(bus, v, at, low, high)
            reasons[why] += 1
            evidence.add(why)
            if v.line:
                lines.add(v.line)
                if why == "withdrawn on reread":
                    withdrawn.add(v.line)
        assert evidence
        groups[" + ".join(sorted(evidence))] += 1
        if evidence == {"withdrawn on reread"}:
            totals["only withdrawn"] += 1
            totals["only withdrawn and no other fault"] += alone
    # Hold every other test fixed. Remove a flag only where a reread
    # explicitly withdrew every piece of positive evidence before the page.
    totals["flagged excluding withdrawn"] = totals["flagged"] - totals["only withdrawn"]
    totals["any wrong excluding withdrawn"] = totals["any wrong"] - totals["only withdrawn and no other fault"]
    totals["distinct lines"] = len(lines)
    totals["distinct withdrawn"] = len(withdrawn)
    return totals, reasons, groups


def show(totals, reasons, groups):
    for kind in MOVEMENT:
        print(kind, "checked", totals[kind + " checked"], "wrong", totals[kind + " wrong"],
              "unchecked", totals[kind + " unchecked"])
    print("any wrong outside movement", totals["any wrong outside movement"])
    for key in ("pages", "any wrong", "checked", "flagged", "only fault",
                "only withdrawn", "only withdrawn and no other fault",
                "distinct lines", "distinct withdrawn", "flagged excluding withdrawn",
                "any wrong excluding withdrawn"):
        print(key, totals[key])
    for label, counter in (("Pages by evidence", groups), ("Page and verdict pairs", reasons)):
        for reason_, n in sorted(counter.items()):
            print(label, reason_, n)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bus", nargs="?", type=pathlib.Path)
    parser.add_argument("record", nargs="?", type=pathlib.Path)
    parser.add_argument("--day")
    parser.add_argument("--from", dest="since")
    parser.add_argument("--to")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    if not all((args.bus, args.record, args.day, args.since, args.to)):
        parser.error("need --day --from --to BUS RECORD")

    def stamp(clock):
        t = datetime.datetime.fromisoformat(f"{args.day}T{clock}:00")
        return int(t.replace(tzinfo=p.ZONE).timestamp() * 1000)

    since, until = stamp(args.since), stamp(args.to)
    bus = Bus()
    for row in p.rows([args.bus], "*.jsonl*"):
        bus.take(row)
    bus.settle()
    given, answered = p.pages(p.rows([args.record], "day.*.jsonl*"))
    shifts = sorted(at - answered[key] for at, key in zip(bus.at["thought/step"], bus.what["thought/step"])
                    if key in answered)
    if not shifts:
        raise SystemExit("No shared steps to align the clocks.")
    shift = shifts[len(shifts) // 2]
    pages = [(at + shift, text) for at, _, text in given if since <= at < until]
    if not pages or not bus.answers:
        raise SystemExit("Missing pages or positive verdicts in the recording.")
    print("Aligned steps", len(shifts))
    joints = bus.at["body/joint_states"]
    print("Joint rows in window", bisect.bisect_left(joints, until + shift) - bisect.bisect_left(joints, since + shift))
    print("Out-of-order joint turns in input", sum(a > b for times in bus.by_joint.values()
                                                   for a, b in zip(times, times[1:])))
    show(*trace(bus, pages))


def test():
    import contextlib
    import io
    import json

    def measure(*records):
        b = Bus()
        def say(when, topic, **body):
            b.take(json.dumps(dict(at=when, t=topic, b=body)).encode())

        for s in range(25):
            say(s*1000, "gate/senses", open=True)
        say(5000, "speaker/played", of="a")
        for key, final, judged, correction, kind in records:
            if final:
                say(final, "hearing/line", line=key, words="private", final=True)
            say(judged, "call/verdict", line=key, settled=True, called=dict(open=not kind), kind=kind)
            if correction:
                say(correction, "call/verdict", line=key, settled=True, called=dict(open=False),
                    again="had", said_to="person")
        b.settle()
        text = "A new moment (clock).\nYou spoke last, 15 s ago, and nobody has answered yet."
        return trace(b, [(20000, text)])

    changed = ("private-id", 9000, 12000, 14000, None)
    live = ("other", 10000, 15000, None, None)
    totals, reasons, groups = measure(changed)
    assert totals["only withdrawn"] == totals["flagged"] == totals["distinct withdrawn"] == 1
    assert totals["flagged excluding withdrawn"] == totals["any wrong excluding withdrawn"] == 0
    assert reasons == groups == {"withdrawn on reread": 1}
    with contextlib.redirect_stdout(io.StringIO()) as output:
        show(totals, reasons, groups)
    assert "private" not in output.getvalue()
    totals, reasons, groups = measure(changed, live)
    assert totals["only withdrawn"] == 0 and totals["distinct lines"] == 2
    assert totals["flagged excluding withdrawn"] == totals["any wrong excluding withdrawn"] == 1
    assert groups == {"final after speech boundary + withdrawn on reread": 1}
    assert measure(("a", 9000, 12000, 20000, None))[1] == {"final after speech boundary": 1}
    assert measure(("a", 9000, 12000, 20001, None))[1] == {"final after speech boundary": 1}
    assert measure(("b", 2000, 12000, None, None))[1] == {"final before speech boundary": 1}
    assert measure(("c", 5000, 12000, None, None))[1] == {"final near speech boundary": 1}
    assert measure(("d", None, 12000, None, None))[1] == {"no final line by page": 1}
    assert measure(("", None, 12000, None, "pause"))[1] == {"stop or pause": 1}
    assert not measure(("b", 2000, 7000, None, None), ("c", 9000, 19000, None, None))[2]
    # Same pages with and without joint rows. A withdrawn answer on a page
    # with a movement fault must leave that page in the total.
    for joints in (False, True):
        bus = Bus()
        for n in range(21):
            bus.take(json.dumps(dict(at=n*1000, t="gate/senses", b=dict(open=True))).encode())
            if joints:
                bus.take(json.dumps(dict(at=n*1000, t="body/joint_states", b=dict(position=[float(n >= 12)]))).encode())
        for when, yes in ((9000, True), (12000, False)):
            bus.take(json.dumps(dict(at=when, t="call/verdict", b=dict(
                line="a", called=dict(open=yes), settled=True, again=None if yes else "had"))).encode())
        bus.settle()
        alone = "You have the time to yourself: you are on your own, for 15 s now. In that time you "
        pages = [(19000, alone + "have moved once, last 15 s ago."),
                 (20000, alone + "haven't moved.\nYou spoke last, 15 s ago, and nobody has answered yet.")]
        totals, _, _ = trace(bus, pages)
        assert totals["any wrong outside movement"] == totals["only withdrawn"] == 1, totals
        assert totals["any wrong excluding withdrawn"] == (2 if joints else 0), totals
        for kind in MOVEMENT:
            assert totals[kind + " checked"] == totals[kind + " wrong"] == int(joints), totals
            assert totals[kind + " unchecked"] == int(not joints), totals
    # Before and after, one correction between two pages. A second
    # independent fault on the second page must still be counted.
    import gzip
    import subprocess
    import sys
    import tempfile

    with tempfile.TemporaryDirectory() as folder:
        path = pathlib.Path(folder)
        t = int(datetime.datetime(2026, 1, 2, 12, tzinfo=p.ZONE).timestamp() * 1000)
        with gzip.open(path / "bus.jsonl.gz", "wt") as file:
            def send(ms, topic, **b):
                print(json.dumps(dict(t=topic, at=t + ms, b=b)), file=file)
            for n in range(-50, 10):
                send(n * 1000, "gate/senses", open=True)
            send(-15000, "speaker/played", of="private")
            send(-8500, "hearing/line", line="private", words="private", final=True)
            send(-8000, "call/verdict", line="private", called=dict(open=True), settled=True)
            send(1000, "call/verdict", line="private", called=dict(open=False), settled=True, again="had")
            send(200, "thought/step", id="private-1")
            send(2200, "thought/step", id="private-2")
            send(2050, "humans/faces/tracked", faces=[])
        with gzip.open(path / "day.1.jsonl.gz", "wt") as file:
            for n, ms in enumerate((0, 2000), 1):
                text = f"A new moment.\nYou spoke {15 + ms // 1000} s ago, and nobody has answered yet."
                if n == 2:
                    text += '\nThe picture: {"people_in_view":3}'
                for what, when in (("asked", t + ms), ("answered", t + ms + 200)):
                    print(json.dumps(dict(by="stream", what=what, id=f"private-{n}", at_ms=when,
                                          facts=dict(round=1), words=dict(messages=[dict(content=text)]))), file=file)
        out = subprocess.check_output([sys.executable, "-B", __file__, "--day", "2026-01-02", "--from",
                                       "11:59", "--to", "12:01", str(path / "bus.jsonl.gz"), folder], text=True)
        assert "private" not in out and "flagged 2" in out and "flagged excluding withdrawn 1" in out, out
        assert "any wrong excluding withdrawn 2" in out and "distinct lines 1" in out, out
    print("answer_trace tests passed")


if __name__ == "__main__":
    main()
