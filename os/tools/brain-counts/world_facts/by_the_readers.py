#!/usr/bin/env python3
"""Who came and who left, by two people who looked, and by what the world said. `world_true.py` holds the world against the eyes; are those wrong, so is it, and nothing shows it: on 30 December four of six "everybody has left" weren't so.

    by_the_readers.py --ask MOMENTS.csv --day YYYY-MM-DD --from HH:MM --to HH:MM BUS...
    by_the_readers.py --agreed AGREED.csv [--anybody MOMENTS.csv] --day YYYY-MM-DD --from HH:MM --to HH:MM BUS...
    by_the_readers.py --test

AGREED.csv is the readers' sealed union (Results' form on #13196, 8220039737); of it the rows with `include` whose `change` is `arrival` or `departure`.
**A departure doesn't say that nobody is left, so that is asked straight** (Bench M2 on #13270): `--ask` writes a sheet, `moment_id,at_ms,anybody`, with the moment of each `left` and as many at which nothing was told, in the order of the clock and with nothing that parts
them. A reader writes yes, no or unclear: is anybody at the lamp now? The sheet has clock times: it stays beside the record.
**Both ways, as each hides the other's fault, and each word and each mark stands for one event only,** the nearest pair first, within NEAR seconds by when it was so (`since_us`) and not by when it was told:
- *was it so?* `arrived`: an arrival of its own. `left`: a departure of its own, and nobody there by the sheet. Without an answer it isn't known, and counts for neither.
  *Somebody turns away, packs up for 45 seconds and goes: nobody is there by the sheet, and the departure lies too far off to be this one's. How many of those there were stands below: a miss that may not be the lamp's* (Bench M2)
- *did it know?* each arrival: an `arrived` or, beside somebody who was there, a `face_came`. Each departure: a `face_gone`, or a `left` that came with none. What comes with an `arrived` or a `left` within TOGETHER is that same event told twice
A leaving is told some 80 s behind the last sign, and up to ten minutes later where the lamp didn't look at their place: **the record has to reach LATE, thirteen minutes, behind the stretch.** Reads `world/events`. Numbers alone, no words, no clock times: prints are public.
"""
import argparse, bisect, csv, datetime, glob, heapq, os, random, re, sys, tempfile  # noqa: E401

import what_arrived
from looked_there import ICT

NEAR, TOGETHER, LATE = 30_000, 3_000, 780_000  # ms
KINDS = ("arrived", "face_came", "left", "face_gone")


def marks(path):
    with open(path, newline="", encoding="utf-8-sig") as src:
        rows = [row for row in csv.DictReader(src) if row["decision"].strip() == "include"]
    return sorted((int(row["at_ms"]), int(row["uncertainty_ms"] or 0), row["change"].strip()) for row in rows if row["change"].strip() in ("arrival", "departure"))


def answers(path):
    with open(path, newline="", encoding="utf-8-sig") as src:
        return {int(row["at_ms"]): row["anybody"].strip().lower() for row in csv.DictReader(src)}


def events(rows, start, end):
    """[(told, kind, since when it was so)], and until when the record goes."""
    out, last = [], None
    for at, topic, body in rows:
        if at < start - LATE:
            continue
        last = at  # of any topic, and past the stretch as well: the world tells of nobody for hours, and the record may go on
        if at > end + LATE:
            continue
        if topic == "world/events" and body.get("kind") in KINDS:
            out.append((at, body["kind"], at - (body["at_us"] - (body.get("since_us") or body["at_us"])) / 1000))
    return out, last


def pairs(theirs, words):
    """One mark, one word: the nearest first. {mark: word}, and how many marks had more than one that would have done."""
    near = sorted((abs(word[2] - when), m, w) for m, (when, by) in enumerate(theirs) for w, word in enumerate(words) if abs(word[2] - when) <= NEAR + by)
    out, taken = {}, set()
    for _, m, w in near:
        if m not in out and w not in taken:
            out[m] = w
            taken.add(w)
    many = [m for _, m, _ in near]
    return out, sum(many.count(m) > 1 for m in set(many))


def without(words, told_with):
    """`words` but for those that say once more what one of `told_with` said: one for each."""
    left = list(words)
    for one in told_with:
        close = [word for word in left if abs(word[2] - one[2]) <= TOGETHER or abs(word[0] - one[0]) <= TOGETHER and one[1] == "left"]
        if close:
            left.remove(min(close, key=lambda word: abs(word[2] - one[2])))
    return left


def part(right, of):
    return f"{right} of {of}" if of else "none"


