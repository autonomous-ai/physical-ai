#!/usr/bin/env python3
"""How often has the lamp nothing to hold a look against, so that nothing can be found different there?

`where_it_looked.py` (29 Dec, 13:49): of 74 looks at a place away for ten minutes or more none found anything, of 90 away for two to ten minutes 11 did. The lamp keeps 32 places at most, and lets go of all that show somebody who
gave way to somebody else (`describe.rs`, `Describer::in_view`; so no picture of one person goes out beside one of another). What it let go of can't be different.

    python3 -B nothing_beside.py [--from HH:MM] [--to HH:MM] FILE...      FILE: `journalctl -o short-unix` (or short-iso-precise) of pai-thought, also .gz
    python3 -B nothing_beside.py --test

By the program's own line each minute, "descriptions in the last minute". Hour by hour, no word, nothing written.
**Set before the run.** Half or more of the looks with nothing beside them in the hours at the desk: the finds are lost there and not absent, and that is looked at before anything else for "alive beside somebody". Under a quarter: it
isn't that. *A place it sees for the first time counts here as well: there it can't be otherwise.*"""
import argparse
import collections
import datetime
import gzip
import re

ZONE = datetime.timezone(datetime.timedelta(hours=7))
LINE = re.compile(r"descriptions in the last minute: (\d+) asked, (\d+) written, (\d+) the same, (\d+) failed, (\d+) of a place it kept no picture of")
UNIX, ISO = re.compile(r"^(\d{9,}\.\d+)\s"), re.compile(r"^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?)([+-]\d\d:?\d\d|Z)")


def when(text):
    found = UNIX.match(text)
    if found:
        return datetime.datetime.fromtimestamp(float(found[1]), ZONE)
    found = ISO.match(text)
    return datetime.datetime.fromisoformat(found[1] + found[2].replace("Z", "+00:00")).astimezone(ZONE) if found else None


def count(lines, begin, end):
    hours = collections.defaultdict(lambda: [0, 0, 0, 0])
    for text in lines:
        said = LINE.search(text)
        at = when(text) if said else None
        if at and begin <= at.strftime("%H:%M") < end:
            asked, written, same, _, fresh = map(int, said.groups())
            for n, more in enumerate((asked, written, same, fresh)):
                hours[at.strftime("%d. %H:00")][n] += more
    return hours


def tell(hours):
    print("| hour | looks written down | with nothing beside them | of 100 | nothing had changed |\n|---|---:|---:|---:|---:|")
    for hour, (asked, _, same, fresh) in sorted(hours.items()):
        print(f"| {hour} | {asked} | {fresh} | {100 * fresh / asked if asked else 0:.0f} | {same} |")
    asked, fresh = (sum(row[n] for row in hours.values()) for n in (0, 3))
    if asked < 100:
        return print("\nfewer than 100 looks: too few")
    share = fresh / asked
    return print(f"\nall: {fresh} of {asked}, {100 * share:.0f} of 100: " + ("the finds are lost" if share >= 0.5 else "it isn't that" if share < 0.25 else "between"))


def test():
    line = lambda stamp, asked, fresh: f"{stamp} lamp pai-thought[7]: pai-thought: descriptions in the last minute: {asked} asked, 2 written, 3 the same, 0 failed, {fresh} of a place it kept no picture of, 0 with no word of how it stood, the longest 900 ms"
    lines = [line("1798510000.123456", 60, 40), line("2026-12-29T09:46:00.000001+07:00", 60, 20), line("2026-12-29T03:46:00+00:00", 5, 5), "1798510000.2 lamp x: another line", line("1798550000.0", 9, 9)]
    hours = count(lines, "08:00", "11:00")
    assert dict(hours) == {"29. 09:00": [120, 4, 6, 60], "29. 10:00": [5, 2, 3, 5]}, dict(hours)
    tell(hours)
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="24:00")
    given.add_argument("--test", action="store_true")
    given.add_argument("files", nargs="*")
    given = given.parse_args()
    if given.test:
        return test()
    lines = (text for name in given.files for text in (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")))
    return tell(count(lines, given.begin, given.to))


if __name__ == "__main__":
    main()
