#!/usr/bin/env python3
"""What the faces are that had a number for under a second. python3 short_faces.py REC [REC...]
REC is a recording by `pai-bus record-all`. It reads `humans/faces/tracked` and `body/joint_states` and prints counts
only: no picture, no name, no time of day."""
import base64, bisect, collections, json, math, statistics, sys
EDGE = [2 * turn * math.tau / 4096 for turn in (760, 555)]  # the camera's picture, edge to edge, in radians (CAMERA_TURN)
LOOK = 0.4  # one look and a bit, in seconds


def rows(rec):
    for raw in open(rec, encoding="utf-8"):
        if "humans/faces/tracked" not in raw and "body/joint_states" not in raw:
            continue
        try:
            row = json.loads(raw)
            topic = row["header"].get("topic") or row["topic"]
            at = (row.get("recv_us") or row["header"]["at_us"]) / 1e6
            yield topic, at, json.loads(base64.b64decode(row["payload_b64"]))
        except (ValueError, KeyError, TypeError):
            continue


def aim(joints):
    at = dict(zip(joints["name"], joints["position"]))
    return at["base_yaw"], at["head_pitch"] + at["shoulder"] - at["elbow"]


def quarters(values):
    return [round(v, 2) for v in statistics.quantiles(values, n=4)] if len(values) > 1 else values


def main(rec):
    looks, aims = [], []
    for topic, at, d in rows(rec):
        if topic == "humans/faces/tracked":
            looks.append((at, d.get("faces", [])))
        else:
            try:
                aims.append((at, aim(d)))
            except (KeyError, TypeError):
                pass
    looks.sort(key=lambda x: x[0]), aims.sort(key=lambda x: x[0])
    when = [a[0] for a in aims]

    def aimed(at):
        i = bisect.bisect(when, at)
        near = min(range(max(0, i - 1), min(len(aims), i + 1)), key=lambda j: abs(when[j] - at), default=None)
        return aims[near][1] if near is not None and abs(when[near] - at) < 0.5 else None

    def turned(at):  # how far the camera turned in the half second before, in pictures
        a, b = aimed(at - 0.5), aimed(at)
        return max(abs(b[k] - a[k]) / EDGE[k] for k in (0, 1)) if a and b else 0.0

    ids = collections.defaultdict(list)  # number -> its looks: time, box, sureness, direction in the room, follows
    for at, faces in looks:
        a = aimed(at)
        for f in faces:
            box = (f["xmin"], f["ymin"], f["xmax"], f["ymax"])
            mid = ((box[0] + box[2]) / 2, (box[1] + box[3]) / 2)
            way = tuple(a[k] + (mid[k] - 0.5) * EDGE[k] for k in (0, 1)) if a else None
            ids[f["id"]].append((at, box, f.get("confidence", 0), way, f.get("follows")))
    if not looks:
        return print(rec, "has no humans/faces/tracked")
    end = looks[-1][0]
    life = {k: s[-1][0] - s[0][0] for k, s in ids.items()}
    short = [k for k in ids if life[k] < 1 and end - ids[k][-1][0] > 2]
    long = [k for k in ids if life[k] >= 3]
    print(f"{rec}\n  {(end - looks[0][0]) / 60:.1f} min, {len(looks)} looks, {len(ids)} numbers: {len(short)} under 1 s, {len(long)} of 3 s or more")
    for name, some in (("under 1 s", short), ("3 s or more", long)):
        if some:
            tall = [statistics.median(s[1][3] - s[1][1] for s in ids[k]) for k in some]
            sure = [statistics.median(s[2] for s in ids[k]) for k in some]
            print(f"  {name}: seen in one look {sum(len(ids[k]) == 1 for k in some)}; tall {quarters(tall)}; sure {quarters(sure)}; "
                  f"at the picture's edge {sum(any(min(s[1][0], 1 - s[1][2], s[1][1], 1 - s[1][3]) <= .01 for s in ids[k]) for k in some)}; "
                  f"the camera turning as they came {sum(turned(ids[k][0][0]) > .05 for k in some)}; follows another {sum(any(s[4] for s in ids[k]) for k in some)}")
    some = lambda k: any(s[2] >= .7 or s[1][3] - s[1][1] >= .1 for s in ids[k])  # pai_msgs::shows_someone
    near_by = lambda k: any(s[1][3] - s[1][1] >= .1 for s in ids[k])  # tall enough for a print of the face
    why = collections.Counter()
    for k in short:
        kind = "near" if near_by(k) else "far, sure" if some(k) else "nobody by the bar"
        s = ids[k]
        beside = False  # another face's box over it in the same look
        before = []  # faces of other numbers seen in the 60 s around, by how far off in the room, in widths of a face
        for j, o in ids.items():
            if j == k or life[j] < 1 or o[-1][0] < s[0][0] - 60 or o[0][0] > s[-1][0] + 60:
                continue
            same = [x for x in o if any(abs(x[0] - y[0]) < 1e-3 for y in s)]
            x = min(o, key=lambda x: min(abs(x[0] - s[0][0]), abs(x[0] - s[-1][0])))
            y = min(s, key=lambda y: abs(y[0] - x[0]))
            if not x[3] or not y[3]:
                continue
            wide = max(x[1][2] - x[1][0], y[1][2] - y[1][0]) * EDGE[0]
            off = math.hypot(x[3][0] - y[3][0], x[3][1] - y[3][1]) / max(wide, 1e-6)
            if same:
                beside |= off < 1
            else:
                before.append((off, abs(x[0] - y[0])))
        near = min((gap for off, gap in before if off < 1), default=None)
        if beside:
            why[kind, "a second box over a face that has a number"] += 1
        elif near is not None:
            why[kind, "where a longer number was, " + ("one look apart" if near <= LOOK else "within 1.5 s" if near <= 1.5 else "within a minute")] += 1
        elif any(gap <= 1.5 for _, gap in before):
            why[kind, "a longer number just lost, but elsewhere in the room"] += 1
        else:
            why[kind, "no longer number near in place or time"] += 1
    for kind in ("nobody by the bar", "far, sure", "near"):
        those = [(n, name) for (of, name), n in why.items() if of == kind]
        print(f"  {kind}: {sum(n for n, _ in those)} of {len(short)}; of the {len(long)} of 3 s or more: {sum((near_by(k), some(k)) == {'near': (True, True), 'far, sure': (False, True)}.get(kind, (False, False)) for k in long)}")
        for n, name in sorted(those, reverse=True):
            print(f"    {n:4}  {name}")
    # The same place in the room again and again is a thing, or somebody who stays there.
    places = []
    for k in short:
        way = ids[k][0][3]
        if way:
            place = next((p for p in places if math.dist(p[0], way) < 0.1), None)
            place[1].append(k) if place else places.append((way, [k]))
    places.sort(key=lambda p: -len(p[1]))
    print(f"  places in the room of the {len(short)}: {len(places)}; the fullest five:")
    for way, some in places[:5]:
        there = [k for k in long if any(s[3] and math.dist(s[3], way) < 0.1 for s in ids[k])]
        print(f"    {len(some):4} numbers, sure {quarters([ids[k][0][2] for k in some])}, tall {quarters([ids[k][0][1][3] - ids[k][0][1][1] for k in some])}, longer numbers there {len(there)}")


for each in sys.argv[1:]:
    main(each)