def count(seen, told, start, end, anybody=None):
    comes, goes = ([(at, by) for at, by, kind in seen if kind == what] for what in ("arrival", "departure"))
    of = {kind: [one for one in told if one[1] == kind] for kind in KINDS}
    inside = lambda at: start <= at <= end
    out = ["| | the world told it | **and it was so** | not known | the readers saw it | **and the world knew** | could have been two | occasions, by the readers |", "|---|---:|---:|---:|---:|---:|---:|---:|"]
    for name, main, beside, theirs in (("who is here: somebody came", "arrived", "face_came", comes), ("who has left", "left", "face_gone", goes)):
        own, _ = pairs(theirs, of[main])
        so = unknown = empty = 0
        its = [w for w, one in enumerate(of[main]) if inside(one[2])]
        for w in its:
            matched = w in own.values()
            if main == "left":
                there = (anybody or {}).get(round(of[main][w][0]))
                if matched and there not in ("yes", "no"):
                    unknown += 1
                    continue
                empty += there == "no" and not matched
                matched = matched and there == "no"
            so += matched
        # Each as one event: who came with the first is told as `arrived` and as a face; who goes last as a face that has gone, and that everybody has.
        words = of["arrived"] + without(of[beside], of["arrived"]) if main == "arrived" else of[beside] + [one for one in of["left"] if not any(abs(face[0] - one[0]) <= TOGETHER for face in of[beside])]
        known, two = pairs(theirs, words)
        at = [when for when, _ in theirs if inside(when)]
        times = sorted(at)
        occasions = sum(k == 0 or when - times[k - 1] >= 60_000 for k, when in enumerate(times))
        out.append(f"| {name} | {len(its)} | **{part(so, len(its) - unknown)}** | {unknown} | {len(at)} | **{part(sum(inside(theirs[m][0]) for m in known), len(at))}** | {two} | {occasions} |")
    if empty:
        out += ["", f"**{empty} of the `left` that count as not so had nobody there by the sheet, and no departure within {NEAR // 1000} s:** they may have been so. Somebody has to look at them before they're the lamp's"]
    return "\n".join(out)


def moments(told, start, end, seed):
    """When each `left` was told, and as many moments more, away from them."""
    lefts = [round(at) for at, kind, sign in told if kind == "left" and start <= sign <= end]
    draw, out = random.Random(seed), list(lefts)
    for _ in range(10_000):
        if len(out) >= len(lefts) + max(len(lefts), 5):
            break
        at = draw.randrange(int(start), int(end))
        if all(abs(at - other) >= 60_000 for other in out):
            out.append(at)
    return sorted(out)


