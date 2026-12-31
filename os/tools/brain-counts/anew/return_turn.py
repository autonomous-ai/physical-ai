#!/usr/bin/env python3
"""Do the same boxes line up after allowing for the camera's turn?

    python3 return_turn.py --day 2026-12-30 --from 10:21 --to 12:30 BUS...
    python3 return_turn.py --test

Use the same two topics and order as return_box plus body/joint_states.
Of the 49 pairs in the 10:33 print, keep the 27 never visible together.
Compare first incoming box IoU >= 0.2 to the prior box, raw and shifted.
Count a missing first reading separately, never substitute a later one.
The secondary median and maximum require motion for every incoming box.

Estimate capture from the bus stamp less age_ms. Take the nearest recorded
joint reading as in eyes/speaking.rs JointHistory. It can differ from the
one available to the live process. head_settle::picture_moved accounts for
yaw and pitch, not roll, translation, depth or the person moving.
No pictures, positions, ids or times of day leave the reader.
"""
import bisect
import math
import statistics
import sys
from pathlib import Path

if sys.flags.isolated:
    sys.path.insert(0, str(Path(__file__).resolve().parent))
import gap_before
import return_box
import why_anew

JOINTS = "body/joint_states"
# msgs/src/head_settle.rs: FRESH_MS, CAMERA_TURN and picture_moved.
FRESH_MS = 160
WIDTH, HEIGHT = (2 * edge * math.tau / 4096 for edge in (760, 555))


def aim(body):
    angles = dict(zip(body.get("name") or [], body.get("position") or []))
    try:
        at = (angles["base_yaw"], angles["head_pitch"] + angles["shoulder"] - angles["elbow"])
        return at if all(map(math.isfinite, at)) else None
    except (KeyError, TypeError):
        return None


def shift(box, old, new):
    if old is None or new is None:
        return None
    dx, dy = (old[0] - new[0]) / WIDTH, (old[1] - new[1]) / HEIGHT
    x, y, right, bottom = box
    return x + dx, y + dy, right + dx, bottom + dy


class Turns(return_box.Boxes):
    def __init__(self):
        super().__init__()
        self.capture = [None]
        self.poses = {}

    def faces(self, at, body):
        super().faces(at, body)
        age = body.get("age_ms")
        self.capture.append(None if age is None else at - age)

    def nearest(self, stamps, index):
        when = self.capture[index]
        if when is None or not stamps:
            return None
        i = bisect.bisect_left(stamps, when)
        best = min(stamps[max(0, i-1):i+1], key=lambda t: abs(t - when))
        return self.poses[best] if abs(best - when) <= FRESH_MS else None

    def compare(self, window, stamps):
        before, first, indices, new = window
        prior = self.frames[before][first]
        old = self.nearest(stamps, before)
        raw, corrected = [], []
        for index in indices:
            current = self.frames[index][new]
            moved = shift(prior, old, self.nearest(stamps, index))
            raw.append(return_box.iou(prior, current))
            corrected.append(None if moved is None else return_box.iou(moved, current))
        return raw, corrected


def verdict(hits, missing, total):
    if total != 27:
        return "Different cohort. Check the input before comparing."
    if hits >= 14:
        return "At least 14 of 27."
    if hits + missing < 14:
        return "Below 14 of 27 even if every missing pair lined up."
    return "Unknown. Missing readings can change the outcome."


