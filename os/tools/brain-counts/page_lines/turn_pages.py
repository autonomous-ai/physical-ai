#!/usr/bin/env python3
"""The turns on pages flagged for an open talk, and voice just before rest.

    python3 -B turn_pages.py --day YYYY-MM-DD --from HH:MM --to HH:MM BUS RECORD
    python3 -B turn_pages.py --test

Same page selection and clocks as page_lines. Like its with_whom table, use
the last reported turn and voice through page +300 ms. Also show if a line
changed in that allowance. At the first report of this turn, and just before
the voice began its current state, look for a named answer in voice/now.
An unsettled opening is only a candidate. Show its lifetime for this line
and the preceding turn in order of first receipt. No words, times of day or ids.
"""
import argparse
import bisect
import collections
import datetime
import pathlib

import page_lines as p
import turn_after as ta

FLAG = "in the picture: that a talk with it is open"
VOICE, NOW = "voice/state", "voice/now"
EXTRA = (NOW, ta.PAUSE)
# Both voice topics last three seconds (VoiceState::LASTS and VoiceNow::GOOD_FOR).
LIFE = 3000


class Bus(p.Bus):
    def __init__(self):
        super().__init__()
        self.log = collections.defaultdict(list)
        self.events = collections.defaultdict(list)
        self.first_turn = {}
        self.opens = []
        self.numbers = {}

    def cut(self, topic, b):
        at = self.now
        line = b.get("line")
        if topic == NOW:
            self.log[topic].append((at, b.get("answers")))
            return None
        if topic == p.WORLD:
            turn = b.get("turn")
            opened = b.get("conversation_open")
            self.log[topic].append((at, (opened if isinstance(opened, bool) else None,
                                        bool(turn.get("of_a_talk")) if turn else None)))
            return None
        if topic == ta.TURN:
            self.log[topic].append((at, (line, b.get("state"))))
            if b.get("state") != "ended":
                self.first_turn[line] = min(at, self.first_turn.get(line, at))
        if line and topic in (ta.LINE, ta.TURN, ta.VERDICT, ta.PAUSE):
            safe = {k: b[k] for k in ("line", "state", "since_us", "final", "start_us", "settled",
                                     "called", "kind", "again", "said_to", "to_others", "at_us") if k in b}
            self.events[line].append((topic, at, safe))
            if topic == ta.VERDICT:
                opened = bool((b.get("called") or {}).get("open")) and b.get("kind") not in ("stop", "pause")
                self.opens.append((at, line, opened and not b.get("settled")))
        if topic == ta.PAUSE:
            return None
        value = super().cut(topic, b)
        if topic == VOICE:
            self.log[topic].append((at, value))
        return value

    def settle(self):
        super().settle()
        self.times = {}
        for key in (VOICE, NOW, ta.TURN, p.WORLD):
            self.log[key].sort(key=lambda x: x[0])
            self.times[key] = [t for t, _ in self.log[key]]
        self.opens.sort(key=lambda x: x[0])
        turns = sorted((k for k in self.first_turn if k), key=self.first_turn.get)
        self.prior = dict(zip(turns[1:], turns))

    def index(self, key, at):
        return bisect.bisect_right(self.times[key], at) - 1

    def latest(self, key, at, life=None):
        pos = self.index(key, at)
        if pos < 0 or life and at - self.times[key][pos] >= life:
            return None
        return self.log[key][pos][1]

    def timeline(self, line, at, start):
        """From each tentative opening to its own next no, even after settlement.
        Keep a first settled yes in between, so a reread isn't an early no.
        """
        calls = sorted(((t, b) for k, t, b in self.events[line] if k == ta.VERDICT),
                       key=lambda row: row[0])
        spans = []
        opened = yes = None
        for when, b in calls:
            if (b.get("called") or {}).get("open"):
                if b.get("settled"):
                    if opened is not None and yes is None:
                        yes = when
                elif opened is None:
                    opened = when
            elif opened is not None:
                kind = ("reread" if b.get("again") else "settled") if b.get("settled") else "early"
                if ta.address(b) == "lamp":
                    kind = "stop or pause"
                spans.append((opened, yes, when, kind))
                opened = yes = None
        if opened is not None:
            spans.append((opened, yes, None, ""))
        if not spans:
            return "no tentative opening"

        def show(row):
            began, settled, closed, how = row
            status = f"opened {(began - at) / 1000:+.3f} s from page"
            if settled is not None:
                status += f", settled yes after {(settled - began) / 1000:.3f} s"
            if closed is None:
                return status + ", no closure in record"
            close = "closed" if how in ("stop or pause", "early") else "no"
            during = "unknown" if start is None else began <= start < closed
            return (status + f", {how} {close} after {(closed - began) / 1000:.3f} s"
                    f" ({(closed - at) / 1000:+.3f} s from page), spans turn start: {during}")

        # An early close leaves the eventual addressee unknown at that time.
        # Preserve the time to the settled no even if an early close came first.
        first = spans[0][0]
        no = next((t for t, b in calls if t >= first and b.get("settled")
                   and ta.address(b) != "lamp"), None)
        result = " / ".join(map(show, spans))
        if no is not None and spans[0][2] != no:
            result += f", first opening to settled no {(no - first) / 1000:.3f} s"
        return result

    def openings(self, ref, at):
        start = self.first_turn.get(ref)
        current = self.timeline(ref, at, start)
        if start is None:
            return f"Current: {current}. Previous unknown."
        prior = self.prior.get(ref)
        if not prior:
            return f"Current: {current}. No earlier turn recorded."
        return (f"Current: {current}. Previous turn {self.number(prior)} ({self.verdict(prior)}): "
                f"{self.timeline(prior, at, start)}.")

    def verdict(self, line):
        calls = [(t, ta.address(b)) for k, t, b in self.events[line]
                 if k == ta.VERDICT and b.get("settled")]
        return sorted(calls, key=lambda row: row[0])[-1][1] if calls else "unknown"

    def relation(self, line, ref):
        return f"{'same' if line == ref else 'different'} {self.number(line)} / {self.verdict(line)}"

    def number(self, line):
        # Local ordinal only. Can link a former answer to another flagged page.
        return "L" + str(self.numbers.setdefault(line, len(self.numbers) + 1))

    def answer(self, at, ref):
        pos = self.index(NOW, at)
        fresh = pos >= 0 and at - self.times[NOW][pos] < LIFE
        line = self.latest(NOW, at, LIFE)
        if line:
            return "named " + self.relation(line, ref)
        status = "unnamed" if fresh else "no fresh voice/now"
        pending = {}
        for when, key, opened in self.opens:
            if when > at:
                break
            if opened:
                pending[key] = True
            else:
                pending.pop(key, None)
        if len(pending) == 1:
            return status + ", one early opening " + self.relation(next(iter(pending)), ref)
        return f"{status}, early openings {len(pending)}"

    def previous(self, at, ref):
        pos = self.index(VOICE, at)
        if pos < 0 or at - self.times[VOICE][pos] >= LIFE:
            return "unknown"
        history = self.log[VOICE]
        while pos and phase(history[pos - 1][1]) == phase(history[pos][1]):
            if history[pos][0] - history[pos - 1][0] >= LIFE:
                return "gap"
            pos -= 1
        if not pos or history[pos][0] - history[pos - 1][0] >= LIFE:
            return "unknown"
        then, state = history[pos - 1]
        turn = self.latest(ta.TURN, then)
        heard = "unknown"
        if turn and turn[0] and turn[1] in ta.STATES:
            heard = f"{turn[1]} {self.relation(turn[0], ref)}"
        return (f"{label(state)}, {self.answer(then, ref)} at last report "
                f"{history[pos][0] - then} ms before change, last turn there: {heard}, {at - history[pos][0]} ms in current state")


