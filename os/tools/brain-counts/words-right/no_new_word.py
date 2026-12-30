"""A call beside others stays open, the mind is asked again and again whose the words are, and there is no new word: how often, and for how long? (Builder 4, #13196,
30 Dec: one line asked about 45 times, 37 of them with the words of the time before, a minute of sound without a new word.)

  no_new_word.py RUN ... [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] [--over 5]     a list's folder, or a day's files: `hearing/line hearing/turn`

The mind is told how the words stand, and not how long ago the last one came. Of each line it was asked about (`hearing/line` with `since_name`):
  still     the longest stretch in which it was asked again with just the same words, from the first of those asks to the last, or to the line's end behind them. Asked
            once and then never again is none: there the answer may have been out all the time, and nobody knows what the reader had
  open      from its first ask to its end
A line counts from `--over` seconds of stillness on. No word is printed. **Set by Builder 4 before any run:** three such lines or fewer since the evening of the 29th, and it is left alone.
"""
import datetime, sys

from live_or_whole import ZONE, rows_of
from other_lamp import its_lines

TOPICS = ("hearing/line", "hearing/turn")


def stood(rows):
    """Of each line asked about: how often, how often with the same words as before, how long it stood still at most, and how long it was open behind its first ask."""
    lines = {}
    for row in rows:
        body, at = row["b"], row["at"]
        name = body.get("line")
        if not name:
            continue
        one = lines.get(name)
        if row["t"] == "hearing/line" and body.get("since_name") and body.get("words"):
            one = one or lines.setdefault(name, {"line": name, "first": at, "asked": 0, "same": 0, "words": None, "at": None, "since": at, "again": False, "still": 0, "end": None})
            if one["end"] is not None or at == one["at"]:
                continue        # the same message from two files. Its `until_us` can't say so: that is where the last word ended, the same in each ask with no new one
            words = tuple(body["words"].split())
            one["asked"] += 1
            if words == one["words"]:
                one["same"], one["again"] = one["same"] + 1, True
                one["still"] = max(one["still"], at - one["since"])
            else:
                one["words"], one["since"], one["again"] = words, at, False
            one["at"] = at
        elif one and one["end"] is None and (row["t"] == "hearing/line" and body.get("final") or row["t"] == "hearing/turn" and body.get("state") == "ended"):
            one["end"] = at
            if one["again"]:
                one["still"] = max(one["still"], at - one["since"])
    return list(lines.values())


def report(some, over_s, out=print):
    asked, same = sum(one["asked"] for one in some), sum(one["same"] for one in some)
    out(f"{len(some)} lines asked about whose words they are, {asked} times in all, {same} of them with the same words as the time before; {sum(one['end'] is None for one in some)} without their end in here")
    long = sorted((one for one in some if one["still"] >= over_s * 1000), key=lambda one: -one["still"])
    out(f"stood still for {over_s:g} s and more: {len(long)}" + ("" if len(long) > 3 else ", three or fewer: LEFT ALONE, by the bar"))
    if long:
        out("\n| first asked | line | asked | with the same words | stood still, s | open behind the first ask, s | words |\n|---|---|---:|---:|---:|---:|---:|")
    for one in long:
        opened = "-" if one["end"] is None else f"{(one['end'] - one['first']) / 1000:.1f}"
        out(f"| {datetime.datetime.fromtimestamp(one['first'] / 1000, ZONE):%d %b %H:%M:%S} | …{one['line'][-9:]} | {one['asked']} | {one['same']} | {one['still'] / 1000:.1f} | {opened} | {len(one['words'])} |")


def main(arguments):
    runs, take, given = [], None, {"--day": None, "--from": "00:00", "--to": "24:00", "--over": "5"}
    for a in arguments:
        if take:
            given[take], take = a, None
        elif a in given:
            take = a
        else:
            runs.append(a)
    rows = []
    for row in rows_of(runs, TOPICS):
        when = datetime.datetime.fromtimestamp(row["at"] / 1000, ZONE)
        if given["--from"] <= f"{when:%H:%M}" < given["--to"] and given["--day"] in (None, f"{when:%Y-%m-%d}"):
            rows.append(row)
    if not any(row["t"] == "hearing/turn" for row in rows) or not any(row["t"] == "hearing/line" for row in rows):
        raise SystemExit("NO RESULT: hearing/line or hearing/turn isn't in there for that time")
    some, its = stood(rows), its_lines([row for row in rows if row["t"] == "hearing/line"])
    report(some, float(given["--over"]))
    if theirs := [one for one in some if one["line"] in its]:
        print(f"\nof these the other lamp's, by its words: {len(theirs)} lines, {sum(one['still'] >= float(given['--over']) * 1000 for one in theirs)} of them that long")


if __name__ == "__main__":
    main(sys.argv[1:]) if len(sys.argv) > 1 else sys.exit(__doc__)
