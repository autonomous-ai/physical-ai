#!/usr/bin/env python3
"""How many of the lamp's second looks ("what it sees", `describe.rs`) brought anything? By the journal of `pai-thought` alone.

    python3 -B -I second_looks.py [--day YYYY-MM-DD] [--part HH:MM-HH:MM ...] FILE...    FILE: `journalctl -o short-unix` (or short-iso-precise) of pai-thought, also .gz
    python3 -B -I second_looks.py --test

Every 10 s, whether or not a thought runs, the lamp sends its newest picture to the model to have it written down, beside the one it wrote down last of the same place. The model says "the same", or writes
what it sees. Once a minute the journal counts them, with no word of what was seen; this adds these minutes up. *The same* is a picture sent for nothing: the most that asking only of a changed picture can save.
*Nothing to compare* are the looks at a place it had no picture of (its head stood elsewhere, or the picture was let go); these are written down whatever changed, so a gate on change doesn't save them.
*Known without asking* (since the evening of 30 December) are the times, one in 10 s at most, that a place showed nothing else than at its last answer and nothing was sent."""
import argparse, datetime, gzip, re, sys, tempfile

ZONE = datetime.timezone(datetime.timedelta(hours=7))
LINE = re.compile(r"pai-thought: descriptions in the last minute: (\d+) asked, (\d+) written, (\d+) the same, (\d+) failed, (\d+) of a place it kept no picture of, (\d+) with no word of how it stood(?:, the longest \d+ ms, (\d+) not asked)?")
STEPS = re.compile(r"pai-thought: (\d+) of (\d+) steps carried a picture in the last minute")
NAMES = ("asked", "written", "the same", "failed", "nothing to compare", "known without asking")


def rows(files):
    """(the time in seconds, the row), each row once: a day is copied away in pieces that overlap."""
    had = set()
    for name in files:
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            for text in file:
                if "in the last minute" not in text or text in had:
                    continue
                had.add(text)
                head = text.split(" ", 1)[0]
                try:
                    yield float(head) if re.fullmatch(r"\d+\.\d+", head) else datetime.datetime.fromisoformat(head).timestamp(), text
                except ValueError:
                    continue


def count(found):
    """The sums, the steps, and the minutes the program wrote of: it says the steps every minute, the looks only where there were any."""
    sums, steps, minutes = [0] * len(NAMES), 0, 0
    for _, text in found:
        if said := LINE.search(text):
            sums = [so_far + int(more or 0) for so_far, more in zip(sums, (*said.groups()[:5], said[7]))]
        elif said := STEPS.search(text):
            steps, minutes = steps + int(said[2]), minutes + 1
    return sums, steps, minutes


def tell(parts):
    print(f"| | minutes | thoughts an hour | looks an hour | {' | '.join(NAMES)} | the same, of those that ended |\n|---|{'---:|' * (len(NAMES) + 4)}")
    for name, found in parts:
        sums, steps, minutes = count(found)
        if not minutes:
            print(f"| {name} | 0 | nothing in the journal |")
            continue
        ended = sum(sums[1:4])
        print(f"| {name} | {minutes} | {60 * steps / minutes:.0f} | {60 * sums[0] / minutes:.0f} | {' | '.join(map(str, sums))} | {f'{sums[2]} of {ended}, {100 * sums[2] / ended:.0f} of 100' if ended else 'none'} |")


def test():
    begin = datetime.datetime(2026, 12, 30, 9, 0, tzinfo=ZONE).timestamp()
    said = lambda minute, looks: [
        f"{begin + 60 * minute:.3f} lamp pai-thought[1]: pai-thought: 9 of 10 steps carried a picture in the last minute",
        f"{begin + 60 * minute:.3f} lamp pai-thought[1]: pai-thought: descriptions in the last minute: {looks}, 0 with no word of how it stood, the longest 900 ms"]
    lines = said(0, "6 asked, 1 written, 4 the same, 1 failed, 1 of a place it kept no picture of") + said(1, "5 asked, 0 written, 5 the same, 0 failed, 0 of a place it kept no picture of")
    # A minute with no look, and one behind the part.
    lines += said(2, "x")[:1] + said(70, "6 asked, 6 written, 0 the same, 0 failed, 6 of a place it kept no picture of")
    lines[-1] += ", 4 not asked as nothing else was there"
    with tempfile.NamedTemporaryFile("w", suffix=".txt") as file:
        file.write("\n".join(lines) + "\n")
        file.flush()
        every = list(rows([file.name, file.name]))
        assert len(every) == 7, "a copy of the same piece counts once"
        assert count(within(every, "2026-12-30", "09:00-10:00")) == ([11, 1, 9, 1, 1, 0], 30, 3)
        assert count(within(every, "2026-12-30", "10:00-11:00")) == ([6, 6, 0, 0, 6, 4], 10, 1)
        assert count(within(every, "2026-12-29", "09:00-10:00")) == ([0] * 6, 0, 0)
        tell([("09:00-10:00", within(every, "2026-12-30", "09:00-10:00")), ("nothing", [])])
    print("test: green")


def within(found, day, part):
    begin, end = (datetime.datetime.fromisoformat(f"{day}T{at}").replace(tzinfo=ZONE).timestamp() for at in part.split("-"))
    return [row for row in found if begin <= row[0] < end]


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--day", default="2026-12-30")
    ask.add_argument("--part", action="append", default=[])
    ask.add_argument("files", nargs="*")
    args = ask.parse_args()
    if args.test:
        return test()
    if not args.files:
        sys.exit("no journal named")
    found = sorted(rows(args.files))
    tell([(part, within(found, args.day, part)) for part in args.part] or [("all of it", found)])


main()