def phase(state):
    return ((state or "").split() or ["unknown"])[0]


def label(state):
    if phase(state) not in ("thinking", "speaking", "listening", "resting"):
        return "unknown"
    return " ".join(x for x in state.split() if x in ("thinking", "speaking", "listening", "resting", "holds", "remark"))


def describe(bus, at):
    through = at + 300
    turn = bus.latest(ta.TURN, through)
    if not turn or not turn[0] or turn[1] not in ta.STATES:
        return None, "missing turn"
    ref, state = turn
    before = bus.latest(ta.TURN, at)
    prior = before[1] if before and before[1] in ta.STATES else "unknown"
    changed = not before or before[0] != ref
    name = bus.number(ref)
    start = bus.first_turn.get(ref)
    opening = "unknown"
    if start is not None and start <= through:
        opening = label(bus.latest(VOICE, start, LIFE)) + ", " + bus.answer(start, ref)
    last = bus.index(p.WORLD, at)
    world = "unknown" if last < 0 else f"{bus.latest(p.WORLD, at)}, {at - bus.times[p.WORLD][last]} ms earlier"
    voice = label(bus.latest(VOICE, through, LIFE))
    # Restrict to the exact line of the page, with no second-wide ambiguity.
    details = ta.report(bus.events[ref], at, state)
    return ref, (f"{name}, {prior} at page, {state} at +300 ms (line changed: {changed}). {details}\n"
                 f"Voice when turn first seen: {opening}. At page: {label(bus.latest(VOICE, at, LIFE))}. At page +300 ms: {voice}, {bus.answer(through, ref)}. "
                 f"Before that state: {bus.previous(through, ref)}. Last world (open, turn in talk): {world}.\n"
                 f"{bus.openings(ref, at)}")


