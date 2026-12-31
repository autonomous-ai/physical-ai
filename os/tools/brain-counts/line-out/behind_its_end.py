#!/usr/bin/env python3
"""A line is over, and its words come 6.0 s later: twice in the night of 31 December, one of them in no gap of the connection (tests-9674, #13331, 8242063816). 5 s is what a connection may take to open, and some 1 s a line takes to be read whole. How often does somebody wait for that?

    python3 -B -I behind_its_end.py [--from HH:MM --to HH:MM] [--journal FILE_OR_FOLDER ...] BUS ...      no model, no word printed
    python3 -B -I behind_its_end.py --test

Topics: hearing/line hearing/turn call/verdict. Counted are lines settled as called: from `hearing/turn` ended to the line's first final message.
By reading `ear.rs` and `talk.rs`: a line whose connection isn't open yet as it ends still waits for it, up to 5 s, and is read whole only then. Since 26709371fd (30 December) it no longer waits for a second one; the builds of that night didn't have it.
With the journal each wait of 3 s and more has a cause, by what stands there from 6 s before the line's end to its words:
  in a gap         the ear had no connection, and the talk or the thinking failed as well (`who_lost_it.py`): the line out, nothing here would help
  the ear alone    a connection of the ear's didn't open, everything else went on: read whole at once, the words had been there after some 1 s
  neither          the reader took so long
Bar, set before any run: "the ear alone" and "neither" together in 1 of 100 called lines and more, and it's worth a mend in the ear, for the laptop team to say. Fewer: nothing is built. Under 200 called lines: no verdict."""
import argparse, collections, datetime, os, statistics, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed, who_lost_it, why_it_took_them

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("hearing/line", "hearing/turn", "call/verdict")
LONG = 3_000


def waits(bus):
    over, first, called = {}, {}, set()
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        name = body.get("line")
        if topic == "hearing/turn" and body.get("state") == "ended":
            over.setdefault(name, at)
        elif topic == "hearing/line" and body.get("final"):
            first.setdefault(name, at)
        elif topic == "call/verdict" and body.get("settled"):
            (called.add if (body.get("called") or {}).get("open") else called.discard)(name)
    return sorted((over[name], first[name]) for name in called if name in over and name in first)


def in_the_day(at):
    """Seconds of the day in the office, of a journal's time (`who_lost_it.rows`) or of the bus's in ms: a record is shorter than a day."""
    return at % 86_400 if at > 10**10 else (at + 7 * 3600) % 86_400


def why(since, until, told):
    near = [program for at, _, program, failed in told if failed and (in_the_day(at) - in_the_day(since / 1000 - 6)) % 86_400 <= (until - since) / 1000 + 6.5]
    if "pai-hear" not in near:
        return "neither"
    return "in a gap" if set(near) - {"pai-hear"} else "the ear alone"


def report(rows, told, out=print):
    took = [max(0, read - over) for over, read in rows]
    if not rows:
        return out("no called line: NOT COUNTED")
    out(f"{len(rows)} called lines, from their end to their first words {statistics.median(took) / 1000:.2f} s in the middle, nine in ten {sorted(took)[9 * len(took) // 10] / 1000:.2f} s\n")
    out("| under 1 s | 1 to 3 s | 3 to 5.5 s | 5.5 to 6.5 s | longer |\n|---:|---:|---:|---:|---:|")
    out("| " + " | ".join(str(sum(low <= ms < high for ms in took)) for low, high in ((0, 1_000), (1_000, LONG), (LONG, 5_500), (5_500, 6_500), (6_500, 10**9))) + " |")
    long = [(over, read) for over, read in rows if read - over >= LONG]
    if told is None:
        return out(f"\n**without a journal no cause can be told: {len(long)} of {len(rows)} waited 3 s and more**")
    causes = collections.Counter(why(over, read, told) for over, read in long)
    out("\nof 3 s and more: " + " · ".join(f"{cause} {causes[cause]}" for cause in ("in a gap", "the ear alone", "neither")))
    ours = causes["the ear alone"] + causes["neither"]
    out("\n**" + ("under 200 called lines: no verdict" if len(rows) < 200 else "worth a mend in the ear" if 100 * ours >= len(rows) else "nothing is built") + f": {ours} of {len(rows)} outside a gap**")


def test():
    at = 1_798_650_000_000  # 31 Dec 2026, 00:00 in the office
    line = lambda n, start, took, called=True: [(start, "hearing/turn", {"line": n, "state": "ended"}), (start + took, "hearing/line", {"line": n, "final": True, "words": "a secret"}), (start + took + 9, "hearing/line", {"line": n, "final": True, "again": "better"}), (start + took + 10, "call/verdict", {"line": n, "settled": True, "called": {"open": called}})]
    bus = [*line("quick", at + 10_000, 300), *line("gap", at + 60_000, 6_000), *line("alone", at + 120_000, 6_000), *line("slow", at + 180_000, 4_000), *line("others", at + 240_000, 9_000, called=False)]
    journal = [f"Dec 31 {clock} lamp {program}[1]: {what}\n" for clock, program, what in (("00:01:01", "pai-hear", "speech to text: no connection in time"), ("00:01:03", "pai-thought", "step 4: failed: transport"), ("00:02:03", "pai-hear", "a reader of the talk: speech to text: no connection in time"), ("00:03:00", "pai-hear", "line x: read live by nova"))]
    told, rows, said = list(who_lost_it.rows(journal)), waits(bus), []
    assert [read - over for over, read in rows] == [300, 6_000, 6_000, 4_000], rows
    assert [why(over, read, told) for over, read in rows[1:]] == ["in a gap", "the ear alone", "neither"]
    report(rows, told, said.append)
    assert "| 1 | 0 | 1 | 2 | 0 |" in said and "no verdict: 2 of 4" in said[-1] and "secret" not in "".join(said), said
    report(rows + rows[:1] * 196, told, said.append)
    assert "worth a mend in the ear: 2 of 200" in said[-1]
    report(rows + rows[:1] * 200, told, said.append)
    assert "nothing is built: 2 of 204" in said[-1]
    report(rows, None, said.append)
    assert "no cause can be told: 3 of 4" in said[-1]
    print("all as it should be")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("bus", nargs="*"), asks.add_argument("--from", dest="since"), asks.add_argument("--to", dest="until"), asks.add_argument("--journal", nargs="+"), asks.add_argument("--test", action="store_true")
    given = asks.parse_args()
    if given.test:
        return test()
    if not given.bus:
        asks.error("which records? With --journal, put BUS before it")
    changed.WANTED, every = TOPICS, []
    minute = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M")
    for name in given.bus:
        every += waits([row for row in why_it_took_them.rows([name]) if (not given.since or minute(row[0]) >= given.since) and (not given.until or minute(row[0]) < given.until)])
    report(every, who_lost_it.journals(given.journal) if given.journal else None)


if __name__ == "__main__":
    main()
