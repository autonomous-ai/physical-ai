#!/usr/bin/env python3
"""Smart Turn over a day among people, in one go: finished.py, ended_by.py, what_held_it.py and by_the_sound.py, each with the other lamp's lines and without. No model, no word printed.

    python3 -B the_day.py [--from HH:MM] [--to HH:MM] --journal FILE [--journal ...] BUS...      FILE as finished.py, also in pieces that overlap; BUS as changed.py
    python3 -B the_day.py --test

On 30 Dec a second lamp stood beside ours and the two talked with each other (the PM, #13165 8205033971: every count of that day twice). Its lines are told by their words, by Hear 2's `other_lamp.py`, taken over to
the letter. **The bars go by the table without them.** It hardly takes a person's line for the lamp's, and misses some of the lamp's scraps: so what is left is people's for the most part and not all of it.
From when to when the journal and the record reach stands on top: a count over a morning whose journal is gone would look like one of a quiet morning."""
import argparse, datetime, re, sys
import by_the_sound, changed, ended_by, finished, other_lamp, what_held_it

LINE = re.compile(r"pai-call: line (\S+?)[,: ]")


def its_lines(bus):
    return other_lamp.its_lines({"t": topic, "b": body} for _, topic, body in bus)


def without(journal, bus, its):
    of = lambda text: (found := LINE.search(text)) and found[1]
    return [row for row in journal if of(row[1]) not in its], [row for row in bus if row[2].get("line") not in its]


def four(journal, bus):
    some, answers, alone = finished.lay_out(journal)
    ended, slow = ended_by.by_the_journal(journal)
    of_the_bus = ended_by.with_the_bus(ended, bus)
    return "\n".join([f"{answers} answers of the model at a pause, {alone} of them without a line of its door\n", *finished.tell("for the lamp", [one for one in some if one["called"]]), *finished.tell("every line", some),
                      "## which question ended it\n", f"{len(ended)} lines the mind ended, {len(of_the_bus)} of them on the bus of these hours\n", ended_by.tell(of_the_bus, slow), "\n## what held it\n", what_held_it.tell(what_held_it.lines(bus)),
                      "\n## by the sound\n", by_the_sound.tell(by_the_sound.lay_out(journal)), ""])


def both(journal, bus):
    clock = lambda ms: datetime.datetime.fromtimestamp(ms / 1000, finished.ZONE).strftime("%H:%M")
    reach = lambda rows: f"{clock(rows[0][0])} to {clock(rows[-1][0])}, the longest gap {max((b[0] - a[0] for a, b in zip(rows, rows[1:])), default=0) / 60_000:.0f} min" if rows else "NOTHING"
    its = its_lines(bus)
    mine = without(journal, bus, its)
    return "\n".join([f"the journal: {reach(journal)} · the record: {reach(bus)}\n{len(its)} lines of the other lamp's, by their words\n", "# without the other lamp: the bars go by this\n", four(*mine), "# with it\n", four(journal, bus)])


def test():
    base = 1_798_000_000_000
    said = lambda ms, line, quiet, word, took: (base + ms, f"x pai-call: line {line}, quiet for {quiet} ms, finished: {word} (asked, {took} ms), by the sound 90 of 100")
    called = lambda ms, line: (base + ms, f"x pai-call: line {line} settled: called by Name after 3 ms (best hearing none)")
    heard = lambda ms, line, words, until=None: (base + ms, "hearing/line", {"line": line, "words": words, "start_us": ms * 1000, **({"until_us": until} if until else {"final": True})})
    journal = [said(1_000, "a", 400, "Yes", 300), called(1_100, "a"), said(90_000, "o", 400, "Yes", 900), called(90_100, "o")]
    bus = [heard(800, "a", "What time is it?", 500_000), heard(1_200, "a", "What time is it?"), heard(89_500, "o", "Ask me again in a moment.", 89_000_000), heard(90_300, "o", "Sorry. Ask me again in a moment.")]
    assert its_lines(bus) == {"o"}
    text = both(journal, bus)
    first, second = text.split("# with it\n")
    assert "1 lines of the other lamp's" in first and "## for the lamp: 1 lines on 1 occasions, told as finished after 700 ms" in first and "1 lines the mind ended, 1 of them on the bus" in first, text
    assert "## for the lamp: 2 lines on 2 occasions" in second and "2 lines the mind ended, 2 of them on the bus" in second, text
    assert "the longest gap 1 min" in first and "the journal: NOTHING" in both([], bus), text
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("--journal", action="append", required=True)
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda ms: datetime.datetime.fromtimestamp(ms / 1000, finished.ZONE).strftime("%H:%M")
    inside = lambda rows: sorted((row for row in rows if args.begins <= clock(row[0]) < args.ends), key=lambda row: row[0])
    changed.WANTED = ("hearing/line", "voice/line", "call/pause", "call/verdict")
    print(both(inside(finished.rows(args.journal)), inside(row for run in args.runs for row in changed.rows(run))))


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