def show(bus, pages):
    turns = set()
    count = checked = 0
    for at, text in pages:
        for kind, bad in p.check(text, at, bus):
            if kind != FLAG or bad is None:
                continue
            checked += 1
            if bad:
                count += 1
                ref, details = describe(bus, at)
                print(f"Page {count}, same turn seen on an earlier flagged page: {ref in turns}. {details}")
                if ref:
                    turns.add(ref)
    print("Pages / talk checks / flagged / distinct reported lines:", len(pages), checked, count, len(turns))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bus", nargs="?", type=pathlib.Path)
    parser.add_argument("record", nargs="?", type=pathlib.Path)
    parser.add_argument("--day")
    parser.add_argument("--from", dest="since")
    parser.add_argument("--to")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    p.TOPICS += EXTRA
    if args.test:
        return test()
    if not all((args.bus, args.record, args.day, args.since, args.to)):
        parser.error("need --day --from --to BUS RECORD")

    def stamp(clock):
        t = datetime.datetime.fromisoformat(f"{args.day}T{clock}:00")
        return int(t.replace(tzinfo=p.ZONE).timestamp() * 1000)

    since, until = stamp(args.since), stamp(args.to)
    bus = Bus()
    bus.world = (since, until)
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
    if not pages:
        raise SystemExit("No pages in window.")
    print("Aligned steps", len(shifts))
    show(bus, pages)