def report(count):
    stamps = sorted(count.poses)
    windows = list(count.windows())
    paired = [(together, w) for _, together, w in windows if w is not None]
    rows = [count.compare(w, stamps) for together, w in paired if not together]
    out = [f"{count.visits} visits, {len(count.born)} begun anew, {len(windows)} joined. "
           f"{len(paired)} pairs, {len(paired)-len(rows)} seen together, {len(rows)} apart.",
           "", "IoU ≥ 0.2 | raw all | missing | raw on measured | corrected | gained | lost | any positive IoU after",
           "---|---:|---:|---:|---:|---:|---:|---:"]
    for label, choose in (("first", lambda xs: xs[0]), ("median", statistics.median), ("maximum", max)):
        raw_all = sum(choose(a) >= return_box.OVERLAP for a, _ in rows)
        data = [(choose(a), choose(b)) for a, b in rows if (b[0] is not None if label == "first" else None not in b)]
        raw = sum(a >= return_box.OVERLAP for a, _ in data)
        hits = sum(b >= return_box.OVERLAP for _, b in data)
        gained = sum(a < return_box.OVERLAP <= b for a, b in data)
        lost = sum(b < return_box.OVERLAP <= a for a, b in data)
        missing = len(rows) - len(data)
        cells = [raw_all, missing, raw, hits, gained, lost, sum(b > 0 for _, b in data)]
        out.append(label + " | " + " | ".join(map(str, cells)))
        if label == "first":
            result = verdict(hits, missing, len(rows))
    return "\n".join(out + ["", result])


def run(stream):
    count = Turns()
    for at, topic, body in stream:
        if topic == JOINTS:
            count.poses.setdefault(at, aim(body))
        elif topic == gap_before.FACES:
            count.faces(at, body)
        elif topic == gap_before.WORLD:
            count.take(body)
    if not count.at or not count.pictures:
        sys.exit("Need world/state and humans/faces/tracked in the requested period.")
    return count


def test():
    def play(dx=.25, dy=.25, offset=0, age=100, missing_last=False):
        def frame(t, key, x, y):
            face = {"id": key, "xmin": x, "xmax": x+.1, "ymin": y, "ymax": y+.1}
            return t, gap_before.FACES, {"faces": [face] if key else [], "age_ms": age}

        def view(t, key):
            p = {"track": key, "ids": [key], "face": {"ids": [key]}, "visit": {"id": key}}
            return t, gap_before.WORLD, {"at_ms": t, "people": [p] if key else []}

        def joints(t, yaw=0, pitch=0):
            return t, JOINTS, {"name": ["shoulder", "head_pitch", "base_yaw", "elbow"],
                               "position": [.3, pitch-.2, yaw, .1]}

        rows = [joints(900), frame(1000, "a", .6, .5), view(1010, "a"),
                frame(1200, None, 0, 0), view(1210, None),
                joints(1500+offset, WIDTH*dx, HEIGHT*dy), frame(1600, "n", .35, .25), view(1610, "n"),
                frame(2100, "n", .35, .25), frame(2300, "a", .6, .5), view(2310, "a")]
        if not missing_last:
            rows.append(joints(2000, WIDTH*dx, HEIGHT*dy))
        return report(run(sorted(rows)))

    assert "first | 0 | 0 | 0 | 1 | 1 | 0 | 1" in play()
    assert "first | 0 | 0 | 0 | 0 | 0 | 0 | 0" in play(-.25, -.25)
    assert "median | 0 | 0 | 0 | 1" in play(offset=160)
    assert "first | 0 | 1 |" in play(offset=161)
    assert "first | 0 | 1 |" in play(age=None)
    partial = play(missing_last=True)
    assert "first | 0 | 0 | 0 | 1" in partial and "median | 0 | 1 |" in partial
    assert aim({"name": ["base_yaw"], "position": [0]}) is None
    assert verdict(13, 1, 27).startswith("Unknown")
    assert verdict(14, 0, 27).startswith("At least")
    assert verdict(10, 3, 27).startswith("Below")
    assert verdict(14, 0, 26).startswith("Different")
    print("ok")


if __name__ == "__main__":
    testing, paths, span = why_anew.asked(__doc__)
    if testing:
        test()
    else:
        topics = (gap_before.WORLD, gap_before.FACES, JOINTS)
        print(report(run(why_anew.read(paths, topics, *span, timed=True))))
