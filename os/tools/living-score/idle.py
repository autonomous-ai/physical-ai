#!/usr/bin/env python3
"""The idle half hour's counts for a build's score (#12872): what the lamp's body did with nobody asking it anything.

    python3 idle.py RECORDING.jsonl [--json]

It reads a bus recording (`pai-bus record-all`: one JSON object a line) and prints a table. It only counts: nothing on the lamp
reads it, and it passes or fails nothing. It reads the joints and not the names of moves: a sway has no name on the bus.

- Breath: the arm sinks and rises by about 60 counts and the head by about 20 (`breath.rs`, `alive.md`). What moves more than
  that within `LOOK_S` is a move; the rest is breath or stillness.
- The same move again: `CHUNK_S` of movement against every earlier `CHUNK_S`, all five joints, with size and pace taken out
  (the body plays a repeat at 0.75 to 1.2 times the size and 0.8 to 1.2 times the pace, `vary.rs`: still the same move to who
  watches). `SAME` lies between two measured things, `idle-test.py --measure`: no two different recordings of the lamp's own
  reach it (0 of 380 pairs), and 90 of 100 replays do.
- Turns back: how often a joint that travelled `BACK_COUNTS` one way goes that far the other way. Moves with no pause between
  them are one stretch, so a head that swings for half an hour is one long move; this says how often it swung.
- The moves by name: what `body/gesture` said began, for those that have a name.
- The same pose again: where the joints rest between moves, `POSE_COUNTS` apart or less on every joint.
"""
import argparse
import base64
import bisect
import json
import math
import sys

COUNTS_A_RADIAN = 4096 / (2 * math.pi)
JOINTS = ("head_pitch", "head_roll", "base_yaw", "shoulder", "elbow")   # found by name: `body/joint_states` has its own order
HZ = 10
LOOK_S = 2.0
MOVES_COUNTS = (30, 25, 25, 90, 90)   # over the breath's own reach within LOOK_S, joint by joint
TRAVEL = 8         # points a joint's speed is taken over: one step alone is mostly the encoder's noise
JOIN_S = 1.0       # two moves closer than this are one stretch
CHUNK_S = 5.0
CHUNK_POINTS = 16
CHUNK_STEP_S = 0.5
PACES = (0.8, 0.9, 1.0, 1.1, 1.25)
SAME = 0.88
BACK_COUNTS = 60    # a breath's own way on the shoulder, so a breath is never counted for the head or the base
POSE_COUNTS = 40   # a standing breath's half-way, and what a servo stops short by
REST_S = 3.0       # shorter than this isn't a pose it rests in
CAUSED_S = 1.5     # `body/now` is said each second: an ask or reflex told this near a move's beginning is its cause
GAP_S = 2.0        # joints not told for longer: the recording has a hole there


def read(lines):
    """The joints as [(s, five counts)], what `body/now` told as [(s, whether an ask or a reflex had it move)], and the names of
    the moves that began."""
    joints, told, named = [], [], []
    for line in lines:
        if not any(topic in line for topic in ('"body/joint_states"', '"body/now"', '"body/gesture"')):
            continue
        try:
            row = json.loads(line)
        except ValueError:
            continue
        topic = row.get("topic") or (row.get("header") or {}).get("topic")
        at = row.get("recv_us")
        if at is None or "payload_b64" not in row:
            continue   # the recording's head, a declaration, a notice
        try:
            said = json.loads(base64.b64decode(row["payload_b64"]))
            if topic == "body/joint_states":
                where = dict(zip(said["name"], said["position"]))
                joints.append((at / 1e6, [where[name] * COUNTS_A_RADIAN for name in JOINTS]))
            elif topic == "body/now":
                told.append((at / 1e6, bool(said.get("ask") or said.get("reflex"))))
            elif topic == "body/gesture" and said.get("state") == "began":
                named.append(str(said.get("name")))
        except (ValueError, KeyError, TypeError):
            continue
    joints.sort(key=lambda row: row[0])
    return joints, sorted(told), named


def even(joints):
    """The joints at HZ, in runs with no hole: [(start s, [five counts, ...])]."""
    runs, run = [], []
    for row in joints:
        if run and row[0] - run[-1][0] > GAP_S:
            runs.append(run)
            run = []
        run.append(row)
    if run:
        runs.append(run)
    out = []
    for run in runs:
        start, times, i, path = run[0][0], [t for t, _ in run], 0, []
        for n in range(int((run[-1][0] - start) * HZ) + 1):
            t = start + n / HZ
            while i + 1 < len(run) - 1 and times[i + 1] <= t:
                i += 1
            a, b = run[i], run[min(i + 1, len(run) - 1)]
            f = min(1.0, max(0.0, (t - a[0]) / (b[0] - a[0]))) if b[0] > a[0] else 0.0
            path.append([u + (v - u) * f for u, v in zip(a[1], b[1])])
        out.append((start, path))
    return out


