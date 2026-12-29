#!/usr/bin/env python3
"""The thinking names a thing, and its next thought is to begin once its head has gone there and stands. By what can it tell? Each rule is played over the ways
the arm really took. No model, no picture, no word, no name of a thing.

    what_ends_the_wait.py --day YYYY-MM-DD --from HH:MM --to HH:MM FILE...      with body/gaze_command, body/joint_states, thought/step, mind/state, act/progress
    what_ends_the_wait.py --test

Two pictures in a row that stand came too early in 53 to 89 of 100 (Light's `seen_what_it_attends.py`, print 3336): the arm leaves its old place 0.43 s after the sending in
the middle, nine in ten under 2.12 s, and is under way for 2.5 s, so two within a slow turn look alike too. The rules, the simplest first:

- *two that stand*: as counted there
- *left, then two that stand*: as `turning.rs` has it at a2bf2fbde8. Asked where the thing lies off the middle; one that never leaves is given 2 s (`head_settle::SETTLE_AT_MOST_US`)
- *left, then the body stands*: the same, but its end is the first picture at which the camera's aim doesn't turn, by `head_settle::head_by` with `movement_only`
- each with *an act first*: while a move is under way the 2 s don't run, as the head isn't free to go

A picture each 0.33 s, begun at ten moments; the times of the real ones aren't in it. **Bar, set before the run, for a new name, over ten and more:** too early in at most 1 of 10 · it ends within 1 s of the arrival in the middle ·
where no turn comes nine in ten end within 2.5 s. The first in this order that holds all three is built, none else.
"""
import argparse, bisect, datetime, math, pathlib, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import same_place_alone as sp  # noqa: E402

ot, WITHIN, LONGEST, APART, LIMIT, STILL = sp.ot, 5_000, 15_000, 333, 2_000, 25 * math.tau / 4096
RULES = ("two that stand", "left, then two that stand", "left, then two that stand, an act first", "left, then the body stands", "left, then the body stands, an act first")


def turns(before, now):
    """Whether the camera's aim turned between two readings (ms, pose), as fast as `head_settle` calls moving."""
    seconds = max(now[0] - before[0], 1) / 1000
    aim = lambda pose: (pose["base_yaw"], pose["head_roll"], pose["head_pitch"] + pose["shoulder"] - pose["elbow"])  # noqa: E731
    return any(abs(a - b) / seconds > STILL for a, b in zip(aim(before[1]), aim(now[1])))


def ends(rule, sent, off, times, poses, busy, begun):
    """When the wait ends (ms), or None within LONGEST."""
    n_at = lambda at: max(bisect.bisect_right(times, at) - 1, 0)  # noqa: E731
    first, since, last = poses[n_at(sent)][1], sent, None
    left = not off or rule == RULES[0]
    at = sent + begun
    while at <= sent + LONGEST:
        n = n_at(at)
        pose = poses[n][1]
        if rule.endswith("an act first") and any(a <= at <= b for a, b in busy):
            since = at
        left = left or sp.moved(first, pose) > sp.SAME_PLACE
        if left or at - since >= LIMIT:
            if "body stands" in rule:
                # The body works out its speeds over its last 80 ms.
                if n and at > sent and not turns(poses[n - 1], poses[n]):
                    return at
            elif last is not None and sp.moved(last, pose) <= sp.SAME_PLACE:
                return at
        last, at = pose, at + APART
    return None


def count(rows):
    """[(whether the head turned, {rule: [(too early, ms from the arrival or the sending to the end, or None)] * 10})] for each new name."""
    poses, looks, busy, begun, look, name, had = [], [], [], {}, None, None, None
    for at, topic, body in rows:
        if topic == ot.JOINTS:
            pose = dict(zip(body.get("name") or [], body.get("position") or []))
            if {"base_yaw", *sp.ARM} <= pose.keys():
                poses.append((at, pose))
        elif topic == ot.GAZE:
            thing = body.get("thing") or {}
            now = thing.get("look")
            if now is not None and now != look:
                looks.append((at, name != had, max(abs(thing.get("x") or 0), abs(thing.get("y") or 0)) / 2 > sp.SAME_PLACE))
                had, look = name, now
        elif topic == ot.MIND:
            said = body.get("attends") or {}
            name = said.get("step") if said.get("to") == "thing" else name
        elif topic == sp.ACT and body.get("kind") == "move":
            if body.get("status") == "started":
                begun.setdefault(body["id"], at)
            elif body.get("status") in ("done", "stopped", "failed"):
                busy.append((begun.pop(body["id"], at - (body.get("took_ms") or 0)), at))
    times, out = [at for at, _ in poses], []
    for (sent, new, off), after in zip(looks, [*(at for at, *_ in looks[1:]), float("inf")]):
        if not new or after - sent < 500:
            continue
        way = poses[max(bisect.bisect_right(times, sent) - 1, 0):bisect.bisect_right(times, min(sent + WITHIN, after))]
        if len(way) < 5 or sent - way[0][0] > sp.FRESH or times[-1] < sent + LONGEST:
            continue
        elsewhere = [at for at, pose in way if sp.moved(pose, way[-1][1]) > sp.SAME_PLACE]
        turned = sp.moved(way[0][1], way[-1][1]) > sp.SAME_PLACE
        arrived = next(at for at, _ in way if at > elsewhere[-1]) if turned else sent
        near = [one for one in busy if one[1] >= sent and one[0] <= sent + LONGEST]
        by = {}
        for rule in RULES:
            over = [ends(rule, sent, off, times, poses, near, APART * n / 10 + 1) for n in range(10)]
            by[rule] = [(turned and end is not None and end < arrived, None if end is None else end - arrived) for end in over]
        out.append((turned, by))
    return out


