#!/usr/bin/env python3
"""The eyes said `room/stood_up`. What of it did the lamp do itself, with its own head?

    own_head.py --day YYYY-MM-DD --from HH:MM --to HH:MM BUS...
    own_head.py --test

One thought, in the judge's two halves (`standing()` in `os/crates/eyes/src/activity.rs`: risen by half its height, or 0.6 as tall): **what the lamp did itself doesn't count as the person's.**
(a) RISE: the head's own turn up or down between the two looks the rise is measured between, in face heights by the picture's angle, is taken off the rise. Beside it, not counted: the same since the last
near look at which the head was at rest, which also takes off a turn the judge never measured over.
(b) SHRINK: counts only if the head was at rest over those looks (it pointed within REST degrees of where it pointed at the first of them).
**Bars, set before any run: of nos. 1-6, 8 and 9 of 30 December at most 2 still told; no. 4 told;** and the two written-down getting-ups (`docs/eyes.md`: try 4, head low, rose 1.90 at 1.02 as tall; try 5, head up,
fell 0.28 and shrank to 0.47) told, as made-up cases in `--test`. The numbers are those of the day's words in order: run from 00:00 to 23:59, and they are the journal's only if the record has as many.
Looks are the record's: near faces only, the same face followed back over 2 s. The journal's own numbers come from the judge's looks and may differ a little: "today" says whether the record alone gets there.
Reads `room/stood_up`, `humans/faces/tracked`, `body/joint_states`. Numbers by case: no clock times, no place of anybody, no picture.
"""
import argparse, bisect, datetime, glob, heapq, math, re, sys

import before_it_stood_up
from after_the_turn import EDGE, NEAR
from before_it_stood_up import AWAY, RISE, SAID, before
from head_or_face_first import turns
from looked_there import ICT, joints, turn

TOPICS = ("room/stood_up", "humans/faces/tracked", "body/joint_states")
REST = 3.0  # degrees: `BodyPosture::AIM_STEP`'s change of the aim
GONE = 2_000  # ms: `STOOD_GONE_US`
EIGHT, TRUE = (1, 2, 3, 4, 5, 6, 8, 9), 4


def count(rows, start, end):
    ups, looks, aims, n = [], [], [], 0
    for at, topic, body in rows:
        if not start - 60_000 <= at <= end:
            continue
        n += 1
        if topic == "room/stood_up" and at >= start:
            ups.append(at)
        elif topic == "humans/faces/tracked":
            near = [(f["xmin"], f["ymin"], f["xmax"], f["ymax"]) for f in body.get("faces") or [] if f["ymax"] - f["ymin"] >= NEAR]
            if near:
                looks.append((at, near))
        elif topic == "body/joint_states":
            turn(aims, at, body)
    if not n:
        sys.exit("NOTHING READ: none of its topics in that stretch")
    seen, times, moving = [look[0] for look in looks], [aim[0] for aim in aims], turns(aims)
    pointed = lambda at: aims[bisect.bisect_right(times, at) - 1][1:] if times and times[0] <= at else None
    out = [f"{len(ups)} words in the stretch", "", "| stood up | rose | by the head | **rose, the head taken off** | (since at rest) | as tall | head at rest | cut by the edge | today | **both halves** |", "|---|---:|---:|---:|---:|---:|---|---|---|---|"]
    now_told, then_told, unknown = [], [], []
    for number, at in enumerate(ups, 1):
        k = bisect.bisect_right(seen, at - GONE) - 1
        if k < 0 or at - seen[k] > SAID:
            unknown.append(number)
            out.append(f"| no. {number} | no near face before it | – | – | – | – | – | – | – | – |")
            continue
        had, lost = before(looks, k, aims), seen[k]
        first = lost - round(had["looked"] * 1000)
        last = max(looks[k][1], key=lambda box: box[3] - box[1])
        height = (last[3] - last[1]) / had["as_tall"]  # the first look's
        was, now = pointed(first), pointed(lost)
        if not (was and now):
            unknown.append(number)
            out.append(f"| no. {number} | {had['rose']:.2f} | not known | – | – | {had['as_tall']:.2f} | – | – | – | – |")
            continue
        # A head that turns up sends a still face down the picture: a rise of less than nothing.
        by_head = lambda since: -(now[1] - since[1]) / EDGE[1] / height
        rest = next((when for when in reversed(seen[:k + 1]) if not any(one[0] <= when <= one[1] for one in moving)), None)
        since = pointed(rest) if rest is not None else None
        still = all(math.dist(was, aim[1:]) < REST for aim in aims if first <= aim[0] <= lost) and math.dist(was, now) < REST
        left = had["rose"] - by_head(was)
        today = had["rose"] >= RISE or had["as_tall"] <= AWAY
        both = left >= RISE or (had["as_tall"] <= AWAY and still)
        now_told += [number] if today else []
        then_told += [number] if both else []
        word = lambda value: "yes" if value else "no"
        out.append(f"| no. {number} | {had['rose']:.2f} | {by_head(was):.2f} | {left:.2f} | {f'{had['rose'] - by_head(since):.2f}' if since else '–'} | {had['as_tall']:.2f} | {word(still)} | {word(had['cut'])} | {word(today)} | {word(both)} |")
    eight = [n for n in EIGHT if n in then_told]
    return "\n".join(out + ["", f"Told: {len(now_told)} today by the record, {len(then_told)} with both halves, of {len(ups)} ({len(unknown)} not known: {unknown})",
                            f"Of the eight: {len(eight)} still told {eight} (bar: at most 2), {len([n for n in EIGHT if n in unknown])} of them not known",
                            f"No. {TRUE}: {'told' if TRUE in then_told else 'NOT told'} (bar: told)"])


