#!/usr/bin/env python3
"""Others talk on in the line in which somebody called, and the line so far is sent to the better reader at each breath, each time given up as they go on: 17 times in one line, none answered (the PM, #13331, 8243395965, 2). How often, what does it
cost, and what would have come of the first one had it been let to its end?

    python3 -B -I given_up_readings.py JOURNAL...      `pai-hear`'s journal, plain, gzip or xz, or a folder of such; no model, no word, no clock time printed
    python3 -B -I given_up_readings.py --test

By `reading.rs` a whole reading begins at each pause of a called line and is dropped with the first sound behind it (`Sound::Speaks`); the next one has all of the line once more. `whole.rs` writes a row for each, also for one that was given up:
"a whole line of 8.2 s, given up: …; 640 ms in all". Readings of one line: each longer than the one before, by no more than the time between the two and SLACK. One that was read ends the run.
In a run of given-up ones, what if the first had been let go on, and the next one only begun behind it, at the next breath? How long a reading takes goes by those that were read: the middle one of the twenty nearest in length.
**Bar, set before any run:**
  the sound sent in vain is a quarter and more of all that's sent, or a line in twenty of those read whole has three and more given up      worth a mend: one at a time
  neither      it was one bad line, nothing is built for the cost
  and what one at a time costs whoever calls: a reading that was read begins later where one they spoke on after is still out. In more than one in twenty of all that were read by over half a second: then only where others are known to talk
  and beside it: in half and more of the runs of three the first would have been there within 3 s      then its words are worth telling, though they talk on"""
import datetime, os, re, statistics, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed

ROW = re.compile(r"pai-hear(?:\[\d+\])?:.*a whole line of (\d+\.\d) s(, [^:]+)?: .*?; (\d+) ms in all")
SLACK, SOON_MS = 1.5, 3_000


def rows(lines):
    """(begun at, in seconds, how long the sound is, given up, how many ms it was out, whether it failed otherwise)."""
    days, last = 0, None
    for text in lines:
        found = ROW.search(text)
        if not found:
            continue
        unix = re.match(r"\s*(\d{10}\.\d+)", text)
        iso = re.match(r"\s*(\d{4}-\d\d-\d\dT\S+)", text)
        clock = re.search(r"(?<!\d)(\d\d):(\d\d):(\d\d(?:\.\d+)?)", text[: found.start()])
        if unix:
            at = float(unix[1])
        elif iso:
            at = datetime.datetime.fromisoformat(re.sub(r"([+-]\d\d)(\d\d)$", r"\1:\2", iso[1])).timestamp()
        elif clock:
            seconds = int(clock[1]) * 3600 + int(clock[2]) * 60 + float(clock[3])
            days += last is not None and seconds < last - 43_200
            last, at = seconds, days * 86_400 + seconds
        else:
            continue
        ended, ms = found[2] or "", int(found[3])
        yield at - ms / 1000, float(found[1]), "given up" in ended, ms, bool(ended) and "given up" not in ended


def runs(some):
    """The readings of one line, one behind the other; the last of them may have been read."""
    out = []
    for one in sorted(some):
        before = out[-1][-1] if out else None
        if before and before[2] and 0 <= one[1] - before[1] <= one[0] - before[0] + SLACK:
            out[-1].append(one)
        else:
            out.append([one])
    return out


def takes(read, long):
    near = sorted(read, key=lambda one: abs(one[1] - long))[:20]
    return statistics.median(one[3] for one in near)


def one_at_a_time(run, read):
    """(when the first would have been there, ms behind its beginning; how many would have been begun)."""
    first, free, many = None, None, 0
    for at, long, given, ms, _ in run:
        if free is None or at >= free:
            took = takes(read, long) if given else ms
            many, free = many + 1, at + took / 1000
            first = took if first is None else first
    return first, many


def later(run, read):
    """How many ms later the run's last one, that was read, would have begun."""
    free = None
    for at, long, given, ms, _ in run[:-1]:
        if free is None or at >= free:
            free = at + takes(read, long) / 1000
    return 0 if free is None else max(0, round(1000 * (free - run[-1][0])))


