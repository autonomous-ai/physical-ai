#!/usr/bin/env python3
"""What were the faces the world told as come? python3 short-faces.py REC [REC...]
REC is a recording by `pai-bus record-all`. For each number the world gave somebody (`people[].track`): how long it was in
view, how sure the detector was, how tall it was, and whether the eyes themselves would have counted it as someone
(`pai_eyes::away::face_counts`: 0.70 sure, or a tenth of the picture tall, in any look). Counts only, nothing of a picture."""
import base64
import collections
import json
import statistics
import sys

SURE, TALL = 0.70, 0.10
TOPICS = ("humans/faces/tracked", "world/state", "world/events")


def read(path):
    for raw in open(path, encoding="utf-8"):
        try:
            row = json.loads(raw)
            topic = row["header"].get("topic") or row["topic"] if "header" in row else row["topic"]
            if topic in TOPICS:
                yield topic, row.get("recv_us") or row["header"]["at_us"], json.loads(base64.b64decode(row["payload_b64"]))
        except (ValueError, KeyError, TypeError):
            continue


def middle(values):
    return statistics.median(values) if values else 0


for rec in sys.argv[1:]:
    looks, track_of, told, seen = collections.defaultdict(list), {}, collections.Counter(), collections.defaultdict(list)
    for topic, at, d in read(rec):
        if topic == "humans/faces/tracked":
            for face in d.get("faces", []):
                edge = min(face["xmin"], face["ymin"], 1 - face["xmax"], 1 - face["ymax"]) <= 0.01
                looks[face["id"]].append((at, face["confidence"], face["ymax"] - face["ymin"], edge))
        elif topic == "world/state":
            for person in d.get("people") or []:
                seen[person["track"]].append(at)
                for face in [person["track"], *(person.get("ids") or [])]:
                    track_of[face] = person["track"]
        elif d.get("kind") == "face_came":
            told[d.get("ref")] += 1
    groups = collections.defaultdict(list)
    for track in seen:
        its = [look for face, all_looks in looks.items() if track_of.get(face) == track for look in all_looks]
        if not its:
            groups["no look of theirs in the file"].append((0, 0, 0, False, told[track]))
            continue
        its.sort()
        life = (its[-1][0] - its[0][0]) / 1e6
        counts = any(sure >= SURE or tall >= TALL for _, sure, tall, _ in its)
        name = f"{'someone' if counts else 'nobody '} by the eyes' own bar, {'under 1 s' if life < 1 else '1 to 10 s' if life < 10 else 'longer   '}"
        groups[name].append((life, max(x[1] for x in its), max(x[2] for x in its), any(x[3] for x in its), told[track]))
    print(f"{rec}: {len(seen)} numbers, {sum(told.values())} told as come")
    for name, its in sorted(groups.items()):
        print(f"  {name}: {len(its):3} numbers, {sum(x[4] for x in its):3} told as come; in the middle {middle([x[0] for x in its]):.1f} s, "
              f"sure {middle([x[1] for x in its]):.2f}, tall {middle([x[2] for x in its]):.3f}; {sum(x[3] for x in its)} at the picture's edge")