def moves(path):
    """The stretches of `path` that are more than breath: [(first, last)] by index."""
    span, moving = int(LOOK_S * HZ), [False] * len(path)
    for i in range(len(path) - 1):
        ahead = path[i:i + span + 1]
        far = [j for j in range(5) if max(p[j] for p in ahead) - min(p[j] for p in ahead) >= MOVES_COUNTS[j]]
        if far:
            # The part of this window that travels, not the still part before or after it.
            for k in range(len(ahead) - TRAVEL):
                if any(abs(ahead[k + TRAVEL][j] - ahead[k][j]) * span >= MOVES_COUNTS[j] * TRAVEL for j in far):
                    for m in range(k, k + TRAVEL + 1):
                        moving[i + m] = True
    found = []
    for i, on in enumerate(moving):
        if on:
            if found and i - found[-1][1] <= JOIN_S * HZ:
                found[-1][1] = i
            else:
                found.append([i, i])
    return [(a, b) for a, b in found]


def turns_back(path, joint):
    """How often the joint turned round after `BACK_COUNTS` or more one way."""
    turns, way, far = 0, 0, path[0][joint]
    for row in path:
        now = row[joint]
        if way == 0:
            way = (now - far >= BACK_COUNTS) - (far - now >= BACK_COUNTS)
            far = now if way else far
        elif (now - far) * way > 0:
            far = now
        elif (far - now) * way >= BACK_COUNTS:
            turns, way, far = turns + 1, -way, now
    return turns


def shape(path, start, secs):
    """`secs` of the path from `start` (s in it), its place and size taken out: a unit vector. None if it hardly moves."""
    rows = []
    for i in range(CHUNK_POINTS):
        x = min(max((start + secs * i / (CHUNK_POINTS - 1)) * HZ, 0), len(path) - 1)
        a = int(x)
        b, f = min(a + 1, len(path) - 1), x - a
        rows.append([u * (1 - f) + v * f for u, v in zip(path[a], path[b])])
    middle = [sum(row[j] for row in rows) / CHUNK_POINTS for j in range(5)]
    vector = [v - m for row in rows for v, m in zip(row, middle)]
    size = math.sqrt(math.sumprod(vector, vector))
    if size / math.sqrt(CHUNK_POINTS) < min(MOVES_COUNTS) / 2:
        return None
    return [v / size for v in vector]


def repeats(runs, stretches):
    """Each `CHUNK_S` of movement that has the shape of an earlier one: [(s, s of the first like it, likeness)], and how many
    pieces there were. A piece is compared with the first of each kind only, so a loop counts as one move played often."""
    kinds, again, pieces = [], [], 0
    for (start, path), found in zip(runs, stretches):
        for first, last in found:
            t = first / HZ
            while t < max(last / HZ - CHUNK_S / 2, first / HZ + 0.01):
                if t + CHUNK_S > (len(path) - 1) / HZ:
                    break
                mine = shape(path, t, CHUNK_S)
                if mine is None:
                    t += CHUNK_S
                    continue
                pieces += 1
                best = max(((math.sumprod(mine, theirs), at) for at, shapes in kinds for theirs in shapes), default=(0, 0))
                if best[0] >= SAME:
                    again.append((start + t, best[1], best[0]))
                else:
                    # This kind, as it looks begun a little sooner or later and played at another pace.
                    low, high = max(0, t - CHUNK_S / 2), t + CHUNK_S / 2
                    starts = [low + CHUNK_STEP_S * n for n in range(int((high - low) / CHUNK_STEP_S) + 1)]
                    shapes = [shape(path, s, CHUNK_S * pace) for s in starts for pace in PACES
                              if s + CHUNK_S * pace <= (len(path) - 1) / HZ]
                    kinds.append((start + t, [s for s in shapes if s]))
                t += CHUNK_S
    return again, pieces, len(kinds)


