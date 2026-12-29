#!/usr/bin/env python3
"""The page said "a talk with you is open" or "somebody is turned to you or talking with you", and nobody was: what in the lamp held it open? Counts and clocks alone; no word, no name, no id.

    what_opened_it.py --from 08:02 --to 11:18 BUS RECORD
    what_opened_it.py --test

Which pages are wrong is `page_lines.py`'s word (`check`), nothing of that is decided here. Each such page is followed back by the lamp's own topics: `world/state` (which of its facts stood), `voice/state`,
`call/verdict` (each early one too) and `hearing/turn`. The call looked at is the last one told before the page, within a minute.

| cause | what it is |
|---|---|
| a call that still stood | told early, and nobody had taken it back at that page. The world is right to take it for one |
| taken back, its voice still at it | the mind had said it is none after all, and the voice went on listening or thinking: `talk_open` goes by that too |
| taken back, its voice at rest | only the world still held the call: what `not_called` ends |
| never judged for good | neither taken back nor settled within two minutes: nothing would ever end it but the clock |
| its voice at it without a call | listening or thinking, no remark, and no call within a minute |
| a line nobody had judged | no call and its voice at rest: a line over, with no verdict for good at the page |
| a face held as turned | the talk wasn't open, only a face turned stood in the world |
| none of these | the world had one of its facts, and this script finds nothing behind it |
| not in the world | none of its facts stood in the newest `world/state` |

Where `world/state` wasn't recorded the other topics still say the cause; only a face held as turned can't be told then, and the column says so."""
import argparse
import base64
import bisect
import collections
import datetime
import json
import pathlib
import sys

import page_lines as pl

KINDS = {"in the picture: that a talk with it is open": "open", "that somebody is turned to it or talking with it": "with it"}
CALL_MS, SETTLED_MS, WORLD_MS, ONE_MS = 60_000, 120_000, 5_000, 15_000
CAUSES = ("a call that still stood", "taken back, its voice still at it", "taken back, its voice at rest", "never judged for good", "its voice at it without a call", "a line nobody had judged", "a face held as turned",
          "none of these", "not in the world")


class Bus(pl.Bus):
    def __init__(self):
        super().__init__()
        self.verdicts, self.turn, self.voice, self.facts = [], [], [], []

    def cut(self, topic, body):
        value = super().cut(topic, body)
        if topic == "call/verdict" and body.get("line"):
            called = body.get("called") or {}
            self.verdicts.append((self.now, body["line"], bool(called.get("open")), str(called.get("why")), bool(body.get("settled"))))
        elif topic == "hearing/turn" and body.get("line"):
            self.turn.append((self.now, body["line"], body.get("state")))
        elif topic == "voice/state":
            self.voice.append((self.now, body.get("state") in ("listening", "thinking") and not body.get("remark")))
        elif topic == pl.WORLD:
            self.facts.append((self.now, value))
        return value

    def settle(self):
        super().settle()
        for one in (self.verdicts, self.turn, self.voice, self.facts):
            one.sort(key=lambda row: row[0])


def newest(rows, at):
    n = bisect.bisect_right(rows, at, key=lambda row: row[0])
    return rows[n - 1] if n else None


def why(bus, at):
    """(cause, why it was called, s since that call, s since it was taken back) of a page at `at`, on the bus's clock."""
    stood = newest(bus.facts, at)
    known = stood and at - stood[0] <= WORLD_MS
    if known and not stood[1]:
        return "not in the world", "", None, None
    if known and stood[1] == ("a face turned",):
        return "a face held as turned", "", None, None
    now = newest(bus.voice, at)
    at_it = bool(now and now[1])
    calls = [one for one in bus.verdicts if at - CALL_MS <= one[0] <= at and one[2]]
    if calls:
        told, line, _, by, _ = calls[-1]
        # Each verdict tells the whole of it, so the next one on that line without a call takes it back.
        its = [one for one in bus.verdicts if one[1] == line and told < one[0] <= told + SETTLED_MS]
        back = next((one[0] for one in its if not one[2]), None)
        if back is not None and back <= at:
            cause = "taken back, its voice still at it" if at_it else "taken back, its voice at rest"
        elif back is None and not calls[-1][4] and not any(one[4] for one in its):
            cause = "never judged for good"
        else:
            cause = "a call that still stood"
        return cause, by, (at - told) / 1000, (at - back) / 1000 if back is not None and back <= at else None
    if at_it:
        return "its voice at it without a call", "", None, None
    state = {}
    for when, line, how in bus.turn:
        if at - SETTLED_MS <= when <= at:
            state[line] = how
    judged = {one[1] for one in bus.verdicts if one[4] and one[0] <= at}
    if any(how == "ended" and line not in judged for line, how in state.items()):
        return "a line nobody had judged", "", None, None
    return "none of these", "", None, None


