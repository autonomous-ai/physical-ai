"""Do whole readings that run at the same time slow each other? By `pai-hear`'s own journal. (#13122, problem 1, 29 Dec: of 1,207 begun by day 900 were given up,
as somebody spoke on, and a line under 3 s took the better reader 1.14 s)

  crowded.py JOURNAL ... [--from HH:MM:SS] [--to HH:MM:SS]     text of the journal, packed or not

Each line there says when a reading ended and how long it took, given up or not, so it's known when it began and which others ran meanwhile. Of those that were read,
by the length of the line: how long they took alone, beside one other, beside two and more. A reading that is only given up later counts as running until then.

Set before any run, for lines under 6 s, 20 at least on each side: 0.2 s more in the middle beside two and more than alone, and they slow each other: then those nobody
waits for cost somebody something. Less, and they cost money and no time. A busy room may be a slow hour of the service as well, so the hour stands beside it.
"""
import collections, statistics, sys

from whole_took import readings

LENGTHS = (("under 3 s", 0, 3), ("3 to 6 s", 3, 6), ("6 s and more", 6, float("inf")))
BESIDE = ("alone", "beside one", "beside two and more")


def seconds(clock):
    return sum(int(part) * of for part, of in zip(clock.split(":"), (3600, 60, 1)))


def beside(one, all_of):
    """How many others ran in the middle of the time that `one` ran, on average, to the nearest whole number from below."""
    begun, end = one["end"] - one["took"] / 1000, one["end"]
    together = sum(max(0.0, min(end, o["end"]) - max(begun, o["end"] - o["took"] / 1000)) for o in all_of if o is not one)
    return together / max(end - begun, 0.001)


def main(arguments):
    given, paths, take = {"--from": "00:00:00", "--to": "24:00:00"}, [], None
    for a in arguments:
        if take:
            given[take], take = a, None
        elif a in given:
            take = a
        else:
            paths.append(a)
    low, high = seconds(given["--from"]), seconds(given["--to"])
    all_of = sorted({(r["end"], r["long"], r["took"]): r for r in readings(paths) if low <= r["end"] < high}.values(), key=lambda r: r["end"])
    if not all_of:
        raise SystemExit("no whole reading in these journals: it proves nothing")
    table, hours = collections.defaultdict(list), collections.defaultdict(list)
    for at, one in enumerate(all_of):
        if one["ended"] != "read":
            continue
        # No reading lasts longer than 15 s, so only its neighbours can have run beside it.
        near = [o for o in all_of[max(0, at - 60):at + 60] if abs(o["end"] - one["end"]) < 20]
        others = beside(one, near)
        how = BESIDE[0] if others < 0.5 else BESIDE[1] if others < 1.5 else BESIDE[2]
        length = next(name for name, a, b in LENGTHS if a <= one["long"] < b)
        table[length, how].append(one["took"] / 1000)
        if one["long"] < 6:
            table["under 6 s", how].append(one["took"] / 1000)
            hours[int(one["end"] // 3600), how].append(one["took"] / 1000)
    middle = lambda took: f"{statistics.median(took):.2f} ({len(took)})" if took else "-"
    print(f"{len(all_of)} whole readings, {sum(r['ended'] == 'read' for r in all_of)} of them read\n\nThe middle in s, and of how many:\n\n| the line is | " + " | ".join(BESIDE) + " |\n|---|" + "---:|" * 3)
    for name in [name for name, _, _ in LENGTHS] + ["under 6 s"]:
        print(f"| {name} | " + " | ".join(middle(table[name, how]) for how in BESIDE) + " |")
    print("\nUnder 6 s, by the hour:\n\n| hour | " + " | ".join(BESIDE) + " |\n|---|" + "---:|" * 3)
    for hour in sorted({hour for hour, _ in hours}):
        print(f"| {hour} | " + " | ".join(middle(hours[hour, how]) for how in BESIDE) + " |")
    alone, many = table["under 6 s", BESIDE[0]], table["under 6 s", BESIDE[2]]
    if min(len(alone), len(many)) < 20:
        print("\nfewer than 20 on one side: it says nothing")
    else:
        more = statistics.median(many) - statistics.median(alone)
        print(f"\nbeside two and more {more:+.2f} s in the middle against alone: " + ("THEY SLOW EACH OTHER" if more >= 0.2 else "THEY DON'T"))


if __name__ == "__main__":
    main(sys.argv[1:]) if len(sys.argv) > 1 else sys.exit(__doc__)