def show(every):
    turned, stood = ([by for did, by in every if did is so] for so in (True, False))
    share = lambda some, n: sorted(some)[min(len(some) * n // 10, len(some) - 1)] / 1000 if some else float("nan")  # noqa: E731
    print(f"{len(turned)} new names behind which the head turned, {len(stood)} behind which it didn't\n")
    print(f"| the wait ends by | too early | behind the arrival, the middle | nine in ten under | no turn: the middle | nine in ten under | not within {LONGEST // 1000} s | |\n|---|" + "---:|" * 6 + "---|")
    built = None
    for rule in RULES:
        its, still = [one for by in turned for one in by[rule]], [one for by in stood for one in by[rule]]
        early = sum(one[0] for one in its)
        late, waits = ([LONGEST if one[1] is None else one[1] for one in some if not one[0]] for some in (its, still))
        never = sum(one[1] is None for one in its + still)
        holds = len(turned) >= 10 and early * 10 <= len(its) and share(late, 5) <= 1 and (not waits or share(waits, 9) <= 2.5)
        built = built or (rule if holds else None)
        print(f"| {rule} | {100 * early / max(len(its), 1):.0f} of 100 | {share(late, 5):.2f} s | {share(late, 9):.2f} s | {share(waits, 5):.2f} s | {share(waits, 9):.2f} s | {100 * never / max(len(its + still), 1):.0f} of 100 | {'held' if holds else 'missed'} |")
    print("\n- " + ("too few to say" if len(turned) < 10 else f"**{built}** is built" if built else "**none holds**"))
    return built


def test():
    names = ["base_yaw", *sp.ARM]

    def day(late, takes, off=0.8, act=None, yaw=1.0):
        """Sent at 10 s to a thing off the middle; the arm begins `late` ms later and is under way for `takes` ms."""
        base = lambda at: yaw * min(max((at - 10_000 - late) / takes, 0), 1)  # noqa: E731
        rows = [(at, ot.JOINTS, {"name": names, "position": [base(at), 0.0, 0.0, 0.0, 0.0]}) for at in range(0, 40_000, 80)]
        rows += [(1, ot.MIND, {"attends": {"to": "thing", "step": "s-1"}}), (9_000, ot.MIND, {"attends": {"to": "thing", "step": "s-2"}}), (10_000, ot.GAZE, {"thing": {"look": 2, "x": off, "y": 0.0}})]
        if act:
            rows += [(act[0], sp.ACT, {"id": "a", "kind": "move", "status": "started"}), (act[1], sp.ACT, {"id": "a", "kind": "move", "status": "done"})]
        return count(sorted(rows, key=lambda row: row[0]))

    def early(day_, rule):
        (turned, by), = day_
        return turned, sum(one[0] for one in by[rule]), max(LONGEST if one[1] is None else one[1] for one in by[rule])
    # It begins late: two that stand are over before. A quick turn: all that wait until it has left are right.
    assert early(day(1_000, 800), RULES[0])[:2] == (True, 10)
    assert all(early(day(1_000, 800), rule)[1] == 0 and early(day(1_000, 800), rule)[2] < 1_000 for rule in RULES[1:])
    # A slow turn: two within it look alike, and only the body knows.
    assert early(day(300, 4_500), RULES[1])[1] == 10 and early(day(300, 4_500), RULES[3])[1] == 0
    # An act has the head for 3 s: the 2 s are over before it leaves.
    held = day(3_100, 800, act=(9_500, 13_000))
    assert early(held, RULES[1])[1] == 10 and early(held, RULES[3])[1] == 10 and early(held, RULES[2])[1] == 0 and early(held, RULES[4])[1] == 0
    # No turn: 2 s where the thing is off the middle, at once where it isn't.
    assert early(day(1, 800, yaw=0), RULES[3])[0] is False and 2_000 <= early(day(1, 800, yaw=0), RULES[3])[2] < 2_500 and early(day(1, 800, yaw=0, off=0.05), RULES[3])[2] < 400
    assert show(day(1_000, 800) * 12) == RULES[1] and show(day(300, 4_500) * 12) == RULES[3] and show(day(1_000, 800)) is None
    print("test: green")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser()
    ask.add_argument("--day", required=True)
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", required=True)
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    since, until = (datetime.datetime.combine(datetime.date.fromisoformat(args.day), datetime.time.fromisoformat(at), ot.ZONE).timestamp() * 1000 for at in (args.since, args.to))
    return show(count(sorted((one for name in args.files for one in ot.messages(name, (sp.ACT,)) if since <= one[0] <= until), key=lambda one: one[0]))) and None


if __name__ == "__main__":
    main()
