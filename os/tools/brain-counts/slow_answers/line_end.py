#!/usr/bin/env python3
"""All is said, and the lamp waits 1.4 s until the line is over (Mood 2, #13392, 8257245237). How much of that is waited on purpose, and how much is somebody being asked?

    python3 -B line_end.py [--from HH:MM] [--to HH:MM] RUN...        RUN as slow.py reads it; no model
    python3 -B line_end.py --test

Of each line that was settled as the lamp's: from the last sound anybody made in it to its words. The parts, each from the end of the one before:
  quiet       the last sound -> the pause is told (`hearing/turn`, pausing). This alone is waited on purpose, 0.2 s in the code: less, and each breath asks
  the reader  -> the words up to there are told (`hearing/line` with that `until_us`): the speech reader has listened as far as they spoke
  to ask      -> the mind says that it asks whether they are done (`call/pause`, asked)
  the mind    -> its answer to that
  to its end  -> the line is over (`hearing/turn`, ended)
  its words   -> `hearing/line`, final
And who ended it: the mind's yes; or the sound alone, as the mind hadn't answered or couldn't say; then the rest up to the end is waited on purpose as well, up to 1.5 s, and stands apart as `the sound's own time`.
Numbers, clocks and the ends of line ids: no word anybody said."""
import argparse
import collections
import os
import statistics
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import slow

slow.WANTED = ("hearing/line", "hearing/turn", "call/verdict", "call/pause")
PARTS = ("quiet", "the reader", "to ask", "the mind", "the sound's own time", "to its end", "its words")


def ends(rows):
    """Each line that was the lamp's: its parts in ms, and who ended it."""
    rows = sorted(rows, key=lambda row: row[0])
    off = [at - body["at_us"] / 1_000 for at, topic, body in rows if topic == "call/pause" and body.get("at_us")]
    if not off:
        sys.exit("no call/pause in it: NOT COUNTED")
    off, lines = statistics.median(off), collections.defaultdict(list)
    for at, topic, body in rows:
        if body.get("line"):
            lines[body["line"]].append((at, topic, body))
    for name, its in lines.items():
        settled = [body["called"].get("open") for _, topic, body in its if topic == "call/verdict" and body.get("settled")]
        over = next((at for at, topic, body in its if topic == "hearing/turn" and body["state"] == "ended"), None)
        words = next((at for at, topic, body in its if topic == "hearing/line" and body.get("final")), None)
        quiet = [body["since_us"] for at, topic, body in its if topic == "hearing/turn" and body["state"] == "pausing" and over and at <= over]
        if not settled or not settled[-1] or words is None or not quiet:
            continue
        since = max(quiet)
        first = lambda topic, test: next((at for at, of, body in its if of == topic and at <= over and test(body)), None)
        of_it = lambda body: abs(body.get("until_us", 0) - since) < 1_000
        told = first("hearing/turn", lambda body: body["state"] == "pausing" and body["since_us"] == since)
        read = first("hearing/line", lambda body: not body.get("final") and of_it(body))
        asked = first("call/pause", lambda body: of_it(body) and body["finished"] == "asked")
        answers = [(at, body["finished"]) for at, topic, body in its if topic == "call/pause" and of_it(body) and at <= over and body["finished"] != "asked"]
        answer, by = (next((one for one in answers if one[1] == "yes"), answers[-1])) if answers else (None, None)
        yes = by == "yes"
        parts, now = {}, off + since / 1_000
        for part, at in zip(PARTS, (told, read, asked, answer, None if yes else over, over, words)):
            parts[part] = max(0, at - now) if at is not None else 0
            now = max(now, at) if at is not None else now
        yield {"line": name, "at": over, "parts": parts, "whole": now - off - since / 1_000,
               "by": "the mind's yes" if yes else "the sound, the mind couldn't say" if by == "not_known" else "the sound, no answer yet" if asked and not by else "after its no" if by == "no" else "the sound, never asked"}


