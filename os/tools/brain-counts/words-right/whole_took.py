"""Where the time of a whole reading goes, by `pai-hear`'s own journal: a slow service, or a second try after one that failed? (#13080, Mood 2 on three
answers that waited 1.5 to 2.2 s for their better reading)

  whole_took.py JOURNAL ... [--at 01:09:43 ...] [--slow 1.2]     text of the journal, packed or not

It reads `a whole line of 2.9 s: connected 40 ms, sent 3 ms, answered 610 ms, read 1 ms; 654 ms in all`; behind the length stands `, not read` or `, given up` where it
failed or nobody waited for it. In a home with two languages a line is read in both, side by side, and the slower one is waited for: two of one length that began
together, neither a second try, are told as such a pair. A line of the same length begun within 6 s behind a failed one is its second try. Then by the hour of the day (Reviewer 1 on #13165, 8201119753: the talk's model takes twice as long at eight in the evening as at three in the night; the server, the relay or the way there?): this reader is another
service over the same way out. A new connection is the way alone, and what it takes to answer a line under 3 s is the way and that service. `--at` shows what ended in the 8 s behind each time.
"""
import collections, gzip, re, statistics, sys

LINE = re.compile(r"(\d\d):(\d\d):(\d\d(?:[.,]\d+)?).*?a whole line of ([\d.]+) s(, not read|, given up)?: (.*?); (\d+) ms in all")
PART = re.compile(r"(connected|sent|answered|read) (?:(\d+) ms|never)")
PARTS = ("connected", "sent", "answered", "read")
LENGTHS = (("under 3 s", 0, 3), ("3 to 6 s", 3, 6), ("6 to 12 s", 6, 12), ("12 s and more", 12, float("inf")))


def readings(paths):
    for path in paths:
        with (gzip.open if path.endswith("gz") else open)(path, "rt", errors="replace") as stream:
            for text in stream:
                if found := LINE.search(text):
                    hour, minute, second, long, ended, parts, took = found.groups()
                    yield dict(end=int(hour) * 3600 + int(minute) * 60 + float(second.replace(",", ".")), long=float(long), ended=(ended or "read").strip(", "),
                               took=int(took), parts={name: None if ms == "" else int(ms) for name, ms in PART.findall(parts)})


def clock(second):
    return f"{int(second // 3600):02}:{int(second // 60 % 60):02}:{int(second % 60):02}"