def stood(bus, at):
    """The line of the call a page at `at` stood on, with how long that line was told as called: from the first time to when it was taken back or settled; and how often it was told so."""
    calls = [one for one in bus.verdicts if at - CALL_MS <= one[0] <= at and one[2]]
    if not calls:
        return {}
    line = calls[-1][1]
    its = [one for one in bus.verdicts if one[1] == line]
    first = next(one[0] for one in its if one[2])
    over = next((one[0] for one in its if one[0] > calls[-1][0] and (not one[2] or one[4])), None)
    return {line: (None if over is None else (over - first) / 1000, sum(one[2] for one in its))}


def had(bus, at):
    stood = newest(bus.facts, at)
    return set(stood[1]) if stood and at - stood[0] <= WORLD_MS else {"not recorded"}


def tell(mine, bus, shift):
    clock = lambda at: f"{datetime.datetime.fromtimestamp(at / 1000, pl.ZONE):%H:%M:%S}"
    count, times, stretches = collections.Counter(), collections.Counter(), []
    pages = both = 0
    for at, _, text in mine:
        kinds = [KINDS[kind] for kind, what in pl.check(text, at + shift, bus) if kind in KINDS and what]
        if not kinds:
            continue
        pages, both = pages + 1, both + (len(kinds) == 2)
        cause, by, since, back = why(bus, at + shift)
        count[cause] += 1
        old = stretches[-1] if stretches else None
        if old and old["cause"] == cause and at - old["to"] <= ONE_MS:
            old.update(to=at, pages=old["pages"] + 1, back=back if back is not None else old["back"], facts=old["facts"] | had(bus, at + shift))
        else:
            times[cause] += 1
            stretches.append({"from": at, "to": at, "pages": 1, "cause": cause, "by": by, "since": since, "back": back, "facts": had(bus, at + shift), "calls": {}})
        stretches[-1]["calls"] |= stood(bus, at + shift)
    print(f"{len(mine)} pages, {pages} with one of the two wrong, {both} with both.\n\n| what held it | pages | times |\n|---|---:|---:|")
    for cause in CAUSES:
        print(f"| {cause} | {count[cause]} | {times[cause]} |")
    some = lambda s: "" if s is None else f"{s:.0f} s"
    print("\n| clock | pages | what held it | the world had | called by | since that call, first page | since it was taken back, last page | lines called | each told as called for, and how often |\n|---|---:|---|---|---|---:|---:|---:|---|")
    for one in stretches:
        print(f"| {clock(one['from'])} to {clock(one['to'])} | {one['pages']} | {one['cause']} | {', '.join(sorted(one['facts']))} | {one['by']} | {some(one['since'])} | {some(one['back'])} | {len(one['calls']) or ''} | {' · '.join(f"{some(long) or 'never over'}, {often}" for long, often in one['calls'].values())} |")
    if not bus.verdicts or not bus.voice or not bus.turn:
        print("\n**`call/verdict`, `voice/state` or `hearing/turn` isn't in these files. No count.**")
    return dict(count)


