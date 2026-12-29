#!/usr/bin/env python3
"""A sleeping lamp whose name is written already, and which sleeps on until the line is over: how long, and what it would cost to wake at once.

    waits_for_its_end.py [--from HH:MM --to HH:MM] BUS...

BUS as `asleep_told.py` reads it. A sleeping lamp's ear tells the words of a line only once "Lamp" is written among them, also while they still
speak. `pai-gate` wakes it by the settled `call/verdict`, which comes when the line is over. Beside a television that can be long after.
For each line begun in its sleep in which "lamp" was told, in seconds behind the first telling: when the line was over and when the lamp was awake.
  would have woken it for nothing   the name was told before the line's end, and in its end the line wasn't for the lamp, or was a "stop" or "wait"
Prints times and codes, never a word that was heard. Asks no model and writes nothing.

The bars, set before the first run:
  worth a mend   5 wakings or more that came over 2 s behind the name's first telling
  harmless       0 lines that would have woken it for nothing"""
import argparse, statistics, time
from asleep_told import LAMP, rows, state

LONG_S = 2


def lines(told):
    """Each line in which "lamp" was told while the lamp slept: when that was, when it was over, how it was settled, and when the lamp was awake."""
    now, open_, out = None, {}, []
    for at, _, topic, body in told:
        if topic == "gate/senses":
            was, now = now, state(body)
            if now == "awake" and was in ("opened", "asleep"):
                # The newest of them that called; one judged only behind the waking has been read again by then.
                called = [one for one in open_.values() if one["for_it"]]
                if called:
                    called[-1]["awake"] = at
                open_ = {}
            elif now == "asleep":
                open_ = {}
        elif topic == "hearing/line" and body.get("line") and now == "opened" and body.get("opened") != "typed":
            one = open_.get(body["line"])
            if one is None and LAMP.search(body.get("words") or ""):
                one = open_[body["line"]] = {"at": at, "over": None, "for_it": None, "awake": None}
                out.append(one)
            if one and body.get("final"):
                one["over"] = one["over"] or at
        elif topic == "call/verdict" and body.get("settled") and body.get("line") in open_:
            stops = body.get("kind") in ("stop", "pause")
            open_[body["line"]]["for_it"] = bool((body.get("called") or {}).get("open")) and not stops
    return out


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--from", dest="since"), ask.add_argument("--to", dest="until"), ask.add_argument("bus", nargs="+")
    args = ask.parse_args()
    clock = lambda at: time.strftime("%H:%M:%S", time.localtime(at / 1000))
    all_ = []
    for bus in args.bus:
        told = sorted(rows(bus), key=lambda row: row[0])
        told = [row for row in told if (args.since or "") <= clock(row[0])[:5] <= (args.until or "99")]
        here = lines(told)
        print(f"{'/'.join(bus.split('/')[-2:])}: {len(here)} lines with \"lamp\" told while it slept\n\n| its name told | the line over, s | awake, s | |\n|---|---:|---:|---|")
        for one in here:
            behind = lambda what: "-" if one[what] is None else f"{(one[what] - one['at']) / 1000:.1f}"
            early = one["over"] is None or one["over"] > one["at"]
            what = "never settled" if one["for_it"] is None else "for the lamp" if one["for_it"] else "**not for it, told early**" if early else "not for it"
            print(f"| {clock(one['at'])} | {behind('over')} | {behind('awake')} | {what} |")
            one["early"] = early
        print()
        all_ += here
    waits = [(one["awake"] - one["at"]) / 1000 for one in all_ if one["awake"]]
    if not waits:
        raise SystemExit("no waking behind a line with its name in it: nothing is counted")
    long = sum(wait > LONG_S for wait in waits)
    wrong = sum(one["early"] and one["for_it"] is False for one in all_)
    print(f"{len(waits)} wakings, the middle {statistics.median(waits):.1f} s behind its name's first telling, the longest {max(waits):.1f}")
    print(f"over {LONG_S} s: {long}, bar 5: {'worth a mend' if long >= 5 else 'too few'}")
    print(f"would have woken it for nothing: {wrong} of {sum(one['early'] for one in all_)} told before their end, bar 0: {'missed' if wrong else 'held'}")
    print(f"never settled: {sum(one['for_it'] is None for one in all_)}")


if __name__ == "__main__":
    main()