def report(some, out=print):
    some = list(some)
    read = [one for one in some if not one[2] and not one[4]]
    given = [one for one in some if one[2]]
    if len(read) < 20:
        out(f"{len(read)} readings that were read, {len(given)} given up: under 20 read, NOT COUNTED")
        return
    lines = runs(some)
    many = [sum(one[2] for one in run) for run in lines]
    sent, vain = sum(one[1] for one in some), sum(one[1] for one in given)
    out(f"{len(some)} whole readings in {len(lines)} lines: read {len(read)}, given up {len(given)}, failed otherwise {len(some) - len(read) - len(given)}\n")
    out(f"sound sent, minutes: {sent / 60:.1f}, of it in vain {vain / 60:.1f}, **{100 * vain / sent:.0f} of 100**")
    out(f"given up in one line: none {many.count(0)} · one or two {sum(one in (1, 2) for one in many)} · three and more {sum(one > 2 for one in many)} (**{100 * sum(one > 2 for one in many) / len(lines):.1f} of 100**) · the most {max(many)}\n")
    out("| a line of | read | took, ms: middle · nine in ten | given up | was out by then, ms: middle |\n|---|---:|---:|---:|---:|")
    for low, high in ((0, 3), (3, 6), (6, 12), (12, 10**6)):
        its, lost = (sorted(one[3] for one in kind if low <= one[1] < high) for kind in (read, given))
        whole = f"{statistics.median(its):.0f} · {its[int(len(its) * 0.9)]}" if its else "–"
        out(f"| {low} to {high} s |".replace(f" to {10**6} s", " s and more") + f" {len(its)} | {whole} | {len(lost)} | {f'{statistics.median(lost):.0f}' if lost else '–'} |")
    long = [run for run, lost in zip(lines, many) if lost > 2]
    let = [one_at_a_time(run, read) for run in long]
    soon = sum(first <= SOON_MS for first, _ in let)
    if long:
        out(f"\nthe {len(long)} runs of three and more, had each been let to its end: begun {sum(count for _, count in let)} instead of {sum(map(len, long))}; the first there after {statistics.median(first for first, _ in let):.0f} ms in the middle, within {SOON_MS / 1000:.0f} s in {soon}")
        whole = [run[-1][0] + run[-1][3] / 1000 - run[0][0] for run in long]
        out(f"from the first one's beginning to the last one's end, as it was: {statistics.median(whole):.1f} s in the middle, {max(whole):.1f} s at most")
    waits = [later(run, read) for run in lines if not run[-1][2] and not run[-1][4]]
    behind = sorted(wait for wait in waits if wait)
    slow = sum(wait > 500 for wait in waits)
    out(f"\nthe price, one at a time: of {len(waits)} that were read {len(behind)} would have begun later" + (f", by {statistics.median(behind):.0f} ms in the middle, {behind[int(len(behind) * 0.9)]} nine in ten" if behind else "") + f"; by over half a second {slow}, **{100 * slow / (len(waits) or 1):.1f} of 100: {'only where others are known to talk' if 20 * slow > len(waits) else 'held'}**")
    dear = 4 * vain >= sent or 20 * len(long) >= len(lines)
    out("\n**" + ("one at a time is worth a mend" if dear else "one bad line: nothing is built for the cost") + ("; its words are worth telling" if long and 2 * soon >= len(long) else "") + "**")


def test():
    row = lambda at, long, ms, ended="": f"{1_798_600_000 + at + ms / 1000:.3f} lamp pai-hear[7]: a whole line of {long:.1f} s{ended}: connected 40 ms, sent 10 ms, answered {'never' if ended else '500 ms'}, read never; {ms} ms in all\n"
    lost = ", given up"
    calls = [row(100 * n, 3.0, 700) for n in range(30)]
    bad = [row(5_000 + 1.5 * n, 4.7 + 1.5 * n, 400, lost) for n in range(6)] + [row(5_010, 14.0, 900)]
    other = [row(6_000, 4.0, 300, lost), row(6_100, 3.0, 300, lost), row(6_200, 2.0, 5_000, ", refused"), "1798600000.0 lamp pai-hear[7]: a secret word\n"]
    some = list(rows([*calls, *bad, *other]))
    lines = runs(some)
    assert len(some) == 40 and sorted(map(len, lines))[-1] == 7 and len(lines) == 34, sorted(map(len, lines))
    # Each takes 0.7 s, so with 1.5 s between two breaths every one of them would have come to its end.
    run = max(lines, key=len)
    first, many = one_at_a_time(run, [one for one in some if not one[2] and not one[4]])
    assert first == 700 and many == 7, (first, many)
    # With a breath each 0.3 s only each third is begun.
    quick = [(n * 0.3, 5.0 + n * 0.3, True, 200, False) for n in range(9)]
    assert one_at_a_time(quick, [(0, 5.0, False, 700, False)] * 20)[1] == 3
    # The last breath 0.3 s behind one that takes 0.7: it would have waited for the other 0.4 s.
    took = [(0, 5.0, False, 700, False)] * 20
    assert later([(10.0, 5.0, True, 100, False), (10.3, 5.3, False, 700, False)], took) == 400 and later([(10.0, 5.0, True, 100, False), (12.0, 7.0, False, 700, False)], took) == 0 and later(took[:1], took) == 0
    said = []
    report(some, said.append)
    text = "\n".join(said)
    assert "read 31, given up 8, failed otherwise 1" in text and "the most 6" in text and "secret" not in text and "17986" not in text, text
    assert "**one at a time is worth a mend; its words are worth telling**" in text, text
    assert "of 31 that were read 0 would have begun later; by over half a second 0, **0.0 of 100: held**" in text, text
    said.clear()
    report(rows([*calls, *[row(9_000 + 50 * n, 3.0, 700) for n in range(30)], *other[:2]]), said.append)
    assert "one bad line: nothing is built for the cost**" in said[-1], said
    assert list(rows(["Dec 31 23:59:59 lamp pai-hear[1]: a whole line of 2.0 s: connected 1 ms; 1000 ms in all", "Jan  1 00:00:01 lamp pai-hear[1]: a whole line of 2.0 s: connected 1 ms; 1000 ms in all"]))[1][0] == 86_400
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if not sys.argv[1:]:
        sys.exit(__doc__)
    every = []
    for name in (path for given in sys.argv[1:] for path in (sorted(os.path.join(given, one) for one in os.listdir(given)) if os.path.isdir(given) else [given])):
        with changed.opened(name) as file:
            every += rows(file)
    if not every:
        sys.exit("no whole reading in it: NOT COUNTED")
    report(every)


if __name__ == "__main__":
    main()