def test():
    t = 1_800_000_000_000
    page = 'x\nSomebody is turned to you or talking with you now.\nThe picture: {"conversation_open":true}'

    def made(verdicts=(), voice=(), turns=(), open_=True, turned=0, world=True, packed=False):
        bus = Bus()
        bus.world = t, t + 400_000
        def send(s, topic, **body):
            row = {"t": topic, "at": int(t + s * 1000), "b": body}
            if packed:
                row = {"header": {"topic": topic, "at_unix_ms": row["at"]}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}
            bus.take(json.dumps(row).encode())
        send(1, "call/verdict", line="old", settled=True, called={"open": False}, said_to="person")
        send(1, "voice/state", state="resting")
        send(1, "hearing/turn", line="old", state="ended")
        for s in range(0, 300):
            send(s, "gate/senses", open=True)
            send(s, "humans/faces/tracked", faces=[])
            if world:
                send(s, "world/state", conversation_open=open_, facing_lamp=turned, signals={})
        for s, line, called, settled in verdicts:
            send(s, "call/verdict", line=line, settled=settled, called={"open": called, "why": "name"} if called else {"open": False}, said_to=None if called else "person")
        for s, state, remark in voice:
            send(s, "voice/state", state=state, remark=remark)
        for s, line, state in turns:
            send(s, "hearing/turn", line=line, state=state)
        bus.settle()
        return bus

    # Wrong at 200 s in each: the first call is settled as none, so nobody was with it.
    called, no, final = (190, "a", True, False), (195, "a", False, False), (210, "a", False, True)
    listens = (190, "listening", False)
    for how, want in (({"verdicts": [called, final], "voice": [listens]}, CAUSES[0]), ({"verdicts": [called, no, final], "voice": [listens]}, CAUSES[1]), ({"verdicts": [called, no, final], "voice": [listens, (196, "resting", False)]}, CAUSES[2]),
                      ({"verdicts": [called, no, final], "voice": [(196, "listening", True)]}, CAUSES[2]), ({"verdicts": [called]}, CAUSES[3]), ({"voice": [listens]}, CAUSES[4]),
                      ({"verdicts": [(100, "a", True, False), (101, "a", False, True)], "voice": [listens]}, CAUSES[4]), ({"turns": [(180, "b", "speaking"), (195, "b", "ended")]}, CAUSES[5]),
                      ({"turns": [(180, "b", "speaking"), (195, "b", "ended")], "verdicts": [(196, "b", False, True)]}, CAUSES[7]), ({"open_": False, "turned": 1}, CAUSES[6]), ({"open_": False}, CAUSES[8]),
                      ({"world": False}, CAUSES[7]), ({"world": False, "verdicts": [called, no, final], "voice": [listens]}, CAUSES[1]), ({"verdicts": [called, no, final], "voice": [listens], "packed": True}, CAUSES[1])):
        bus = made(**how)
        got = tell([(t + 200_000, "r", page), (t + 203_000, "r", page)], bus, 0)
        assert got == {want: 2}, (how, got)
    # Somebody was with it: the page is right and isn't counted.
    assert tell([(t + 200_000, "r", page)], made(verdicts=[called, (210, "a", True, True)], voice=[listens]), 0) == {}
    # One line called twice over 17 s, and a second one behind it: how long each stood.
    bus = made(verdicts=[(180, "a", True, False), (190, "a", True, False), (197, "a", False, False), (199, "b", True, False), (210, "b", False, True)])
    assert [stood(bus, t + s * 1000) for s in (150, 195, 200)] == [{}, {"a": (17, 2)}, {"b": (11, 1)}]
    # Two clocks: the bus runs 5 s ahead of the record.
    assert tell([(t + 191_000, "r", page)], made(verdicts=[called, no, final], voice=[listens]), 5_000) == {CAUSES[1]: 1}
    print("\nok")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--from", dest="since")
    p.add_argument("--to")
    p.add_argument("--test", action="store_true")
    p.add_argument("bus", nargs="?", type=pathlib.Path)
    p.add_argument("record", nargs="?", type=pathlib.Path)
    args = p.parse_args()
    if args.test:
        return test()
    if not (args.since and args.to and args.bus and args.record):
        sys.exit(__doc__)
    given, answered = pl.pages(pl.rows([args.record], "day.*.jsonl*"))
    if not given:
        sys.exit("no page in the record")
    day = datetime.datetime.fromtimestamp(given[-1][0] / 1000, pl.ZONE)
    since, until = (int(day.replace(hour=int(told[:2]), minute=int(told[3:]), second=0, microsecond=0).timestamp() * 1000) for told in (args.since, args.to))
    bus = Bus()
    bus.world = since - CALL_MS, until + CALL_MS
    for line in pl.rows([args.bus], "*.jsonl*"):
        bus.take(line)
    bus.settle()
    shifts = sorted(at - answered[name] for at, name in zip(bus.at["thought/step"], bus.what["thought/step"]) if name in answered)
    if not shifts:
        sys.exit("no step stands in both, so the clocks can't be laid on each other")
    return tell([one for one in given if since <= one[0] < until], bus, shifts[len(shifts) // 2])


if __name__ == "__main__":
    main()
