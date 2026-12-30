#!/usr/bin/env python3
"""The eyes see a face where none was, and somebody has arrived. They look again at once, some 80 ms on (`pace::FirstSight`), and nobody asks that look. What if somebody had only arrived once the second look has a face as well?

    the_second_look.py --day YYYY-MM-DD --from HH:MM --to HH:MM BUS...
    the_second_look.py --test

For each `arrived` by the sight of a face, by its number: the first look with one that shows somebody by the eyes' own bar (`shows_someone`), how tall and how sure; **whether the next look had one too,** and how long after; in how many looks of the ten seconds
behind it one was there; and when two looks running first had one, so how much later it would have been told. *Stayed* is whoever was there in half of those looks or more, *a glimpse* whoever wasn't in a single one.
Whether it was a face at all no script can say. Reads `world/events`, `humans/faces/tracked`. Numbers alone, no clock times: prints are public.
"""
import argparse, datetime, glob, heapq, re, sys

import what_arrived
from looked_there import ICT

TOPICS = ("world/events", "humans/faces/tracked")
BEFORE, AFTER = 3_000, 10_000  # ms
SURE, TALL = 0.70, 0.10  # `pai_msgs::shows_someone`


def shows(face):
    return (face.get("confidence") or 0) >= SURE or face["ymax"] - face["ymin"] >= TALL


def count(rows, start, end):
    looks, came = [], []
    for at, topic, body in rows:
        if topic == TOPICS[1]:
            looks.append((at - (body.get("age_ms") or 0), [face for face in body.get("faces") or [] if shows(face)]))
        elif topic == TOPICS[0] and body.get("kind") == "arrived" and start <= at <= end:
            came.append((at, at - (body["at_us"] - (body.get("since_us") or body["at_us"])) / 1000))
    if not looks:
        sys.exit("NOTHING READ: no humans/faces/tracked in that stretch")
    looks.sort(key=lambda look: look[0])
    out = ["| arrived | how tall | how sure | **the next look has one** | ms after it | looks with one in the 10 s behind · all | told later by, ms |", "|---|---:|---:|---|---:|---|---:|"]
    sums = {"stayed": [0, 0], "in between": [0, 0], "a glimpse": [0, 0]}
    later, others = [], 0
    for number, (told, since) in enumerate(came, 1):
        first = next((k for k, (at, faces) in enumerate(looks) if since - BEFORE <= at <= told and faces), None)
        if first is None:
            others += 1  # by a voice or a hand
            continue
        at, faces = looks[first]
        face = max(faces, key=lambda one: one["ymax"] - one["ymin"])
        after = looks[first + 1:]
        twice = bool(after and after[0][1])
        behind = [bool(faces) for when, faces in after if when <= at + AFTER]
        kind = "a glimpse" if not any(behind) else "stayed" if 2 * sum(behind) >= len(behind) else "in between"
        sums[kind][0] += 1
        sums[kind][1] += twice
        run = next((two[0] - at for one, two in zip(looks[first:], after) if one[1] and two[1] and two[0] <= at + AFTER), None)
        if kind == "stayed" and run is not None:
            later.append(run)
        out.append(f"| no. {number} | {face['ymax'] - face['ymin']:.2f} | {face.get('confidence', 0):.2f} | **{'yes' if twice else 'no'}** | {f'{after[0][0] - at:.0f}' if after else '–'} | {sum(behind)} · {len(behind)} | {'not in 10 s' if run is None else f'{run:.0f}'} |")
    out += ["", "| | arrivals by sight | the next look had them too |", "|---|---:|---:|"] + [f"| {kind} | {many} | {twice} |" for kind, (many, twice) in sums.items()]
    later.sort()
    return "\n".join(out + ["", f"Whoever stayed would be told {later[len(later) // 2]:.0f} ms later in the middle, {later[-1]:.0f} at most" if later else "", f"By no face: {others}"])


def test():
    t0 = 1_798_600_000_000
    look = lambda s, tall=0.0, sure=0.9: (t0 + round(s * 1000) + 120, TOPICS[1], {"age_ms": 120, "faces": [{"xmin": 0.4, "xmax": 0.5, "ymin": 0.1, "ymax": 0.1 + tall, "confidence": sure}] if tall else []})
    came = lambda s: (t0 + round(s * 1000), TOPICS[0], {"kind": "arrived", "at_us": round(s * 1e6), "since_us": round(s * 1e6)})
    # A huge one for one look; then somebody who sits down; then somebody lost for a look; then a voice.
    rows = [look(1), look(1.6, 0.5, 0.6), came(1.75)] + [look(1.68 + n / 4) for n in range(60)]
    rows += [look(20, 0.2), came(20.15)] + [look(20.08 + n / 4, 0.2) for n in range(60)]
    rows += [look(40, 0.2), came(40.15), look(40.08)] + [look(40.16 + n / 4, 0.2) for n in range(60)]
    rows += [look(60 + n / 2) for n in range(10)] + [came(62)]
    # Small and unsure shows nobody.
    rows += [look(61.9, 0.05, 0.6)]
    told = count(sorted(rows, key=lambda row: row[0]), t0, t0 + 90_000)
    assert "| no. 1 | 0.50 | 0.60 | **no** | 80 | 0 · 40 | not in 10 s |" in told, told
    assert "| no. 2 | 0.20 | 0.90 | **yes** | 80 | 40 · 40 | 80 |" in told and "| no. 3 | 0.20 | 0.90 | **no** | 80 | 40 · 41 | 410 |" in told, told
    assert "| stayed | 2 | 1 |" in told and "| a glimpse | 1 | 0 |" in told and "By no face: 1" in told and "410 at most" in told and not re.search(r"\d\d:\d\d", told), told
    print("ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("files", nargs="*")
    for name in ("--day", "--from", "--to"):
        parser.add_argument(name, dest=name.strip("-") + "_")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    if not (args.files and args.day_ and args.from_ and args.to_):
        parser.error("FILE, --day, --from and --to, please")
    start, end = (datetime.datetime.strptime(f"{args.day_} {text}", "%Y-%m-%d %H:%M").replace(tzinfo=ICT).timestamp() * 1000 for text in (args.from_, args.to_))
    paths = sorted(path for given in args.files for path in (glob.glob(given) or [given]))
    rows = (row for row in heapq.merge(*map(what_arrived.lines, paths), key=lambda row: row[0]) if start - 60_000 <= row[0] <= end + 60_000)
    print(count(rows, start, end))


if __name__ == "__main__":
    main()