def test():
    import contextlib
    import gzip
    import io
    import json
    import subprocess
    import sys
    import tempfile

    t = int(datetime.datetime(2026, 1, 2, 12, tzinfo=p.ZONE).timestamp() * 1000)
    ref, old = "private-line", "private-other"
    rows = []

    def send(ms, topic, **b):
        rows.append(json.dumps(dict(t=topic, at=t + ms, b=b)).encode() + b"\n")

    for n in range(-50, 8):
        send(n * 1000, "gate/senses", open=True)
    send(-46000, ta.TURN, line=old, state="speaking")
    send(-45000, ta.VERDICT, line=old, called=dict(open=True))
    send(-44500, ta.VERDICT, line=old, called=dict(open=True))
    send(-44000, ta.VERDICT, line=old, called=dict(open=True), settled=True)
    send(-3600, NOW, answers=old)
    send(-3500, VOICE, state="thinking")
    send(-3400, ta.TURN, state="speaking", line=ref)
    send(-3000, ta.VERDICT, line=ref, called=dict(open=True))
    send(-2500, NOW, answers=None)
    send(-2400, VOICE, state="thinking", holds=True)
    send(-1800, VOICE, state="resting")
    send(-800, VOICE, state="resting", holds=True)
    send(-400, ta.TURN, line=ref, state="pausing")
    send(-10, p.WORLD, conversation_open=True, turn=dict(of_a_talk=True))
    send(50, ta.TURN, line=ref, state="ended", since_us=5100000)
    send(90, ta.LINE, line=ref, start_us=1000000, final=True, words="private-text")
    send(200, ta.VERDICT, line=ref, called=dict(open=False), said_to="phone", settled=True)
    send(301, NOW, answers=ref)
    send(302, VOICE, state="listening")
    send(400, "thought/step", id="private-1")
    send(405, ta.VERDICT, line=old, called=dict(open=False), again="had", settled=True)
    send(410, ta.TURN, state="speaking", line=old)
    send(4450, VOICE, state="resting")
    send(8000, VOICE, state="resting")
    bus = Bus()
    bus.world = (t - 60000, t + 60000)
    for row in rows:
        bus.take(row)
    bus.settle()
    assert bus.answer(t - 3800, ref) == "no fresh voice/now, early openings 0"
    assert bus.answer(t + 3301, ref) == "no fresh voice/now, early openings 0"
    assert bus.previous(t + 8000, old) == "gap"
    assert bus.previous(t + 4450, old) == "unknown"
    assert describe(bus, t - 48000)[0] is None
    text = 'A new moment.\nThe picture: {"conversation_open":true}'
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        show(bus, [(t - 100, text), (t, text), (t + 10, "A new moment.")])
    result = buf.getvalue()
    for want in ("pausing at page, ended at +300 ms", "4.100 s", "thinking, named different L2 / not lamp / unspecified",
                 "resting holds, unnamed, early openings 0", "thinking holds, unnamed, one early opening same L1",
                 "(True, True), 10 ms earlier", "last turn there: speaking same L1", "settled no after 3.200 s", "spans turn start: False", "Previous turn L2",
                 "settled yes after 1.000 s, reread no after 45.405 s", "spans turn start: True", "3 2 2 1"):
        assert want in result, (want, result)
    assert "private" not in result and "named same" not in result
    assert "named same L1 / not lamp / phone" == bus.answer(t + 301, ref)
    assert "line changed: True" in describe(bus, t + 120)[1]
    bus.events[ref].append((ta.VERDICT, t - 500, dict(line=ref, called=dict(open=False))))
    trace = bus.timeline(ref, t, t - 3400)
    assert "early closed after 2.500 s" in trace and "first opening to settled no 3.200 s" in trace
    assert label(" private-data") == label(" ") == "unknown"

    with tempfile.TemporaryDirectory() as folder:
        path = pathlib.Path(folder)
        with gzip.open(path / "bus.jsonl.gz", "wb") as file:
            file.writelines(rows)
        with gzip.open(path / "day.1.jsonl.gz", "wt") as file:
            for what, at in (("asked", t - 700), ("answered", t - 300)):
                print(json.dumps(dict(by="stream", what=what, id="private-1", at_ms=at,
                                      facts=dict(round=1), words=dict(messages=[dict(content=text)]))), file=file)
        result = subprocess.check_output([sys.executable, "-B", __file__, "--day", "2026-01-02", "--from",
                                          "11:59", "--to", "12:01", str(path / "bus.jsonl.gz"), folder], text=True)
        assert "private" not in result and "pausing at page, ended" in result and "1 1 1 1" in result, result
    print("turn_pages tests passed")


if __name__ == "__main__":
    main()
