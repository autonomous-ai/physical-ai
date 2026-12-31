#!/usr/bin/env python3
"""The second half of `a_shorter_thinking.py`, only for a way that held there: the sure moments of print 4693, eight times each way, today's question beside it (Quiet 2, 8255865862 on #13331). The lamp asks once, so a moment named every other
time is lost every other time, and "2 of 4" would have called that held.

    python3 -B a_shorter_thinking_sure.py MOMENTS --day YYYY-MM-DD --from HH:MM --to HH:MM --today PRINT --ways brief,first --check
    KEY=... python3 -B a_shorter_thinking_sure.py MOMENTS --day ... --from ... --to ... --today PRINT --ways brief,first          asks our Qwen, one at a time, in turns
    python3 -B a_shorter_thinking_sure.py --test

Prints numbers and the names of skills, no words of anybody.

**Bars, set on 31 December, 21:05, before any call.** A way is lossless here if
1. over all sure moments it names the lamp's pick at most three times less than today's question beside it;
2. no single one is named less than half as often as by today's question beside it.
A call that failed three times, or fewer than three sure moments: no verdict."""
import argparse, collections, contextlib, datetime, io, sys  # noqa: E401

import a_quick_sieve as sieve
import a_shorter_thinking as one_of
from with_me import ZONE

EACH = 8


def ask(sure, ways):
    hits, whole = collections.Counter(), True
    for again in range(EACH):
        for n, one, _ in sure:
            for step in range(len(ways)):
                way = ways[(step + again + n) % len(ways)]
                try:
                    rows = one_of.answer(one, way)
                except one_of.Refused as why:
                    print("refused:", why, flush=True)
                    return hits, False
                if rows is None:
                    print("call failed three times", flush=True)
                    whole = False
                    continue
                for row, name, tokens, _, _ in rows:
                    hits[row, n] += name == one["pick"]
                    hits[row, "tokens"] += tokens
                    hits[row, "calls"] += 1
    return hits, whole


def verdict(hits, sure, whole):
    rows = [row for row in (*one_of.WAYS, one_of.FREE) if hits[row, "calls"]]
    print(f"\n| the sure moment, of {EACH} | " + " | ".join(f"`{row}`" for row in rows) + " |\n|---|" + "---:|" * len(rows))
    for n, one, _ in sure:
        print(f"| {one['pick']} | " + " | ".join(str(hits[row, n]) for row in rows) + " |")
    print("| **all** | " + " | ".join(f"**{sum(hits[row, n] for n, _, _ in sure)}**" for row in rows) + " |")
    print("| tokens written, each | " + " | ".join(f"{hits[row, 'tokens'] / max(1, hits[row, 'calls']):.0f}" for row in rows) + " |\n")
    held, say = {}, {True: "HELD", False: "MISSED", None: "NO VERDICT"}
    for row in rows[1:]:
        every = whole and len(sure) >= 3
        a = sum(hits["today", n] - hits[row, n] for n, _, _ in sure) <= 3 if every else None
        b = all(2 * hits[row, n] >= hits["today", n] for n, _, _ in sure) if every else None
        held[row] = (a, b)
        print(f"- `{row}`: at most three fewer in all **{say[a]}** · none less than half as often **{say[b]}**")
    return held


def test():
    sure = [(n, {"pick": "sip-of-water"}, 8) for n in range(5)]
    real, turn = one_of.answer, collections.Counter()
    def made_up(one, way):
        turn[way] += 1
        # `brief` as good as today's; `first` names each moment only every other turn.
        right = way != "first" or (turn[way] - 1) // 5 % 2 == 0
        rows = [(way, "sip-of-water" if right else None, 100, False, 1.0)]
        return rows + [(one_of.FREE, None, 20, False, 0.5)] if way == "first" else rows
    one_of.answer = made_up
    try:
        with contextlib.redirect_stdout(io.StringIO()):
            held = verdict(*[(hits, sure, whole) for hits, whole in [ask(sure, ("today", "brief", "first"))]][0])
            assert held == {"brief": (True, True), "first": (False, True), one_of.FREE: (False, False)}, held
            assert set(verdict(collections.Counter({("today", "calls"): 1, ("brief", "calls"): 1}), sure, False)["brief"]) == {None}
        assert set(turn.values()) == {EACH * 5}
    finally:
        one_of.answer = real
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("moments", nargs="?")
    given.add_argument("--day", default="2026-12-30")
    given.add_argument("--from", dest="begin", default="08:00")
    given.add_argument("--to", default="20:00")
    given.add_argument("--today", help="print 4693")
    given.add_argument("--ways", default="brief,first")
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ways = ("today", *(way for way in ("brief", "first") if way in given.ways.split(",")))
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    picks, _ = one_of.plan(sieve.read(given.moments, ms(given.begin), ms(given.to)), sieve.todays(given.today))
    sure = [each for each in picks if each[2] is not None and each[2] >= sieve.SURE]
    print(f"{len(sure)} sure moments, {len(sure) * EACH * (len(ways) + ('first' in ways))} calls", flush=True)
    if not sure or len(ways) < 2:
        sys.exit("NOTHING TO ASK: the print is of other moments, or no way is named")
    if not given.check:
        hits, whole = ask(sure, ways)
        verdict(hits, sure, whole)
    return None


if __name__ == "__main__":
    main()
