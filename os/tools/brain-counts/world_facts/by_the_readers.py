#!/usr/bin/env python3
"""Who came and who left, by two people who looked, and by what the world said. `world_true.py` holds the world against the eyes; are those wrong, so is it, and nothing shows it: on 30 December four of six "everybody has left" weren't so.

    by_the_readers.py AGREED.csv --day YYYY-MM-DD --from HH:MM --to HH:MM BUS...
    by_the_readers.py --test

AGREED.csv is the readers' sealed union (Results' form on #13196, 8220039737), one hour or several joined; of it the rows with `include` whose `change` is `arrival` or `departure`.
**Both ways, as each hides the other's fault:**
- *is it so?* each `arrived` and `left` that the world told: did a reader see somebody come, or go, then? One that says "everybody left" is right only if a reader has a departure since the last one it could have meant, and no arrival behind it before it was told
- *did it know?* each arrival and departure a reader saw: did the world tell it, as `arrived` or, beside somebody who was there, as `face_came`; as `left` or `face_gone`
The world tells a leaving some 80 s behind the last sign, up to TEN minutes later where it didn't look at their place, so a departure waits LATE for its word; a coming waits SOON. A reader's time holds within its own `uncertainty_ms`.
Two whose rooms differ (a face across the room is an arrival for a reader, and nobody "at the lamp" for the world) are told by `face_came`, and shown apart. Reads `world/events`. Numbers alone, no words, no clock times: prints are public.
"""
import argparse, bisect, csv, datetime, glob, heapq, re, sys, tempfile  # noqa: E401

import what_arrived
from looked_there import ICT

SOON, LATE, SLACK = 10_000, 780_000, 5_000  # ms: a coming; 80 s and ten minutes and a little; what the eyes may be ahead of a reader
COME, GO = {"arrived", "face_came"}, {"left", "face_gone"}


def marks(path):
    with open(path, newline="", encoding="utf-8-sig") as src:
        rows = [row for row in csv.DictReader(src) if row["decision"].strip() == "include"]
    return sorted((int(row["at_ms"]), int(row["uncertainty_ms"] or 0), row["change"].strip()) for row in rows if row["change"].strip() in ("arrival", "departure"))


def events(rows, start, end):
    out = []
    for at, topic, body in rows:
        if topic == "world/events" and body.get("kind") in COME | GO and start - LATE <= at <= end + LATE:
            out.append((at, body["kind"], at - (body["at_us"] - (body.get("since_us") or body["at_us"])) / 1000))
    return out


def count(seen, told, start, end):
    comes, goes = ([(at, by) for at, by, kind in seen if kind == what] for what in ("arrival", "departure"))
    row = {}
    # Is it so?
    for kind, theirs in (("arrived", comes), ("left", goes)):
        its = [one for one in told if one[1] == kind and start <= one[0] <= end]
        right = 0
        before = [one[0] for one in told if one[1] == "arrived"]
        for at, _, sign in its:
            if kind == "arrived":
                right += any(sign - SLACK - by - SOON <= when <= at + SLACK + by for when, by in theirs)
            else:
                # Since whoever left last had come, by the world's own word.
                k = bisect.bisect_left(before, at) - 1
                since = before[k] - SOON if k >= 0 else start - LATE
                last = max((when + by for when, by in theirs if since <= when - by <= at), default=None)
                right += last is not None and not any(last < when - by <= at for when, by in comes)
        row[kind] = right, len(its)
    # Did it know?
    for what, theirs, kinds, main, wait in (("arrival", comes, COME, "arrived", SOON), ("departure", goes, GO, "left", LATE)):
        known, by_main = 0, 0
        for when, by in theirs:
            if not start <= when <= end:
                continue
            its = [kind for at, kind, sign in told if kind in kinds and when - by - SLACK <= (sign if kind in GO else at) + (LATE if kind in GO and sign < when - by - SLACK <= at else 0) and at <= when + by + wait]
            known, by_main = known + bool(its), by_main + (main in its)
        row[what] = known, sum(start <= when <= end for when, _ in theirs), by_main
    part = lambda right, of: f"{right} of {of}" if of else "none"
    # An occasion begins once a whole minute has passed without one of its kind (the PM's ruling, 8202193815).
    def occasions(times):
        times = sorted(times)
        return sum(k == 0 or at - times[k - 1] >= 60_000 for k, at in enumerate(times))
    lines = ["| | the world told it | **and it was so** | the readers saw it | **and the world knew** | of these with its own word for it | occasions, by the readers |", "|---|---:|---:|---:|---:|---:|---:|"]
    for name, kind, what, theirs in (("who is here: somebody came", "arrived", "arrival", comes), ("who has left", "left", "departure", goes)):
        (right, of), (known, many, main) = row[kind], row[what]
        lines.append(f"| {name} | {of} | **{part(right, of)}** | {many} | **{part(known, many)}** | {main} | {occasions(when for when, _ in theirs if start <= when <= end)} |")
    return "\n".join(lines)


