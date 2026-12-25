#!/usr/bin/env python3
"""The head pads' contacts against the body's own turning, from a recording. Reads files only: it talks
to no lamp, and prints numbers only (times, pad numbers, joint angles), no words and no pictures.

    python3 count.py RECORDING [--from-unix A] [--to-unix B] [--rows]

RECORDING is a `pai-bus record` folder or a `pai-bus record-all` file. It needs `controls/touch_state`
and `body/joint_states`; `body/hand` is used when it is there.

It answers, in this order:
1. Which came first? For each contact, when the turn it falls in began and ended (`turn+` is how long the
   body had been turning when the pad fired; a turn that begins after the contact is listed as `after`).
2. What does a pad feel? Its on-time, how often its line let go within the contact, and whether it let go
   as the turn ended (the load of the motors), or stayed on at the new pose (the cable or the shell).
3. What sets it off? All the turns, by the base's speed, effort, direction and angle, with and without one.

A turn: samples in a row in which a joint moves faster than MOVES, joined over gaps up to JOIN. These two
only sort the recording for reading; nothing on the lamp uses them.
"""

import argparse
import base64
import json
import statistics
from pathlib import Path

MOVES = 0.05  # rad/s, about 3 degrees a second
JOIN = 250_000  # us
DEGREES = 57.29578
WANTED = ("controls/touch_state", "body/joint_states", "body/hand")


def load(path):
    """{topic: [(at_us, payload)]} on the wall clock, in time order.

    `at_us` is each publisher's own clock: pai-controls counts from the host's boot, pai-body from its own
    start. So each publisher's stamps are moved by the middle of `at_unix_ms - at_us`, one offset for a
    whole run of a program, and `began_us` inside a payload with them."""
    path = Path(path)
    files = sorted(path.glob("*.jsonl")) if path.is_dir() else [path]
    runs = {}
    for file in files:
        with file.open() as lines:
            for line in lines:
                entry = json.loads(line)
                header = entry.get("header")
                if not header or header["topic"] not in WANTED or "payload_b64" not in entry:
                    continue
                payload = json.loads(base64.b64decode(entry["payload_b64"]) or b"null")
                run = runs.setdefault((header["topic"], header["boot"]), [])
                run.append((header["at_us"], header["at_unix_ms"] * 1000, payload))
    topics = {}
    for (topic, _), messages in runs.items():
        offset = int(statistics.median(wall - at for at, wall, _ in messages))
        for at, _, payload in messages:
            for source in payload.get("sources", ()):
                if source.get("began_us"):
                    source["began_us"] += offset
            topics.setdefault(topic, []).append((at + offset, payload))
    for messages in topics.values():
        messages.sort(key=lambda message: message[0])
    return topics


def contacts(states):
    """[{id, began, ended, on, lets, masks}] from controls/touch_state: `on` is the time a pad was read
    touched, `lets` how often every pad let go before the contact ended, `masks` the pads in order."""
    found, now = [], None
    for at, state in states:
        head = next((s for s in state["sources"] if s["source"] == "head"), None)
        if head is None:
            continue
        key, mask = head.get("contact_id"), head.get("active_mask") or 0
        if now and key != now["id"]:
            now["ended"] = at
            found.append(now)
            now = None
        if key is None:
            continue
        if now is None:
            now = {"id": key, "began": head.get("began_us") or at, "ended": None, "on": 0, "lets": 0}
            now.update(masks=[], last=None)
        if now["last"]:
            was_at, was = now["last"]
            now["on"] += (at - was_at) if was else 0
            now["lets"] += bool(was and not mask)
        if not now["masks"] or now["masks"][-1] != mask:
            now["masks"].append(mask)
        now["last"] = (at, mask)
        if mask:
            now["off"] = None
        elif not now.get("off"):
            now["off"] = at
    return found


def samples(joints):
    """[(at_us, {joint: (position, speed, effort)})], the speed from the positions themselves."""
    rows, before = [], None
    for at, state in joints:
        effort = state["effort"] or [0.0] * len(state["name"])
        places = dict(zip(state["name"], state["position"]))
        speeds = dict.fromkeys(places, 0.0)
        if before and 0 < at - before[0] < 500_000:
            seconds = (at - before[0]) / 1e6
            speeds = {n: (p - before[1].get(n, p)) / seconds for n, p in places.items()}
        rows.append((at, {n: (places[n], speeds[n], e) for n, e in zip(state["name"], effort)}))
        before = (at, places)
    return rows


def turns(rows):
    """[{from, to, rows}]: when the body moved."""
    found = []
    for at, joints in rows:
        if max(abs(speed) for _, speed, _ in joints.values()) < MOVES:
            continue
        if found and at - found[-1]["to"] <= JOIN:
            found[-1]["to"] = at
            found[-1]["rows"].append((at, joints))
        else:
            found.append({"from": at, "to": at, "rows": [(at, joints)]})
    for turn in found:
        names = turn["rows"][0][1]
        travel = {n: turn["rows"][-1][1][n][0] - turn["rows"][0][1][n][0] for n in names}
        turn["most"] = max(travel, key=lambda n: abs(travel[n]))
        turn["travel"] = travel
        turn["speed"] = {n: max(abs(j[n][1]) for _, j in turn["rows"]) for n in names}
        turn["effort"] = {n: max(j[n][2] for _, j in turn["rows"]) for n in names}
    return found