def test():
    t0 = 1_798_600_000_000
    s = lambda n: t0 + n * 1000
    end = s(6_000)
    row = lambda told, which: [cell.strip(" *|") for cell in told.splitlines()[3 if which == "left" else 2].split(" | ")]
    come, go = lambda n: (s(n), 0, "arrival"), lambda n: (s(n), 0, "departure")
    left = lambda told, since: (s(told), "left", s(since))
    # Two sit there, one goes, and "everybody has left": it knew of the one, and it wasn't so.
    one_stays = count([go(300)], [left(381, 301)], t0, end, {s(381): "yes"})
    assert row(one_stays, "left")[1:6] == ["1", "0 of 1", "0", "1", "1 of 1"], one_stays
    assert row(count([go(300)], [left(381, 301)], t0, end, {s(381): "no"}), "left")[1:3] == ["1", "1 of 1"]
    assert row(count([go(300)], [left(381, 301)], t0, end), "left")[1:4] == ["1", "none", "1"], "nobody was asked"
    # Turned away at 301, packed up, and gone at 346: not so by the marks, and it says that this may be wrong. With somebody there it's the lamp's.
    packed = count([go(346)], [left(381, 301)], t0, end, {s(381): "no"})
    assert row(packed, "left")[1:3] == ["1", "0 of 1"] and "**1 of the `left`" in packed, packed
    assert "of the `left`" not in count([go(346)], [left(381, 301)], t0, end, {s(381): "yes"}) and "of the `left`" not in one_stays
    # Never told; eleven minutes later another's face goes.
    assert row(count([go(300)], [(s(960), "face_gone", s(958))], t0, end), "left")[5] == "0 of 1"
    # Two go, five minutes apart, and one word for the second. Two come within four seconds, and one word.
    assert row(count([go(300), go(600)], [left(681, 601)], t0, end, {s(681): "no"}), "left")[1:6] == ["1", "1 of 1", "0", "2", "1 of 2"]
    assert row(count([come(100), come(104)], [(s(101), "face_came", s(101))], t0, end), "came")[5] == "1 of 2"
    # Told twice, 24 minutes apart, with nobody come between.
    assert row(count([go(300)], [left(381, 301), left(1_821, 1_741)], t0, end, {s(381): "no", s(1_821): "no"}), "left")[1:3] == ["2", "1 of 2"]
    # One of two goes and the other stays: known by the face, and no `left` is asked for.
    assert row(count([go(300)], [(s(361), "face_gone", s(301))], t0, end), "left")[1:6] == ["0", "none", "0", "1", "1 of 1"]
    # Results': announced twice; two people and one word; ten leavings and one word.
    twice = count([come(100 * n) for n in range(1, 11)], [(s(100 * n + by), "arrived", s(100 * n + by)) for n in range(1, 11) for by in (1, 7)], t0, end)
    assert row(twice, "came")[1:6] == ["20", "10 of 20", "0", "10", "10 of 10"], twice
    pair = count([come(100 * n + by) for n in range(1, 11) for by in (0, 6)], [(s(100 * n + 7), "arrived", s(100 * n + 7)) for n in range(1, 11)], t0, end)
    assert row(pair, "came")[1:7] == ["10", "10 of 10", "0", "20", "10 of 20", "0"] or row(pair, "came")[1:6] == ["10", "10 of 10", "0", "20", "10 of 20"], pair
    assert row(count([go(100 * n) for n in range(1, 11)], [left(1_080, 1_000)], t0, end, {s(1_080): "no"}), "left")[5] == "1 of 10"
    # Who comes first is told as `arrived` and as a face, and that is one: a second person beside them isn't known by it.
    first = [(s(101), "arrived", s(100)), (s(101), "face_came", s(100))]
    assert row(count([come(100), come(103)], first, t0, end), "came")[5] == "1 of 2" and row(count([come(100), come(103)], [*first, (s(104), "face_came", s(103))], t0, end), "came")[5] == "2 of 2"
    # The last one to go: their face and that everybody has.
    last = [(s(381), "face_gone", s(301)), left(381, 301)]
    assert row(count([go(300)], last, t0, end, {s(381): "no"}), "left")[1:6] == ["1", "1 of 1", "0", "1", "1 of 1"]
    asked = moments([left(381, 301), left(2_081, 2_001)], t0, end, 1)
    assert {s(381), s(2_081)} <= set(asked) and len(asked) == 7 and asked == sorted(asked)
    with tempfile.NamedTemporaryFile("w", suffix=".csv") as sheet:
        head = "event_id,reader_a,reader_b,decision,reason,start_ms,end_ms,at_ms,uncertainty_ms,sense,change,witness,friend,known_by_ms,thought_by_ms"
        sheet.write(head + f"\n1,a,b,include,both,{s(1)},,{s(1)},500,eyes,arrival,film,act,,\n2,a,,exclude,no,{s(2)},,{s(2)},500,eyes,departure,film,no,,\n3,a,b,include,both,{s(3)},,{s(3)},,eyes,laugh,film,no,,\n")
        sheet.flush()
        assert marks(sheet.name) == [(s(1), 500, "arrival")]
    # Until when the record goes, also where it goes on past what is wanted of it.
    faces = [(s(n), "humans/faces/tracked", {}) for n in range(0, 9_000, 7)]
    assert events(faces, t0, end)[1] >= end + LATE and events(faces[:900], t0, end)[1] < end + LATE and events([], t0, end) == ([], None)
    assert not re.search(r"\d\d:\d\d", one_stays)
    print("ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("files", nargs="*")
    for name in ("--day", "--from", "--to"):
        parser.add_argument(name, dest=name.strip("-") + "_")
    parser.add_argument("--ask", metavar="MOMENTS.csv")
    parser.add_argument("--anybody", metavar="MOMENTS.csv")
    parser.add_argument("--agreed", metavar="AGREED.csv")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    if not ((args.ask or args.agreed) and args.files and args.day_ and args.from_ and args.to_):
        parser.error("--agreed or --ask, FILE, --day, --from and --to, please")
    start, end = (datetime.datetime.strptime(f"{args.day_} {text}", "%Y-%m-%d %H:%M").replace(tzinfo=ICT).timestamp() * 1000 for text in (args.from_, args.to_))
    paths = sorted(path for given in args.files for path in (glob.glob(given) or [given]))
    told, last = events(heapq.merge(*map(what_arrived.lines, paths), key=lambda row: row[0]), start, end)
    if last is None:
        sys.exit("NOTHING READ: is `world/events` in the record?")
    if args.ask:
        asked = moments(told, start, end, f"{args.day_} {args.from_}")
        with open(os.open(args.ask, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "w", newline="") as out:
            rows = csv.writer(out, lineterminator="\n")
            rows.writerow(("moment_id", "at_ms", "anybody"))
            rows.writerows((n, at, "") for n, at in enumerate(asked, 1))
        print(f"{len(asked)} moments to ask of")
    else:
        print(count(marks(args.agreed), told, start, end, answers(args.anybody) if args.anybody else None))
    if last < end + LATE:
        print(f"\n**The record ends {(end + LATE - last) / 60_000:.0f} min short of the thirteen behind the stretch:** a leaving of its last minutes may have been told later")


if __name__ == "__main__":
    main()
