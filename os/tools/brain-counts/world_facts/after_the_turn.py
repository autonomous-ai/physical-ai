#!/usr/bin/env python3
"""The eyes said `room/stood_up` as the lamp's head turned. Was there a face where the sitter would be by then, or none at all?

    after_the_turn.py --day YYYY-MM-DD --from HH:MM --to HH:MM BUS...
    after_the_turn.py --test

For each word, by its number: every look from the last one that had the sitter's near face to the word. Where a still sitter would be in each, by where the head pointed then and now, and how far the nearest face
found is from there, **in the sitter's face heights**; how far that same face is from the last raw place, which is all the judge holds it against (`sitter_in()` in `os/crates/eyes/src/activity.rs`: one height).
And the same, side by side, for every other loss of a near face with the head turning at its last near look, at which nothing was said (`head_or_face_first.py`'s: most losses with a turning head end so),
over the 2 s behind the loss, so that the words have something to be held against. **Those are picked as losses with no near face for 2 s, so they can't have a near face the judge didn't take; a word can.** Smaller faces,
none, the dark and the place are what the two can be held against each other by. No bar on them.
**Bars, set before any run: a face within one height of the expected place at 5 of 8 or more: our tracking and judging. No face at all at 5 or more: the detector, and then the dark if most of those were dark.**
Reads `room/stood_up`, `humans/faces/tracked`, `body/joint_states`, `eyes/light`. Distances and yes or no alone: no clock times, no place of anybody. The judge's baseline isn't on the bus and isn't asked.
"""
import argparse, bisect, datetime, glob, heapq, math, re, sys

import before_it_stood_up
from head_or_face_first import turns
from looked_there import ICT, joints, turn

TOPICS = ("room/stood_up", "humans/faces/tracked", "body/joint_states", "eyes/light")
before_it_stood_up.TOPICS = TOPICS  # its reader takes these
NEAR, GONE, SAID, REACH, DARK = 0.14, 2_000, 5_000, 1.0, 70.0  # the judge's own, and `dark::DARK_UNDER`
WIDE = 4 / 3  # a picture's width in its heights
EDGE = (2 * 760 * 360 / 4096, 2 * 555 * 360 / 4096)  # degrees from edge to edge, `CAMERA_TURN`: as `picture_moved()` has it, which the ids go by


def turned_to(x, y, was, now):
    """Where a still thing at (x, y) is once the head points to `now` and no longer to `was`, both (left, up) in degrees."""
    return x + (now[0] - was[0]) / EDGE[0], y + (now[1] - was[1]) / EDGE[1]


def far(one, x, y, tall):
    return math.hypot((one[0] - x) * WIDE, one[1] - y) / tall


def count(rows, start, end):
    ups, looks, aims, lights, n = [], [], [], [], 0
    for at, topic, body in rows:
        if not start - 60_000 <= at <= end:
            continue
        n += 1
        if topic == "room/stood_up" and at >= start:
            ups.append(at)
        elif topic == "humans/faces/tracked":
            looks.append((at, [((f["xmin"] + f["xmax"]) / 2, (f["ymin"] + f["ymax"]) / 2, f["ymax"] - f["ymin"]) for f in body.get("faces") or []]))
        elif topic == "body/joint_states":
            turn(aims, at, body)
        elif topic == "eyes/light":
            lights.append((at, body["luma"]))
    if not n:
        sys.exit("NOTHING READ: none of its topics in that stretch")
    times = [aim[0] for aim in aims]
    pointed = lambda at: aims[bisect.bisect_right(times, at) - 1][1:] if times and times[0] <= at else None
    near = [(at, max(boxes, key=lambda box: box[2])) for at, boxes in looks if any(box[2] >= NEAR for box in boxes)]
    seen = [one[0] for one in near]

    def behind(lost, x, y, tall, until):
        """What the looks between the loss and `until` had: faces, how far the nearest stands from where a still sitter would be, and the light."""
        was = pointed(lost)
        best, any_face, inside = None, False, None
        for when, boxes in looks:
            if not lost < when <= until:
                continue
            now = pointed(when)
            expected = turned_to(x, y, was, now) if was and now else None
            if expected:
                inside = all(0 <= side <= 1 for side in expected)
            any_face = any_face or bool(boxes)
            for box in boxes:
                if expected:
                    off = far(box, *expected, tall)
                    if best is None or off < best[0]:
                        best = (off, far(box, x, y, tall), box[2] >= NEAR)
        light = [luma for when, luma in lights if lost <= when <= until]
        return {"near": any(box[2] >= NEAR for when, boxes in looks if lost < when <= until for box in boxes), "face": any_face, "best": best, "within": None if was is None else best is not None and best[0] <= REACH, "inside": inside, "dark": sum(light) / len(light) < DARK if light else None}

    out = ["| stood up | a face at all | one within a height of where they'd be | the nearest of those to there, heights | the same face from the last raw place | as tall as the judge asks | their place in the picture | dark |", "|---|---|---|---:|---:|---|---|---|"]
    word = lambda value: "–" if value is None else "yes" if value else "no"
    said, of_a_word = [], set()
    for number, at in enumerate(ups, 1):
        k = bisect.bisect_right(seen, at - GONE) - 1
        if k < 0 or at - seen[k] > SAID:
            out.append(f"| no. {number} | no near face before it | – | – | – | – | – | – |")
            continue
        of_a_word.add(k)
        lost, (x, y, tall) = near[k]
        had = behind(lost, x, y, tall, at)
        said.append(had)
        best = had["best"]
        told = f"{best[0]:.1f} | {best[1]:.1f} | {word(best[2])}" if best else "– | – | –"
        out.append(f"| no. {number} | {word(had['face'])} | {word(had['within'])} | {told} | {word(had['inside'])} | {word(had['dark'])} |")
    moving = turns(aims)
    others = [behind(lost, *box, min(lost + GONE, seen[k + 1] - 1 if k + 1 < len(seen) else end)) for k, (lost, box) in enumerate(near)
              if lost >= start and k not in of_a_word and (seen[k + 1] if k + 1 < len(seen) else end) - lost >= GONE and any(one[0] <= lost <= one[1] for one in moving)]

    def told(name, cases, picked=False):
        judged = [had for had in cases if had["within"] is not None]
        none = [had for had in cases if not had["face"]]
        return (f"| {name} | {len(cases)} | {'–' if picked else sum(had['near'] for had in cases)} | {sum(had['face'] and not had['near'] for had in cases)} | {len(none)} | {sum(bool(had['dark']) for had in none)} "
                f"| {sum(had['within'] for had in judged)} of {len(judged)} | {sum(had['inside'] is True for had in cases)} |")

    judged = [had for had in said if had["within"] is not None]
    none = [had for had in said if not had["face"]]
    return "\n".join(out + ["", f"A face within a height of where they'd be: {sum(had['within'] for had in judged)} of {len(judged)} (5 of 8 or more: our tracking and judging)",
                            f"No face at all: {len(none)} of {len(said)}, {sum(bool(had['dark']) for had in none)} of them dark (5 or more: the detector)", "",
                            "| losses with the head turning | how many | a near face the judge didn't take | smaller faces alone | no face at all | of those dark | a face within a height of where they'd be | their place in the picture |",
                            "|---|---:|---:|---:|---:|---:|---:|---:|", told("\"stood up\" was said", said), told("nothing was said", others, True)])