def test():
    t0 = 1_798_600_000_000
    face = lambda y, tall: (0.4, y - tall / 2, 0.55, y + tall / 2)
    tenths = lambda first, last: [n / 10 for n in range(int(first * 10), int(last * 10))]
    look = lambda s, y, tall=0.3: (t0 + int(s * 1000), "humans/faces/tracked", {"faces": [dict(zip(("xmin", "ymin", "xmax", "ymax"), face(y, tall)))]})
    up = lambda s: (t0 + int(s * 1000), "room/stood_up", {})
    aim = lambda s, pitch: (t0 + int(s * 1000), "body/joint_states", joints(0, pitch))

    def told(end_y, end_tall, turned=0.0, start_y=0.6, start_tall=0.3):
        """One word: a face that goes to (end_y, end_tall) over the last second, while the head turns up by `turned` degrees."""
        rows = [aim(s, 0) for s in range(0, 9)] + [aim(9 + n / 10, turned * n / 10) for n in range(11)]
        rows += [look(s, start_y, start_tall) for s in tenths(0, 9)]
        rows += [look(9 + n / 10, start_y + (end_y - start_y) * n / 9, start_tall + (end_tall - start_tall) * n / 9) for n in range(10)] + [up(12.0)]
        return count(sorted(rows, key=lambda row: row[0]), t0, t0 + 60_000).splitlines()[4].split(" | ")

    # Try 4, the head low and at rest: rose 1.90 of its height at 1.02 as tall.
    row = told(0.7 - 1.9 * 0.2, 0.204, start_y=0.7, start_tall=0.2)
    assert row[1] == "1.90" and row[5] == "1.02" and row[-1] == "yes |", row
    # Try 5, the head up and at rest: fell 0.28 and shrank to 0.47.
    row = told(0.5 + 0.28 * 0.32, 0.32 * 0.47, start_y=0.5, start_tall=0.32)
    assert row[1] == "-0.28" and row[5] == "0.47" and row[6] == "yes" and row[-1] == "yes |", row
    # The same shrink while the head turns by 20 degrees: the lamp's own doing.
    row = told(0.6 + 0.1, 0.14, turned=20)
    assert row[6] == "no" and row[-2] == "yes" and row[-1] == "no |", row
    # A still sitter and a head that turns down by 20 degrees: the face rises by the head alone, and nothing is left of it.
    sinks = 20 / EDGE[1]
    row = told(0.6 - sinks, 0.3, turned=-20)
    assert float(row[1]) >= RISE - 0.1 and abs(float(row[3])) < 0.1 and row[-1] == "no |", row
    # Somebody who does rise while the head turns: what is left of it still counts.
    row = told(0.6 - sinks - 0.7 * 0.3, 0.3, turned=-20)
    assert abs(float(row[3]) - 0.7) < 0.1 and row[-1] == "yes |", row
    out = count([up(30)], t0, t0 + 60_000)
    assert "no near face" in out and "1 not known" in out and not re.search(r"\d\d:\d\d", out), out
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
    before_it_stood_up.TOPICS = TOPICS
    print(count(heapq.merge(*map(before_it_stood_up.lines, paths), key=lambda row: row[0]), start, end))


if __name__ == "__main__":
    main()
