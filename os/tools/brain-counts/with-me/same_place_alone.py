#!/usr/bin/env python3
"""Alone and with nothing asked of it, does the lamp still see the same place ten seconds later? (`pai-thought`'s pause: Reviewer 5 on #13165, 29 Dec: a thought lasts as long as it still sees the place it was about.)
No model, no picture, no word.

    same_place_alone.py [--day YYYY-MM-DD] --from HH:MM --to HH:MM FILE...      with body/joint_states, body/gaze_command, act/progress, world/state
    same_place_alone.py --test

*Another place* is the program's own: `Pose::moved` (`head_settle.rs`) over `SAME_PLACE` (`describe.rs`), 5 of 100 of the picture by the turn of the aim or by any one joint of the arm alone. Every `AFTER` ms while the world says that nobody is
there, the pose then and `AFTER` ms later, by what went on between:
- *nothing*: no act or move under way, by `act/progress`, and `body/gaze_command` named the same look at a thing, or none, all the while. So its breathing, its seat, and what the body does by itself
- *it was sent to a thing*: another look, or a thing let go of. *An act or a move*: one was under way

Bar, set before the run, over fifty with nothing: another place in **at most 1 in 20.** Held: "it still sees that place" can end a thought's stay, with no list of causes. Missed: its own small moves would wake it, and the table says how far they go.
"""
import argparse, bisect, collections, datetime, math, pathlib, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "who-it-turns-to"))
import one_thing as ot  # noqa: E402

ACT, WORLD, AFTER, FRESH, SAME_PLACE = "act/progress", "world/state", 10_000, 300, 0.05
ARM, WIDE, HIGH = ("shoulder", "elbow", "head_roll", "head_pitch"), 2 * 760 * math.tau / 4096, 2 * 555 * math.tau / 4096
KINDS = ("nothing", "it was sent to a thing", "an act or a move")


def moved(one, other):
    aim = lambda pose: pose["head_pitch"] + pose["shoulder"] - pose["elbow"]  # noqa: E731
    return max(abs(one["base_yaw"] - other["base_yaw"]) / WIDE, abs(aim(one) - aim(other)) / HIGH, *(abs(one[joint] - other[joint]) / HIGH for joint in ARM))


def count(rows):
    poses, looks, alone, begun, busy = [], [], [], {}, []
    for at, topic, body in rows:
        if topic == ot.JOINTS:
            pose = dict(zip(body.get("name") or [], body.get("position") or []))
            if {"base_yaw", *ARM} <= pose.keys():
                poses.append((at, pose))
        elif topic == ot.GAZE:
            look = (body.get("thing") or {}).get("look")
            if not looks or looks[-1][1] != look:
                looks.append((at, look))
        elif topic == WORLD:
            alone.append((at, (body.get("here") or {}).get("someone") is False and not body.get("people_in_view")))
        elif topic == ACT and body.get("kind") == "move":
            if body.get("status") == "started":
                begun.setdefault(body["id"], at)
            elif body.get("status") in ("done", "stopped", "failed"):
                busy.append((begun.pop(body["id"], at - (body.get("took_ms") or 0)), at))
    busy += [(at, float("inf")) for at in begun.values()]
    times, worlds, out = [at for at, _ in poses], [at for at, _ in alone], collections.defaultdict(list)

    def pose_at(at):
        n = bisect.bisect_right(times, at) - 1
        return poses[n][1] if n >= 0 and at - times[n] <= FRESH else None
    for at in range(int(rows[0][0]), int(rows[-1][0]) - AFTER, AFTER) if rows else ():
        until = at + AFTER
        there = alone[max(bisect.bisect_right(worlds, at) - 1, 0):bisect.bisect_right(worlds, until)]
        was, now = pose_at(at), pose_at(until)
        if was is None or now is None or not there or not all(nobody for _, nobody in there):
            continue
        # One that ended just before is still settling.
        kind = KINDS[2] if any(since <= until and ended >= at - 1_000 for since, ended in busy) else KINDS[1] if any(at - 1_000 < when <= until for when, _ in looks) else KINDS[0]
        out[kind].append(moved(was, now))
    return out


def show(out):
    print("| ten seconds alone, and between them | times | another place | how far, the middle | nine in ten under |\n|---|---:|---:|---:|---:|")
    for kind in KINDS:
        far = sorted(out[kind])
        if far:
            print(f"| {kind} | {len(far)} | {sum(one > SAME_PLACE for one in far)} | {100 * far[len(far) // 2]:.1f} of 100 | {100 * far[len(far) * 9 // 10]:.1f} |")
    still = out[KINDS[0]]
    other = sum(one > SAME_PLACE for one in still)
    print(f"\n- with nothing between, another place in {other} of {len(still)} · bar 1 in 20: " + ("too few to say" if len(still) < 50 else "held" if other * 20 <= len(still) else "**missed**"))


def test():
    s, names = 1000, ["base_yaw", *ARM]

    def day(yaw, *more, nobody=True):
        rows = [(at, ot.JOINTS, {"name": names, "position": [yaw(at) + 0.005 * math.sin(at / 900), 0.0, 0.0, 0.0, 0.0]}) for at in range(0, 41 * s, 80)]
        rows += [(at, WORLD, {"here": {"someone": not nobody}, "people_in_view": 0}) for at in range(0, 41 * s, 1000)] + [(0, ot.GAZE, {"thing": {"look": 1}})]
        return {kind: [one > SAME_PLACE for one in far] for kind, far in count(sorted([*rows, *more], key=lambda row: row[0])).items()}
    assert day(lambda at: 0.0) == {KINDS[0]: [False] * 3, KINDS[1]: [False]}, day(lambda at: 0.0)       # the first look is new in the first ten seconds
    turned = lambda at: 0.0 if at < 25 * s else 0.4  # noqa: E731
    assert day(turned)[KINDS[0]] == [False, True, False]
    assert day(turned, (24 * s, ot.GAZE, {"thing": {"look": 2}}))[KINDS[1]] == [False, True]
    act = [(24 * s, ACT, {"id": "m", "kind": "move", "status": "started"}), (26 * s, ACT, {"id": "m", "kind": "move", "status": "done"})]
    assert day(turned, *act)[KINDS[2]] == [True]
    assert day(turned, nobody=False) == {}
    arm = {"base_yaw": 0, "shoulder": 0.0, "elbow": 0.0, "head_roll": 0, "head_pitch": 0}
    assert moved(arm, {**arm, "shoulder": 0.2, "elbow": 0.2}) > SAME_PLACE, "the arm carries the camera though the aim stays"
    show(count([(at, ot.JOINTS, {"name": names, "position": [0.0] * 5}) for at in range(0, 41 * s, 80)] + [(41 * s, WORLD, {})]))
    print("test: green")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser()
    ask.add_argument("--day")
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", required=True)
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    day = datetime.date.fromisoformat(args.day) if args.day else datetime.datetime.now(ot.ZONE).date()
    since, until = (datetime.datetime.combine(day, datetime.time.fromisoformat(at), ot.ZONE).timestamp() * 1000 for at in (args.since, args.to))
    until += 86_400_000 * (until < since)     # past midnight
    rows = sorted(((one[0], one[2], one[3]) if len(one) == 4 else one for name in args.files for one in ot.messages(name, (WORLD, ACT)) if since <= one[0] <= until), key=lambda one: one[0])
    show(count(ot.need(rows, ot.GAZE, ot.JOINTS, WORLD, ACT)))


if __name__ == "__main__":
    main()
