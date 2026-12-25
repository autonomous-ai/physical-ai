#!/usr/bin/env python3
"""How many numbers did the people in a recording have? python3 tracks.py REC [REC...]
REC is a recording by `pai-bus record-all`. It prints counts only: the eyes' passing ids (`humans/faces/tracked`), the
world's `people[].track`, the persons the eyes knew, and the events told of a face or an arrival."""
import base64, collections, json, sys
for rec in sys.argv[1:]:
    ids, tracks, per, events, states, most = set(), set(), collections.defaultdict(set), collections.Counter(), 0, 0
    first = last = None
    for raw in open(rec, encoding="utf-8"):
        try:
            row = json.loads(raw)
            topic = row["header"].get("topic") or row["topic"]
            if topic not in ("humans/faces/tracked", "world/state", "world/events"):
                continue
            at = row.get("recv_us") or row["header"]["at_us"]
            d = json.loads(base64.b64decode(row["payload_b64"]))
        except (ValueError, KeyError, TypeError):
            continue
        first, last = first or at, at
        if topic == "humans/faces/tracked":
            ids |= {f["id"] for f in d.get("faces", [])}
        elif topic == "world/events":
            events[d.get("kind")] += 1
        else:
            people = d.get("people") or []
            states, most = states + 1, max(most, len(people))
            for p in people:
                tracks.add(p["track"])
                if p.get("person"):
                    per[p["person"]].add(p["track"])
    if first is None:
        print(rec, "has none of the three topics")
        continue
    print(f"{rec}\n  {(last - first) / 6e7:.1f} min, {states} states, at most {most} in view")
    print(f"  the eyes' passing ids: {len(ids)}   the world's tracks: {len(tracks)}")
    print(f"  known persons: {len(per)}, tracks of each: {sorted((len(t) for t in per.values()), reverse=True)}")
    print("  events:", {k: events[k] for k in ("arrived", "left", "face_came", "face_gone", "known")})
