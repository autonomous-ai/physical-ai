#!/usr/bin/env python3
"""What do the body's own moves cost its motors, with nobody near? python3 cost.py REC [REC...]
REC is a recording by `pai-bus record-all` holding `body/joint_states` (and `body/hand`), of hours in which nobody touched
the lamp: so every load in it is the body's own, and every hand it said is a false one. For the base, the roll and the pitch:
the load by how fast the joint really turned, what is left of the load when each explanation is taken off it, and what stood
in the half second before each false hand. Numbers only. Position in counts (4,096 a turn), load in thousandths of full."""
import base64
import collections
import json
import math
import sys

COUNTS = 4096 / math.tau
JOINTS = ("base_yaw", "head_roll", "head_pitch")
AT_REST = {"base_yaw": 220, "head_roll": 150, "head_pitch": 240}  # `Limits.load` of a folded lamp
LASTS_S = 0.12  # `load_steps`, six of 20 ms
EDGES = (0, 5, 25, 50, 100, 200, 300, 400, 600, 1e9)


def read(path):
    for raw in open(path, encoding="utf-8", errors="replace"):
        if "body/joint_states" not in raw and "body/hand" not in raw:
            continue
        try:
            row = json.loads(raw)
            head = row.get("header") or {}
            topic = head.get("topic") or row.get("topic")
            if topic in ("body/joint_states", "body/hand"):
                # When the body said it, not when the recorder got to it.
                at = head["at_us"] / 1e6 if "at_us" in head else row["recv_us"] / 1e6
                yield topic, at, json.loads(base64.b64decode(row["payload_b64"]))
        except (ValueError, KeyError, TypeError):
            continue


def fit(rows, names):
    """Least squares of the load on 1 and the named facts, solved by elimination."""
    size = len(names) + 1
    table = [[0.0] * (size + 1) for _ in range(size)]
    for row in rows:
        facts = [1.0, *(row[name] for name in names)]
        for i in range(size):
            for j in range(size):
                table[i][j] += facts[i] * facts[j]
            table[i][size] += facts[i] * row["load"]
    for i in range(size):
        best = max(range(i, size), key=lambda k: abs(table[k][i]))
        table[i], table[best] = table[best], table[i]
        if abs(table[i][i]) < 1e-9:
            return None
        for k in range(size):
            if k != i:
                share = table[k][i] / table[i][i]
                table[k] = [a - share * b for a, b in zip(table[k], table[i])]
    return [table[i][size] / table[i][i] for i in range(size)]


def share(values, part):
    values = sorted(values)
    return values[min(len(values) - 1, int(part * len(values)))] if values else 0


def runs(rows, over):
    """How often `over` holds without a break for as long as the body asks before it gives way."""
    count, since, said = 0, None, False
    for row in rows:
        if not over(row):
            since, said = None, False
        else:
            since = row["at"] if since is None else since
            if not said and row["at"] - since >= LASTS_S:
                count, said = count + 1, True
    return count


for rec in sys.argv[1:]:
    states, pushes, pushed = [], [], False
    for topic, at, said in read(rec):
        if topic == "body/hand":
            if said["pushed"] and not pushed:
                pushes.append(at)
            pushed = said["pushed"]
        elif said.get("effort") and len(said["effort"]) == len(said["name"]):
            states.append((at, said))
    states.sort(key=lambda s: s[0])
    if len(states) < 3:
        print(f"{rec}: no joint states in it")
        continue
    gaps = [b[0] - a[0] for a, b in zip(states, states[1:])]
    print(f"{rec}: {(states[-1][0] - states[0][0]) / 60:.0f} min, {len(states)} joint states, one each {share(gaps, .5) * 1000:.0f} ms "
          f"(1 in 100 later than {share(gaps, .99) * 1000:.0f}); a hand said {len(pushes)} times")
    tables = {}
    for joint in JOINTS:
        rows, before = [], None
        for at, said in states:
            i = said["name"].index(joint)
            is_at, asked = said["position"][i] * COUNTS, said["commanded"][i] * COUNTS
            if before and 0 < at - before[0] < 0.25:
                span = at - before[0]
                speed, wish = (is_at - before[1]) / span, (asked - before[2]) / span
                rows.append({"at": at, "load": said["effort"][i] * 1000, "speed": abs(speed), "asked": abs(wish), "gap": abs(asked - is_at),
                             "faster": abs(speed - before[3]) / span if before[3] is not None else 0.0})
                before = (at, is_at, asked, speed)
            else:
                before = (at, is_at, asked, None)
        tables[joint] = rows
        if not rows:
            continue
        print(f"\n  {joint}: load at rest up to {AT_REST[joint]} is no hand today")
        print("    turning, counts/s      rows   load: middle  99 in 100  most")
        for low, high in zip(EDGES, EDGES[1:]):
            loads = [r["load"] for r in rows if low <= r["speed"] < high]
            if loads:
                name = f"{low} to {high}" if high < 1e9 else f"{low} and more"
                print(f"    {name:20} {len(loads):7} {share(loads, .5):13.0f} {share(loads, .99):10.0f} {max(loads):5.0f}")
        bound = AT_REST[joint]
        print(f"    left over, by what is taken off:       the numbers{'':21} middle  99 in 100  most   over {bound} for {LASTS_S:.2f} s")
        print(f"    {'nothing (today)':38} {'':32} {share([r['load'] for r in rows], .5):6.0f} {share([r['load'] for r in rows], .99):10.0f} "
              f"{max(r['load'] for r in rows):5.0f}   {runs(rows, lambda r: r['load'] > bound):5} times")
        for title, names in (("how fast it turns", ["speed"]), ("how fast it turns and gathers speed", ["speed", "faster"]),
                             ("how fast it was asked to turn", ["asked"]), ("how far it is behind", ["gap"])):
            found = fit(rows, names)
            if not found:
                continue
            for row in rows:
                row["left"] = row["load"] - sum(k * f for k, f in zip(found, [1.0, *(row[n] for n in names)]))
            left = [r["left"] for r in rows]
            print(f"    {title:38} {' '.join(f'{k:.4g}' for k in found):32} {share(left, .5):6.0f} {share(left, .99):10.0f} {max(left):5.0f}   "
                  f"{runs(rows, lambda r: r['left'] > bound):5} times")
    print("\n  the half second before each hand it said, most of each: load / turning / asked / behind")
    which = collections.Counter()
    for number, push in enumerate(pushes):
        lines = {}
        for joint, rows in tables.items():
            last = [r for r in rows if push - 0.5 <= r["at"] <= push]
            if last:
                lines[joint] = [max(r[k] for r in last) for k in ("load", "speed", "asked", "gap")]
        if not lines:
            continue
        worst = max(lines, key=lambda j: lines[j][0] / AT_REST[j])
        which[worst] += 1
        if number < 40:
            print(f"    {push - states[0][0]:7.0f} s  {worst:10} " + " / ".join(f"{v:.0f}" for v in lines[worst]))
    print("  the joint nearest its bound: " + (", ".join(f"{j} {n}" for j, n in which.most_common()) or "none"))