def rests(runs, stretches):
    """Where it rests between moves: [(from s, for s, five counts)]."""
    out = []
    for (start, path), found in zip(runs, stretches):
        edges = [0] + [i for pair in found for i in pair] + [len(path) - 1]
        for a, b in zip(edges[::2], edges[1::2]):
            if b - a >= REST_S * HZ:
                still = path[a:b + 1]
                out.append((start + a / HZ, (b - a) / HZ, [sorted(p[j] for p in still)[len(still) // 2] for j in range(5)]))
    return out


def poses(resting):
    """The rests by place: [[five counts, [rest, ...]], ...], most time first."""
    kinds = []
    for rest in resting:
        near = next((k for k in kinds if all(abs(a - b) <= POSE_COUNTS for a, b in zip(k[0], rest[2]))), None)
        if near:
            near[1].append(rest)
        else:
            kinds.append([rest[2], [rest]])
    return sorted(kinds, key=lambda k: -sum(r[1] for r in k[1]))


def count(lines):
    joints, told, named = read(lines)
    if len(joints) < 2:
        return None
    runs = even(joints)
    stretches = [moves(path) for _, path in runs]
    seconds = sum((len(path) - 1) / HZ for _, path in runs)
    begins = sorted(start + a / HZ for (start, _), found in zip(runs, stretches) for a, _ in found)
    moved = sum((b - a) / HZ for found in stretches for a, b in found)
    again, pieces, kinds = repeats(runs, stretches)
    resting = rests(runs, stretches)
    places = poses(resting)
    longest = max(resting, key=lambda r: r[1], default=None)
    gaps = [b - a for a, b in zip(begins, begins[1:])]
    mean = sum(gaps) / len(gaps) if gaps else None
    spread = math.sqrt(sum((g - mean) ** 2 for g in gaps) / len(gaps)) / mean if gaps and mean else None
    when = [t for t, _ in told]
    bare = 0
    for at in begins:
        near = told[bisect.bisect_left(when, at - CAUSED_S):bisect.bisect_right(when, at + CAUSED_S)]
        bare += not any(by for _, by in near)
    often = {}
    for _, first, _ in again:
        often[first] = often.get(first, 0) + 1
    zero = joints[0][0]
    back = [sum(turns_back(path, joint) for _, path in runs) for joint in range(3)]   # the head and the base: the arm breathes
    names = {}
    for name in named:
        names[name] = names.get(name, 0) + 1
    return {
        "minutes": round(seconds / 60, 1), "holes": len(runs) - 1,
        "moves": len(begins), "moving_share": round(moved / seconds, 3) if seconds else 0,
        "turns_back_a_minute": round(max(back) * 60 / seconds, 1) if seconds else 0, "turns_back_joint": JOINTS[back.index(max(back))],
        "named": dict(sorted(names.items(), key=lambda n: (-n[1], n[0]))),
        "pieces": pieces, "kinds": kinds, "same_again": len(again),
        "most_repeated": max(often.values()) + 1 if often else (1 if pieces else 0),
        "most_repeated_first_s": round(max(often, key=often.get) - zero, 1) if often else None,
        "poses": len(places), "rests": len(resting),
        "back_to_main_pose": len(places[0][1]) - 1 if places else 0,
        "main_pose_share": round(sum(r[1] for r in places[0][1]) / sum(r[1] for r in resting), 3) if resting else None,
        "longest_breath_only_s": round(longest[1], 1) if longest else 0,
        "longest_breath_only_at_s": round(longest[0] - zero, 1) if longest else None,
        "gap_median_s": round(sorted(gaps)[len(gaps) // 2], 1) if gaps else None,
        "gap_spread": round(spread, 2) if spread is not None else None,
        "no_cause": bare if told else None,
    }


def table(c):
    rows = [
        ("Recording", f"{c['minutes']} min" + (f", {c['holes']} hole(s)" if c["holes"] else "")),
        ("Moves", f"{c['moves']}, {c['moving_share']:.0%} of the time"),
        ("Turns back", f"{c['turns_back_a_minute']} a minute ({c['turns_back_joint']})"),
        ("Moves by name", ", ".join(f"{name} {n}" for name, n in list(c["named"].items())[:5]) or "none"),
        ("The same move again", f"{c['same_again']} of {c['pieces']} pieces of {CHUNK_S:.0f} s; {c['kinds']} different; the most "
                                f"repeated played {c['most_repeated']} times"),
        ("The same pose again", f"{c['poses']} place(s) in {c['rests']} rests; back to the main one {c['back_to_main_pose']} times"
                                + (f", {c['main_pose_share']:.0%} of its rest there" if c["main_pose_share"] is not None else "")),
        ("Longest with only the breath", f"{c['longest_breath_only_s']:.0f} s"),
        ("Evenly spaced", "too few moves to say" if c["gap_spread"] is None or c["moves"] < 5 else
         f"a gap of {c['gap_median_s']:.0f} s in the middle case, spread {c['gap_spread']:.2f} of the mean (0 is a clock)"),
        ("Moves with no cause on the bus", "`body/now` isn't in this recording" if c["no_cause"] is None else
         f"{c['no_cause']} of {c['moves']}"),
    ]
    return "\n".join(["| Idle | This build |", "|---|---|"] + [f"| {a} | {b} |" for a, b in rows])


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("recording")
    parser.add_argument("--json", action="store_true", help="the numbers alone")
    args = parser.parse_args(argv)
    with open(args.recording, encoding="utf-8", errors="replace") as lines:
        counted = count(lines)
    if counted is None:
        print("no `body/joint_states` in this recording: nothing to count", file=sys.stderr)
        return 2
    print(json.dumps(counted) if args.json else table(counted))
    return 0


if __name__ == "__main__":
    sys.exit(main())
