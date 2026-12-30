"""In an open talk the better reader hears each line live, and its words are there 0.3 s behind the last pause. In 14 of 84 they took over a second (29 Dec, #13165). Why?

  live_late.py RUN ... --journal JOURNAL [--journal JOURNAL ...] [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] [--over 1.0] [--without-the-other-lamp]     RUN: a day's files or a list's folder, `hearing/turn hearing/line`

Each line that `nova` heard live, from its last pause to the first of its words told for that pause or for its end, as in live_or_whole.py. The late ones go to the first that fits:
  begun without it   the journal: no live connection as it began
  broke off          the journal: the reader is gone, or takes no more sound
  not in time        the journal: no last words within a second, so the whole line was sent
  not all of it      the journal: the reader hasn't had all of the sound, so the whole line was sent
  only at its end    nothing in the journal, and its words weren't told at the pause but with the line's end: the reader was asked, and nothing came of it while they paused
  late, and told     nothing in the journal, and told at the pause: the reader took that long
Then whether they come in bunches: how many lie within a minute of another late one, beside how many would if as many of the same lines were late by chance (the mean of 1,000 draws, the same each time).
In bunches it is the connection's or the service's minute, and not the line's.
Beside each its length and how long the line stayed open behind the pause. No word is printed, and no text of the journal but these kinds.
"""
import collections, datetime, gzip, random, statistics, sys

from live_or_whole import ZONE, rows_of
from other_lamp import its_lines

SAYS = (("begun without it", "no live connection as it began"), ("broke off", "speech to text is gone"), ("broke off", "takes no more sound"), ("not in time", "no last words in time"),
        ("not all of it", "has not had all of the sound"))
KINDS = ("begun without it", "broke off", "not in time", "not all of it", "only at its end", "late, and told")


def of_the_journal(path):
    """What `pai-hear` says of each line, of the kinds above alone; how many lines the journal has at all."""
    kinds, many = {}, 0
    with (gzip.open if path.endswith("gz") else open)(path, "rt", errors="replace") as stream:
        for text in stream:
            many += "pai-hear" in text
            for kind, words in SAYS:
                if words in text and "line " in text:
                    kinds.setdefault(text.split("line ", 1)[1].split(":", 1)[0].strip(), kind)
    return kinds, many


def lines_of(events):
    paused, first, over, by, long = {}, {}, {}, {}, {}
    for event in events:
        at, topic, b = event["at"], event["t"], event["b"]
        line = b.get("line")
        if topic == "hearing/turn" and b.get("state") == "pausing" and (line not in paused or b["since_us"] > paused[line][0]):
            paused[line] = (b["since_us"], at)
            first.pop(line, None)
        elif topic == "hearing/line" and line and not b.get("since_name"):
            sound = b.get("sound") or {}
            if sound.get("heard_by"):
                by.setdefault(line, sound["heard_by"])
            long[line] = sound.get("for_ms", long.get(line))
            if b.get("final"):
                over.setdefault(line, at)
            if b.get("words") and line in paused and b.get("again") in (None, "coming") and (b.get("final") or b.get("until_us") == paused[line][0]):
                first.setdefault(line, (at, bool(b.get("final"))))
    for line in over:
        if by.get(line) == "nova" and line in paused and line in first:
            at, final = first[line]
            yield line, at - paused[line][1], final, long.get(line), over[line] - paused[line][1], paused[line][1]


def near(times, within=60_000):
    """How many of them lie within a minute of another one."""
    times = sorted(times)
    return sum(any(abs(times[at + step] - one) <= within for step in (-1, 1) if 0 <= at + step < len(times)) for at, one in enumerate(times))


def main(arguments):
    without, arguments = "--without-the-other-lamp" in arguments, [a for a in arguments if a != "--without-the-other-lamp"]
    journals = [b for a, b in zip(arguments, arguments[1:]) if a == "--journal"]
    given, runs, take = {"--journal": None, "--day": None, "--from": "00:00", "--to": "24:00", "--over": "1.0"}, [], None
    for a in arguments:
        if take:
            given[take], take = a, None
        elif a in given:
            take = a
        else:
            runs.append(a)
    if not runs or not given["--journal"]:
        raise SystemExit(__doc__)
    kinds, many = {}, 0
    for path in journals:
        its, of_it = of_the_journal(path)
        kinds.update(its)
        many += of_it
    if not many:
        raise SystemExit("nothing of pai-hear in that journal: why a line was late would be made up")
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE)
    events = [e for e in rows_of(runs, ("hearing/turn", "hearing/line")) if (not given["--day"] or f"{clock(e['at']):%Y-%m-%d}" == given["--day"]) and given["--from"] <= f"{clock(e['at']):%H:%M}" < given["--to"]]
    if without:
        its = its_lines(events)
        events = [e for e in events if e["b"].get("line") not in its]
        print(f"left out, {len(its)} lines of the other lamp's by their words")
    lines = list(lines_of(events))
    if not lines:
        raise SystemExit("no line heard live there")
    late = sorted((one for one in lines if one[1] > float(given["--over"]) * 1000), key=lambda one: -one[1])
    why = {one[0]: kinds.get(one[0]) or ("only at its end" if one[2] else "late, and told") for one in late}
    print(f"{len(lines)} lines heard live, the middle {statistics.median(one[1] for one in lines) / 1000:.2f} s; {len(late)} over {given['--over']} s\n\n| why | late | of all heard live |\n|---|---:|---:|")
    every = collections.Counter(kinds.get(one[0]) or ("only at its end" if one[2] else "late, and told") for one in lines)
    for kind in KINDS:
        print(f"| {kind} | {sum(k == kind for k in why.values())} | {every[kind] if kind != 'late, and told' else '-'} |")
    draws = random.Random(1)
    chance = statistics.mean(near(draws.sample([one[5] for one in lines], len(late))) for _ in range(1000)) if late else 0
    print(f"\nin bunches: {near([one[5] for one in late])} of {len(late)} late ones lie within a minute of another; by chance {chance:.1f} would")
    print("\n| at | line | words behind the pause, s | why | speech in it, s | over behind the pause, s |\n|---|---|---:|---|---:|---:|")
    for line, took, _, long, open_, at in late:
        print(f"| {clock(at):%H:%M:%S} | …{line[-9:]} | {took / 1000:.2f} | {why[line]} | {'-' if long is None else f'{long / 1000:.1f}'} | {open_ / 1000:.2f} |")


if __name__ == "__main__":
    main(sys.argv[1:]) if len(sys.argv) > 1 else sys.exit(__doc__)
