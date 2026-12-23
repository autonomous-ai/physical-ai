#!/usr/bin/env python3
"""How long a joint takes to start moving once its goal does, from a recorded session.

usage: python3 motor-lag.py rec.jsonl [...]     (body/joint_states, as record-all writes it)

A start: a joint's goal still for 0.5 s, then moving at least 12 counts within 0.4 s. The lag is
from the goal's first change to the first read at least 4 counts from where the joint rested, the
way the goal went. A joint that never gets there within 1.5 s counts as "never" and isn't in the
medians. body/joint_states comes every 100 ms or so, so one lag is good to about that; the median
of many is better. Prints numbers only.
"""
import base64
import json
import statistics
import sys

COUNTS = 4096 / 6.283185307179586


def samples(path):
    for line in open(path):
        if '"body/joint_states"' not in line:
            continue
        try:
            row = json.loads(line)
        except ValueError:
            continue
        if row.get("payload_b64"):
            row["payload"] = base64.b64decode(row["payload_b64"]).decode()
        body = row.get("payload") or row.get("json") or row.get("value") or {}
        if isinstance(body, str):
            body = json.loads(body)
        if not body.get("commanded") or not body.get("position"):
            continue
        header = row.get("header") or {}
        at = header.get("at_us") or row.get("recv_us")
        yield at / 1e6, body["name"], body["position"], body["commanded"]


def lags(rows):
    found = {}
    names = rows[0][1]
    for joint, name in enumerate(names):
        at = [row[0] for row in rows]
        read = [row[2][joint] * COUNTS for row in rows]
        goal = [row[3][joint] * COUNTS for row in rows]
        index = 1
        while index < len(rows):
            moved = abs(goal[index] - goal[index - 1]) >= 0.8
            before = [k for k in range(max(0, index - 40), index) if at[index] - at[k] <= 0.6]
            still = (
                before
                and at[index] - at[before[0]] >= 0.5
                and max(goal[k] for k in before) - min(goal[k] for k in before) < 0.8
            )
            if not (moved and still):
                index += 1
                continue
            start, rest = index, read[index - 1]
            ahead = [k for k in range(start, min(len(rows), start + 60)) if at[k] - at[start] <= 1.5]
            early = [goal[k] - goal[start - 1] for k in ahead if at[k] - at[start] <= 0.4]
            far = max(early, key=abs)
            if abs(far) >= 12:
                way = 1 if far > 0 else -1
                hit = next((k for k in ahead if (read[k] - rest) * way >= 4), None)
                # The goal's last still sample to its first moved one bounds when it began.
                began = (at[start - 1] + at[start]) / 2
                found.setdefault(name, []).append(None if hit is None else (at[hit] - began) * 1000)
            index = ahead[-1] + 1
    return found


everything = {}
for path in sys.argv[1:]:
    rows = list(samples(path))
    if len(rows) < 10:
        print(f"{path}: {len(rows)} joint samples, skipped")
        continue
    gaps = [(b[0] - a[0]) * 1000 for a, b in zip(rows, rows[1:])]
    print(f"{path}: {len(rows)} samples, {statistics.median(gaps):.0f} ms apart")
    for name, values in lags(rows).items():
        everything.setdefault(name, []).extend(values)
print(f"{'joint':<14}{'starts':>7}{'never':>7}{'median':>8}{'p10':>7}{'p90':>7}  ms")
for name, values in everything.items():
    good = sorted(value for value in values if value is not None)
    if not good:
        print(f"{name:<14}{len(values):>7}{len(values):>7}")
        continue
    pick = lambda share: good[min(len(good) - 1, int(share * len(good)))]
    print(
        f"{name:<14}{len(values):>7}{len(values) - len(good):>7}"
        f"{statistics.median(good):>8.0f}{pick(0.1):>7.0f}{pick(0.9):>7.0f}"
    )
