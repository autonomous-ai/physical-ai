#!/usr/bin/env python3
"""Of the time until the mind asks whether somebody has finished: how much is the silence, how much the reader, and how much lies between?

    python3 -B -I the_ear.py --journal FILE... --bus BUS... [--from HH:MM] [--to HH:MM]      BUS as changed.py reads it, with hearing/turn and hearing/line; FILE as finished.py
    python3 -B -I the_ear.py --test

For each pause the mind asked about, from the last speech on:
  the pause   -> `hearing/turn` says that they pause
  the reader  -> `hearing/line` has the words of that pause for the first time (`until_us`)
  the way     -> the mind asks: when it does it writes itself how long they had been quiet by then ("quiet for … ms")
The recorder's clock against the programs' own is taken from what is stamped as it is sent. It prints counts and times: no word anybody said, no line's id."""
import argparse, bisect, collections, datetime, os, re, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed, finished

ZONE = datetime.timezone(datetime.timedelta(hours=7))
changed.WANTED = ("hearing/line", "hearing/turn", "call/pause", "call/verdict")
PARTS = ("the pause", "the reader", "the way")


def lay_out(told, journal):
    told = sorted(told, key=lambda one: one[0])
    # How far the recorder's clock is before the programs', by the moments they stamp: the middle of the nearest.
    stamps = [(at, at * 1000 - body["at_us"]) for at, topic, body in told if topic in ("call/pause", "call/verdict") and body.get("at_us")]
    times = [at for at, _ in stamps]

    def own(at):
        near = bisect.bisect(times, at)
        some = sorted(off for _, off in stamps[max(0, near - 5):near + 6])
        return at * 1000 - some[len(some) // 2]
    if not stamps:
        return []
    turns, lines, by = {}, {}, {}
    for at, topic, body in told:
        name = body.get("line")
        if topic == "hearing/turn" and body.get("state") == "pausing":
            turns.setdefault((name, body["since_us"]), own(at))
        elif topic == "hearing/line" and body.get("until_us") and not body.get("since_name"):
            lines.setdefault((name, body["until_us"]), own(at))
            by.setdefault((name, body["until_us"]), (body.get("sound") or {}).get("heard_by") or "not said")
    # The first question about each pause: the journal has when it was answered and how long that took.
    asks = collections.defaultdict(list)
    for at, text in journal:
        if found := finished.SAID.search(text):
            line, quiet, _, took = found.groups()
            asks[line].append((own(at) - int(took) * 1000, int(quiet)))
    out = []
    for (name, until), heard in lines.items():
        # Its quiet counts from the last *word*; of this very pause is the one that began as long ago as it says.
        fits = [(ask, quiet) for ask, quiet in asks.get(name, []) if abs(ask - quiet * 1000 - until) < 150_000]
        paused = turns.get((name, until))
        if not fits or paused is None:
            continue
        quiet = min(fits)[1]
        marks = [0, (paused - until) / 1000, (heard - until) / 1000, quiet]
        out.append({"by": by[name, until], "all": quiet, "parts": [b - a for a, b in zip(marks, marks[1:])]})
    return out


def tell(some):
    out = [f"{len(some)} pauses", "", "| by whom it was read | pauses | until it asks: middle, nine in ten | " + " | ".join(f"{part}: middle, nine in ten" for part in PARTS) + " |", "|---|---:|---:|" + "---:|" * len(PARTS)]
    at = finished.at
    for name in ("all", *sorted({one["by"] for one in some})):
        its = [one for one in some if name in ("all", one["by"])]
        out.append(f"| {name} | {len(its)} | {at([one['all'] for one in its], .5):.0f}, {at([one['all'] for one in its], .9):.0f} | "
                   + " | ".join(f"{at([one['parts'][n] for one in its], .5):.0f}, {at([one['parts'][n] for one in its], .9):.0f}" for n in range(3)) + " |")
    return "\n".join(out)


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--journal", nargs="+", required=True)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("--bus", nargs="+", required=True)
    args = asks.parse_args(argv)
    clock = lambda ms: datetime.datetime.fromtimestamp(ms / 1000, ZONE).strftime("%H:%M")
    inside = lambda row: args.begins <= clock(row[0]) < args.ends
    some = lay_out([row for run in args.bus for row in changed.rows(run) if inside(row)], [row for row in finished.rows(args.journal) if inside(row)])
    print(tell(some) if some else "no pause was found in both")


def test():
    base, told, journal = 1_798_000_000_000, [], []
    # The programs' clock is at 5,000 s as the recorder's is at `base`.
    us = lambda ms: 5_000_000_000 + ms * 1000
    row = lambda ms, topic, **body: told.append((base + ms, topic, body))
    for n, (reader, ask, who) in enumerate(((360, 380, "parakeet"), (480, 560, "nova"))):
        at = n * 10_000
        row(at + 210, "hearing/turn", line=f"l-{n}", state="pausing", since_us=us(at))
        row(at + reader, "hearing/line", line=f"l-{n}", until_us=us(at), words="secret", sound={"heard_by": who})
        row(at + ask + 1, "call/pause", line=f"l-{n}", until_us=us(at), finished="asked", at_us=us(at + ask + 1))
        journal.append((base + at + ask + 300, f"x pai-call: line l-{n}, quiet for {ask} ms, finished: Yes (asked, 300 ms)"))
        # The same pause asked about once more: only the first counts.
        journal.append((base + at + ask + 700, f"x pai-call: line l-{n}, quiet for {ask + 400} ms, finished: Yes (asked, 300 ms)"))
    some = lay_out(told, journal)
    got = {one["by"]: (one["all"], [round(part) for part in one["parts"]]) for one in some}
    assert got == {"parakeet": (380, [210, 150, 20]), "nova": (560, [210, 270, 80])}, got
    text = tell(some)
    assert "2 pauses" in text and "secret" not in text and "| nova | 1 | 560, 560 | 210, 210 | 270, 270 | 80, 80 |" in text, text
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
