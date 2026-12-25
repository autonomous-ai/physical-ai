"""Compare pai-posture with measured joint angles, with both programs on the host clock."""

import base64
import csv
import json
import math
import sys
from collections import defaultdict
from pathlib import Path
from statistics import median

TICK = math.tau / 4096
TOPICS = {
    "body/joint_states",
    "body/limits",
    "body/posture",
    "body/now",
    "body/hand",
    "act/progress",
    "robot/outcome",
    "act/request",
}


def records(path):
    topics = defaultdict(list)
    for line in path.open():
        if not any(t in line for t in TOPICS):
            continue
        message = json.loads(line)
        h = message.get("header")
        if not h or h["topic"] not in TOPICS or not message.get("payload_b64"):
            continue
        assert h.get("clock") != "pai-sim-scene"
        p = json.loads(base64.b64decode(message["payload_b64"]))
        topics[h["topic"]].append((h, p, message["recv_us"]))
    return topics


def values(p, limits):
    pos = {
        name: round(angle / TICK + 2048)
        for name, angle in zip(p["name"], p["position"])
    }

    def share(joint):
        lo = limits[joint]["folded"]
        hi = limits[joint]["stand"]
        return min(1, max(0, (pos[joint] - lo) / (hi - lo)))

    return (
        (pos["base_yaw"] - limits["base_yaw"]["home"]) * TICK,
        (pos["head_pitch"] - limits["head_pitch"]["home"]) * TICK,
        math.floor(50 * (share("shoulder") + share("elbow")) + 0.5),
    )


def measure(folder, *, respect_publication=True):
    case = json.loads((folder / "cases.json").read_text())
    kind = case["kind"]
    trigger = case["ask_us"]
    data = records(folder / "rec.jsonl")
    joints = data["body/joint_states"]
    poses = data["body/posture"]
    assert joints and poses and data["body/limits"]
    assert all(h["source"] == "body" for h, p, r in joints)
    assert all(h["source"] == "posture" for h, p, r in poses)
    limits = {j["name"]: j for j in data["body/limits"][0][1]["joints"]}

    # The body stamps microseconds since launch. Posture stamps CLOCK_MONOTONIC.
    # Convert between epochs using the shared wall timestamps of the two publishers.
    def origin(topic):
        return median(h["at_unix_ms"] * 1000 - h["at_us"] for h, p, r in topic)

    shift = origin(joints) - origin(poses)
    obs = [
        (
            h["at_us"] + shift,
            h["seq"],
            *values(p, limits),
            max(map(abs, p["velocity"]), default=0),
        )
        for h, p, r in joints
    ]

    def rel(t):
        return round((t - trigger) / 1e6, 4)

    published = {h["seq"]: h["at_unix_ms"] for h, p, r in joints}

    def at(t, wall_ms=None):
        # Allow for 1 ms rounding when aligning the two clocks. A sample
        # published after the report cannot have informed that report.
        return next(
            x
            for x in reversed(obs)
            if x[0] <= t + 1000 and (wall_ms is None or published[x[1]] <= wall_ms)
        )

    if kind == "push":
        lo, hi = trigger, trigger + 8_000_000
    else:
        what = ("move." if kind == "aside" else "act.") + case["move"]
        # Use the recorder clock for act bounds too: an actor can stamp its own uptime.
        lo = next(
            r
            for h, p, r in data["act/progress"]
            if p["what"] == what and p["status"] == "started"
        )
        end = next(
            r
            for h, p, r in data["act/progress"]
            if p["what"] == what and p["status"] == "done"
        )
        if kind == "dance":
            lo, hi = lo + (end - lo) / 4, end - (end - lo) / 4
        else:
            hi = end + 1_500_000
    rows = []
    for h, p, _ in poses:
        t = p["at_us"]
        if not lo <= t <= hi:
            continue
        # The evidence script also reproduces the original CI pairing.
        wall_ms = h["at_unix_ms"] if respect_publication else None
        sample, seq, yaw, pitch, share, speed = at(t, wall_ms)
        age = t - sample
        dyaw = abs(yaw - p["aim"]["yaw_rad"])
        dpitch = abs(pitch - p["aim"]["pitch_rad"])
        passed = max(dyaw, dpitch) < 1e-7 and share == p["share"]
        rows.append(
            {
                "seed": case["seed"],
                "kind": kind,
                "move": case.get("move", "push"),
                "time_s": rel(t),
                "pose_seq": h["seq"],
                "joint_seq": seq,
                "delay_ms": round(age / 1000, 3),
                "yaw": round(math.degrees(yaw), 4),
                "pitch": round(math.degrees(pitch), 4),
                "share": share,
                "said_yaw": round(math.degrees(p["aim"]["yaw_rad"]), 4),
                "said_pitch": round(math.degrees(p["aim"]["pitch_rad"]), 4),
                "said_share": p["share"],
                "stand": p["stand"],
                "speed": round(speed, 5),
                "moving": p["moving"],
                "by_hand": p["by_hand"],
                "matched": passed,
            }
        )
    assert rows
    errors = []
    if not all(r["matched"] for r in rows):
        errors.append("joint mismatch")
    if not all(r["moving"] for r in rows if r["speed"] > 0.1):
        errors.append("moving joint reported still")
    if kind == "aside":
        sign = -1 if case["move"] == "aim_left" else 1
        if not any(r["yaw"] * sign > 15 and r["stand"] == "standing" for r in rows):
            errors.append("no settled side aim")
    elif kind == "dance":
        if not any(r["moving"] and r["speed"] > 0.1 for r in rows):
            errors.append("no dancing motion")
    else:
        if not any(p["pushed"] for h, p, r in data["body/hand"] if lo < r < hi):
            errors.append("push not sensed")
        # The virtual hand lets go after 2.5 s. Check the next settled position.
        settled = [r for r in rows if r["time_s"] > 2.6 and not r["moving"]]
        if not settled or not settled[0]["by_hand"]:
            errors.append("no hand at rest")
        if not any(abs(r["yaw"] - math.degrees(at(trigger)[2])) > 10 for r in rows):
            errors.append("base did not turn")
    return case, rows, errors


if __name__ == "__main__":
    d = Path(sys.argv[1])
    case, rows, errors = measure(d)
    with (d / "posture.csv").open("w") as f:
        out = csv.DictWriter(f, fieldnames=rows[0], lineterminator="\n")
        out.writeheader()
        out.writerows(rows)
    note = ", ".join(errors) if errors else f"{len(rows)} reports match the joints"
    log = f"CASE {'bad' if errors else 'ok'} {case['kind']} | seed {case['seed']}: {note}\n{'FAIL' if errors else 'PASS'} posture\n"
    (d / "check.log").write_text(log)
    print(log, end="")