def nearest(found, at):
    """The turn `at` falls in, else the last one ended before it, and the first begun after it."""
    before = [t for t in found if t["from"] <= at]
    after = [t for t in found if t["from"] > at]
    return (before[-1] if before else None), (after[0] if after else None)


def middle(values):
    values = list(values)
    return f"{statistics.median(values):.2f}" if values else "-"


def ms(us):
    return "-" if us is None else f"{us / 1000:.0f}"


def report(topics, since=None, until=None, rows_too=False):
    inside = lambda at: (since is None or at >= since) and (until is None or at <= until)
    states = [m for m in topics.get("controls/touch_state", []) if inside(m[0])]
    joints = [m for m in topics.get("body/joint_states", []) if inside(m[0])]
    pushes = [at for at, hand in topics.get("body/hand", []) if inside(at) and hand["pushed"]]
    if not states or not joints:
        return ["needs controls/touch_state and body/joint_states in the recording"]
    seconds = (joints[-1][0] - joints[0][0]) / 1e6
    rows = samples(joints)
    found, touched = turns(rows), contacts(states)
    zero = joints[0][0]
    moving = sum(t["to"] - t["from"] for t in found) / 1e6
    out = [f"{seconds / 60:.1f} min; {len(touched)} contacts; {len(found)} turns, {moving:.0f} s of moving"]
    hit = set()
    placed = {"during": 0, "after": 0, "still": 0}
    out.append("at_s  pads         on_ms  length_ms  lets  turn+_ms  since_end_ms  next_turn_ms  joint  "
               "travel_deg  yaw_deg  yaw_at_release  off_after_turn_ms  effort  pushed_ms")
    for c in touched:
        last, following = nearest(found, c["began"])
        row = min(rows, key=lambda r: abs(r[0] - c["began"]))[1]
        off = c.get("off") or c["ended"]
        gone = min(rows, key=lambda r: abs(r[0] - off))[1]
        # A sample is said up to 80 ms after the fact, so a turn's end is known to one of them.
        during = last is not None and c["began"] <= last["to"] + 80_000
        kind = "during" if during else "after" if last and c["began"] - last["to"] < 1_500_000 else "still"
        placed[kind] += 1
        if during:
            hit.add(last["from"])
        push = next((p for p in pushes if abs(p - c["began"]) < 1_500_000), None)
        yaw = "base_yaw"
        out.append(" ".join(str(v) for v in (
            f"{(c['began'] - zero) / 1e6:.2f}", ">".join(f"{m:b}" for m in c["masks"][:6]),
            ms(c["on"]), ms(off - c["began"]), c["lets"],
            ms(c["began"] - last["from"]) if last else "-",
            0 if during else (ms(c["began"] - last["to"]) if last else "-"),
            ms(following["from"] - c["began"]) if following else "-",
            last["most"] if last else "-",
            f"{last['travel'][last['most']] * DEGREES:.1f}" if last else "-",
            f"{row[yaw][0] * DEGREES:.1f}", f"{gone[yaw][0] * DEGREES:.1f}",
            ms(off - last["to"]) if last else "-",
            f"{max(e for _, _, e in row.values()):.2f}", ms(push - c["began"]) if push else "-")))
    out.append("contacts begun: " + ", ".join(f"{k} a turn {v}" if k != "still" else f"with the body still {v}"
                                              for k, v in placed.items()))
    out.append("turns of the base over 5 degrees, with and without a contact begun in them:")
    big = [t for t in found if abs(t["travel"].get("base_yaw", 0)) * DEGREES > 5]
    for name, some in (("with", [t for t in big if t["from"] in hit]),
                       ("without", [t for t in big if t["from"] not in hit])):
        out.append(
            f"  {name}: {len(some)}; middle of speed {middle(t['speed']['base_yaw'] * DEGREES for t in some)} deg/s,"
            f" effort {middle(t['effort']['base_yaw'] for t in some)},"
            f" travel {middle(abs(t['travel']['base_yaw']) * DEGREES for t in some)} deg,"
            f" to the left {sum(t['travel']['base_yaw'] > 0 for t in some)},"
            f" yaw at the end {middle(t['rows'][-1][1]['base_yaw'][0] * DEGREES for t in some)} deg")
    if rows_too:
        out.append("samples, 0.5 s before each contact to 1 s after its release: at_ms mask then "
                   "position_deg/speed/effort of each joint")
        for c in touched:
            out.append(f"contact {(c['began'] - zero) / 1e6:.2f}")
            for at, joint in rows:
                if c["began"] - 500_000 <= at <= (c.get("off") or c["ended"]) + 1_000_000:
                    out.append(f"  {(at - c['began']) / 1000:.0f} " + " ".join(
                        f"{p * DEGREES:.1f}/{s * DEGREES:.0f}/{e:.2f}" for p, s, e in joint.values()))
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("recording")
    parser.add_argument("--from-unix", type=float, help="seconds")
    parser.add_argument("--to-unix", type=float, help="seconds")
    parser.add_argument("--rows", action="store_true")
    given = parser.parse_args()
    since, until = (None if at is None else at * 1e6 for at in (given.from_unix, given.to_unix))
    print("\n".join(report(load(given.recording), since, until, given.rows)))


if __name__ == "__main__":
    main()