def test():
    t0 = 1_798_600_000_000
    s = lambda n: t0 + n * 1000
    seen = [(s(100), 1_000, "arrival"), (s(500), 2_000, "departure"), (s(900), 1_000, "arrival"), (s(930), 1_000, "arrival"), (s(1_500), 5_000, "departure")]
    told = [(s(101), "arrived", s(100)), (s(581), "left", s(501)), (s(901), "arrived", s(900)), (s(931), "face_came", s(930)), (s(1_200), "left", s(1_120)), (s(1_205), "arrived", s(1_205)), (s(1_581), "left", s(1_500))]
    # A leaving that wasn't one, and then somebody "came" who had sat there all the while.
    whole = count(seen, told, t0, s(2_000))
    assert "| who is here: somebody came | 3 | **2 of 3** | 3 | **3 of 3** | 2 | 2 |" in whole, whole
    assert "| who has left | 3 | **2 of 3** | 2 | **2 of 2** | 2 | 2 |" in whole, whole
    # Told ten minutes late, as it hadn't looked there; and one who left and was never told.
    late = count([(s(100), 0, "arrival"), (s(300), 0, "departure")], [(s(101), "arrived", s(100)), (s(980), "left", s(301))], t0, s(2_000))
    assert "| who has left | 1 | **1 of 1** | 1 | **1 of 1** | 1 | 1 |" in late, late
    never = count([(s(300), 0, "departure")], [], t0, s(2_000))
    assert "| who has left | 0 | **none** | 1 | **0 of 1** | 0 | 1 |" in never, never
    # Somebody came back before it was told: then not everybody has left.
    back = count([(s(300), 0, "departure"), (s(340), 0, "arrival")], [(s(381), "left", s(301))], t0, s(2_000))
    assert "| who has left | 1 | **0 of 1** |" in back, back
    with tempfile.NamedTemporaryFile("w", suffix=".csv") as sheet:
        head = "event_id,reader_a,reader_b,decision,reason,start_ms,end_ms,at_ms,uncertainty_ms,sense,change,witness,friend,known_by_ms,thought_by_ms"
        sheet.write(head + f"\n1,a,b,include,both,{s(1)},,{s(1)},500,eyes,arrival,film,act,,\n2,a,,exclude,no,{s(2)},,{s(2)},500,eyes,departure,film,no,,\n3,a,b,include,both,{s(3)},,{s(3)},,eyes,laugh,film,no,,\n")
        sheet.flush()
        assert marks(sheet.name) == [(s(1), 500, "arrival")]
    assert not re.search(r"\d\d:\d\d", whole)
    print("ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("agreed", nargs="?")
    parser.add_argument("files", nargs="*")
    for name in ("--day", "--from", "--to"):
        parser.add_argument(name, dest=name.strip("-") + "_")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    if not (args.agreed and args.files and args.day_ and args.from_ and args.to_):
        parser.error("AGREED.csv, FILE, --day, --from and --to, please")
    start, end = (datetime.datetime.strptime(f"{args.day_} {text}", "%Y-%m-%d %H:%M").replace(tzinfo=ICT).timestamp() * 1000 for text in (args.from_, args.to_))
    paths = sorted(path for given in args.files for path in (glob.glob(given) or [given]))
    told = events(heapq.merge(*map(what_arrived.lines, paths), key=lambda row: row[0]), start, end)
    if not told:
        sys.exit("NOTHING READ: the world told of nobody in that stretch; is `world/events` in the record?")
    print(count(marks(args.agreed), told, start, end))


if __name__ == "__main__":
    main()