def main(arguments):
    times, paths, slow, take = [], [], 1.2, None
    for a in arguments:
        if a in ("--at", "--slow"):
            take = a
        elif take == "--slow":
            slow, take = float(a), None
        elif take == "--at" and re.fullmatch(r"\d\d:\d\d:\d\d", a):
            times.append(sum(int(n) * of for n, of in zip(a.split(":"), (3600, 60, 1))))
        else:
            paths.append(a)
    # The same line can stand in two journals of one night.
    all_of = sorted({(r["end"], r["long"], r["took"]): r for r in readings(paths)}.values(), key=lambda r: r["end"])
    if not all_of:
        raise SystemExit("no whole reading in these journals: it proves nothing")
    for r in all_of:
        begun = r["end"] - r["took"] / 1000
        r["second"] = any(o is not r and o["ended"] == "not read" and o["long"] == r["long"] and 0 <= begun - o["end"] < 6 for o in all_of)
    read = [r for r in all_of if r["ended"] == "read"]
    print(f"{len(all_of)} whole readings:", ", ".join(f"{k} {v}" for k, v in collections.Counter(r["ended"] for r in all_of).items()), f"; second tries {sum(r['second'] for r in all_of)}")
    if read:
        took = sorted(r["took"] for r in read)
        print(f"of those read: the middle {statistics.median(took) / 1000:.2f} s, nine in ten {took[-(-9 * len(took) // 10) - 1] / 1000:.2f} s, the longest {took[-1] / 1000:.2f} s")
    show = lambda some: " | ".join("-" if not (ms := [r["parts"][p] for r in some if r["parts"].get(p) is not None]) else f"{statistics.mean(ms) / 1000:.2f}" for p in PARTS)
    late = [r for r in read if r["took"] >= slow * 1000]
    print(f"\n| mean s | readings | " + " | ".join(PARTS) + " |\n|---|---:|" + "---:|" * 4)
    for label, some in ((f"under {slow:g} s", [r for r in read if r not in late]), (f"{slow:g} s and more", late)):
        print(f"| {label} | {len(some)} | {show(some)} |")
    print(f"the largest part of the {len(late)} slow ones:", dict(collections.Counter(max((p for p in PARTS if r["parts"].get(p) is not None), key=lambda p: r["parts"][p]) for r in late)), "; second tries among them", sum(r["second"] for r in late))
    # Is a reading slow by itself, or by how long the line is? Mood 2 on #13122, 29 Dec: 15 ms of waiting for it on the lists, 312 among people.
    print("\n| the line is | readings | in all, s: the middle | nine in ten | given up or not read |\n|---|---:|---:|---:|---:|")
    for label, low, high in LENGTHS:
        of = [r for r in all_of if low <= r["long"] < high]
        ms = sorted(r["took"] for r in of if r["ended"] == "read")
        print(f"| {label} | {len(ms)} | " + (f"{statistics.median(ms) / 1000:.2f} | {ms[-(-9 * len(ms) // 10) - 1] / 1000:.2f}" if ms else "- | -") + f" | {len(of) - len(ms)} |")
    # The journal's clock may count whole seconds alone, so "together" is within 1.5 s.
    pairs, left = [], [r for r in all_of if not r["second"]]
    while left:
        one = left.pop(0)
        begun = lambda r: r["end"] - r["took"] / 1000
        other = next((r for r in left if r["long"] == one["long"] and abs(begun(r) - begun(one)) <= 1.5), None)
        if other:
            left.remove(other)
            pairs.append(sorted((one["took"], other["took"])))
    if pairs:
        print(f"\nread twice side by side, {len(pairs)} lines: the quicker one {statistics.median(p[0] for p in pairs) / 1000:.2f} s in the middle, the slower one, which is waited for, {statistics.median(p[1] for p in pairs) / 1000:.2f}")
    print("\n| hour | readings | with a new connection | which took, s: the middle | nine in ten | answered, lines under 3 s | the middle | nine in ten |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    spread = lambda ms: f"{statistics.median(ms) / 1000:.3f} | {sorted(ms)[-(-9 * len(ms) // 10) - 1] / 1000:.3f}" if ms else "- | -"
    for hour in sorted({int(r["end"] // 3600) for r in read}):
        of = [r for r in read if r["end"] // 3600 == hour]
        # A connection that was kept takes a millisecond or two, a new one over the internet at least ten.
        new = [r["parts"]["connected"] for r in of if (r["parts"].get("connected") or 0) >= 10]
        answered = [r["parts"]["answered"] for r in of if r["long"] < 3 and r["parts"].get("answered") is not None]
        print(f"| {hour:02} | {len(of)} | {len(new)} | {spread(new)} | {len(answered)} | {spread(answered)} |")
    if times:
        print("\n| behind | ended | long, s | how | second try | in all, s | " + " | ".join(PARTS) + " |\n|---|---|---:|---|---|---:|" + "---:|" * 4)
    for at in times:
        near = [r for r in all_of if at - 1 <= r["end"] < at + 8]
        for r in near:
            print(f"| {clock(at)} | {clock(r['end'])} | {r['long']} | {r['ended']} | {'yes' if r['second'] else 'no'} | {r['took'] / 1000:.2f} | {show([r])} |")
        if not near:
            print(f"| {clock(at)} | none | | | | | | | | |")


if __name__ == "__main__":
    main(sys.argv[1:])
