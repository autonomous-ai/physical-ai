#!/usr/bin/env python3
"""Where did the head stand when the body said a hand that wasn't there?
python3 stood.py REC [--hands FILE] [--joint head_pitch]
REC is a recording by `pai-bus record-all` holding `body/joint_states`. The hands are its `body/hand`, or, where that wasn't
recorded, FILE: one time a line, in Unix milliseconds. For each: where the joint was, its goal and its load, from 0.6 s before
to 0.2 s after; then how many stood at the same place, and whether the joint was ever past that place in the same hour. A
joint that stops at one place again and again is at its own end; one that stops anywhere met something, or was late to start.
Numbers only. Counts, 4,096 a turn; more is down for the pitch."""
import argparse
import base64
import collections
import json
import math

COUNTS = 4096 / math.tau
args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
args.add_argument("rec")
args.add_argument("--hands")
args.add_argument("--joint", default="head_pitch")
args = args.parse_args()

rows, hands, pushed = [], [], False
for raw in open(args.rec, encoding="utf-8", errors="replace"):
    if "body/joint_states" not in raw and "body/hand" not in raw:
        continue
    try:
        row = json.loads(raw)
        head = row["header"]
        said, at = json.loads(base64.b64decode(row["payload_b64"])), head["at_unix_ms"]
        if head["topic"] == "body/hand":
            if said["pushed"] and not pushed:
                hands.append(at)
            pushed = said["pushed"]
        elif head["topic"] == "body/joint_states" and said["effort"]:
            i = said["name"].index(args.joint)
            rows.append((at, said["position"][i] * COUNTS, said["commanded"][i] * COUNTS, said["effort"][i] * 1000))
    except (ValueError, KeyError, TypeError):
        continue
if args.hands:
    hands = [float(line) for line in open(args.hands) if line.strip()]
rows.sort()
if not rows:
    raise SystemExit("no joint states in it")
places = sorted(r[1] for r in rows)
print(f"{len(rows)} states, {len(hands)} hands; {args.joint} stood from {places[0]:.0f} to {places[-1]:.0f}, "
      f"1 in 100 under {places[len(places) // 100]:.0f}, 1 in 100 over {places[-len(places) // 100]:.0f}")
print("each hand: ms from it, position > goal (load)")
stood = collections.Counter()
for hand in hands:
    near = [r for r in rows if hand - 600 <= r[0] <= hand + 200]
    before = [r for r in near if r[0] <= hand]
    if not before:
        continue
    last = before[-1]
    way = "up" if last[2] < last[1] else "down"
    stood[(round(last[1] / 10) * 10, way)] += 1
    print("  " + "  ".join(f"{at - hand:+.0f}: {is_at:.0f}>{goal:.0f} ({load:.0f})" for at, is_at, goal, load in near))
print("where it stood, to the nearest 10, and which way it was asked:")
for (place, way), count in sorted(stood.items()):
    past = sum(1 for r in rows if (r[1] < place - 15 if way == "up" else r[1] > place + 15))
    print(f"  {place} {way:4} {count:3} times; past it in {100 * past / len(rows):.1f} of 100 states")