def test():
    t0 = 1_798_600_000_000
    face = lambda x, y, tall=0.2: {"xmin": x - tall / 3, "xmax": x + tall / 3, "ymin": y - tall / 2, "ymax": y + tall / 2}
    look = lambda s, *boxes: (t0 + int(s * 1000), "humans/faces/tracked", {"faces": list(boxes)})
    tenths = lambda first, last: [n / 10 for n in range(int(first * 10), int(last * 10))]
    # 48 degrees to the left from 9.5 s to 10.5 s, so the head is turning as they are lost, and again from 39.5. One: they are found where the turn put them. Two: nothing is found, in the dark.
    left = lambda s: max(0, min(48, 48 * (s - 9.5))) if s < 39.5 else 48 + max(0, min(48, 48 * (s - 39.5)))
    rows = [(t0 + int(s * 1000) + 1, "body/joint_states", joints(left(s))) for s in tenths(0, 45)]
    moved = turned_to(0.5, 0.5, (left(9.8), 0.0), (48.0, 0.0))
    rows += [look(s, face(0.5, 0.5)) for s in tenths(0, 10)] + [look(s) for s in (10.3, 10.6)] + [look(11.3, face(*moved))]
    rows += [look(s, face(0.5, 0.5)) for s in tenths(30, 40)] + [look(s) for s in tenths(40.3, 43)]
    rows += [(t0 + 40_500, "eyes/light", {"luma": 20}), (t0 + 12_500, "room/stood_up", {}), (t0 + 42_500, "room/stood_up", {})]
    told = count(sorted(rows, key=lambda row: row[0]), t0, t0 + 60_000)
    one, two = (line.split(" | ") for line in told.splitlines()[2:4])
    assert one[1:3] == ["yes", "yes"] and float(one[3]) == 0 and float(one[4]) > REACH and one[5] == "yes", told
    assert two[1:4] == ["no", "no", "–"] and two[7].startswith("yes"), told
    assert "| \"stood up\" was said | 2 | 1 | 0 | 1 | 1 | 1 of 2 | 2 |" in told and "| nothing was said | 0 |" in told, told
    # Without the words the second is another loss with a turning head; the first had a face again within 2 s and isn't one.
    silent = count(sorted((row for row in rows if row[1] != "room/stood_up"), key=lambda row: row[0]), t0, t0 + 60_000)
    assert "| nothing was said | 1 | – | 0 | 1 | 1 | 0 of 1 | 1 |" in silent, silent
    assert "where they'd be: 1 of 2" in told and "No face at all: 1 of 2, 1 of them dark" in told, told
    assert not re.search(r"\d\d:\d\d", told) and "0.50" not in told, told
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
    print(count(heapq.merge(*map(before_it_stood_up.lines, paths), key=lambda row: row[0]), start, end))


if __name__ == "__main__":
    main()