def report(some, out=print):
    if not some:
        return out("no line that was the lamp's: NOT COUNTED")
    s = lambda ms: f"{ms / 1000:.2f}"
    middle = lambda values, of=.5: slow.middle(values, of)
    out(f"{len(some)} lines of the lamp's, from the last sound in it to its words: mean {s(statistics.fmean(one['whole'] for one in some))} s, middle {s(middle([one['whole'] for one in some]))}, nine in ten {s(middle([one['whole'] for one in some], .9))}\n")
    out("| part | mean, s | middle | nine in ten |\n|---|---:|---:|---:|")
    for part in PARTS:
        its = [one["parts"][part] for one in some]
        out(f"| {part} | {s(statistics.fmean(its))} | {s(middle(its))} | {s(middle(its, .9))} |")
    out("\n| who ended it | lines | middle, s | nine in ten |\n|---|---:|---:|---:|")
    kinds = collections.defaultdict(list)
    for one in some:
        kinds[one["by"]].append(one["whole"])
    for by, its in sorted(kinds.items(), key=lambda kind: -len(kind[1])):
        out(f"| {by} | {len(its)} | {s(middle(its))} | {s(middle(its, .9))} |")
    purpose = statistics.fmean(one["parts"]["quiet"] + one["parts"]["the sound's own time"] for one in some)
    out(f"\n**Waited on purpose: {s(purpose)} s in the mean; the rest, {s(statistics.fmean(one['whole'] for one in some) - purpose)} s, is somebody being asked or telling it.** The longest five: " + ", ".join(f"{slow.clock(one['at'])} {s(one['whole'])} …{one['line'][-8:]}" for one in sorted(some, key=lambda one: -one["whole"])[:5]))


def test():
    off, rows = 1_700_000_000_000, []
    def line(name, begins, pauses, over, words, called=True, read=None, asked=None, answer=None):
        at = lambda ms: off + begins + ms
        rows.append((at(-900), "hearing/turn", {"line": name, "state": "speaking", "since_us": (begins - 900) * 1_000}))
        # An earlier pause, after which they went on.
        rows.append((at(-500), "hearing/turn", {"line": name, "state": "pausing", "since_us": (begins - 700) * 1_000}))
        for ms in range(pauses, over, 100):
            rows.append((at(ms), "hearing/turn", {"line": name, "state": "pausing", "since_us": begins * 1_000}))
        if read:
            rows.append((at(read), "hearing/line", {"line": name, "final": False, "until_us": begins * 1_000, "words": "their words"}))
        for ms, finished in ((asked, "asked"), *([answer] if answer else [])):
            if ms:
                rows.append((at(ms), "call/pause", {"line": name, "until_us": begins * 1_000, "finished": finished, "at_us": (begins + ms) * 1_000}))
        rows.append((at(over), "hearing/turn", {"line": name, "state": "ended", "since_us": begins * 1_000}))
        rows.append((at(words), "hearing/line", {"line": name, "final": True, "words": "their words"}))
        rows.append((at(words + 50), "call/verdict", {"line": name, "settled": True, "called": {"open": called}}))
    line("yes", 10_000, 200, 1_110, 1_120, read=600, asked=650, answer=(1_100, "yes"))
    line("slow", 20_000, 200, 1_500, 1_510, read=600, asked=650)
    line("unasked", 30_000, 200, 600, 900)
    line("others", 40_000, 200, 900, 910, called=False, read=500, asked=510, answer=(890, "yes"))
    line("cant", 50_000, 200, 1_200, 1_210, read=500, asked=510, answer=(700, "not_known"))
    some = {one["line"]: one for one in ends(rows)}
    rounded = lambda name: [round(some[name]["parts"][part]) for part in PARTS]
    assert set(some) == {"yes", "slow", "unasked", "cant"}, some
    assert rounded("yes") == [200, 400, 50, 450, 0, 10, 10] and some["yes"]["by"] == "the mind's yes" and round(some["yes"]["whole"]) == 1_120, some["yes"]
    assert rounded("slow") == [200, 400, 50, 0, 850, 0, 10] and some["slow"]["by"] == "the sound, no answer yet", some["slow"]
    assert rounded("unasked") == [200, 0, 0, 0, 400, 0, 300] and some["unasked"]["by"] == "the sound, never asked", some["unasked"]
    assert rounded("cant") == [200, 300, 10, 190, 500, 0, 10] and some["cant"]["by"] == "the sound, the mind couldn't say", some["cant"]
    told = []
    report(list(some.values()), told.append)
    assert "**Waited on purpose: 0.64 s in the mean; the rest, 0.55 s," in told[-1] and not any("their" in one for one in told), told
    report([], told.append)
    assert "NOT COUNTED" in told[-1]
    print("all as it should be")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--from", dest="begins", default="00:00")
    args.add_argument("--to", dest="ends", default="99:99")
    args.add_argument("runs", nargs="+")
    args = args.parse_args()
    told = [row for run in args.runs for row in slow.rows(run) if args.begins <= slow.clock(row[0])[:5] < args.ends]
    print("\n".join(slow.missing(told, slow.WANTED)))
    report(list(ends(told)))


if __name__ == "__main__":
    main()
