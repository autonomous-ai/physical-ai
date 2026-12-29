#!/usr/bin/env python3
"""The thinking names a thing, and its next thought is to begin once its head has gone there and stands. By what can it tell? Each rule is played over the ways
the arm really took. No model, no picture, no word, no name of a thing.

    what_ends_the_wait.py --day YYYY-MM-DD --from HH:MM --to HH:MM FILE...      with body/gaze_command, body/joint_states, thought/step, mind/state, act/progress
    what_ends_the_wait.py --test

Light's `seen_what_it_attends.py` (print 3351) turned down what goes by pictures alone: two within a slow turn look alike, and the wait was over on the way in 20 to 51 of 100. Its third rule,
"left, and not turning", was never over on the way. This plays that one as `turning.rs` has it, and asks what the other can't say: what an act does that has the head first, and what the wait costs where no turn comes.

- *the body stands*: a picture shows that the arm has left its old place, or the thing lay in the middle, or 2 s are over (`head_settle::SETTLE_AT_MOST_US`); and the newest picture is from after
  the body said that the camera's aim doesn't turn (`head_settle::head_by`, `movement_only`)
- *an act first*: the same, and the 2 s run only while no act or move has the head. The program knows its own acts alone; here it is any

A picture each 0.33 s, begun at ten moments; the times of the real ones aren't in it. Asked every 50 ms, between two pictures too, as the program does (Arena). Where the wait ends: *there* · *the old place* · *on its way* · *moved on later*, as the head
had stopped and went on for something else, which is no rule's fault (Light) · *never* within 15 s. **Bar, set before the run, for a new name, over ten and more:** the old place and on its way together at most 10 of 100 · where it ends *there*, within 1 s of the
arrival in the middle · where no turn comes nine in ten within 2.5 s · **never in at most 1 of 100:** the lamp breathes, and if that is a turn to the body, it would wait for good. The first that holds all is built.
"""
import argparse, bisect, datetime, math, pathlib, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import same_place_alone as sp  # noqa: E402

ot, WITHIN, LONGEST, APART, LIMIT, STILL, TICK = sp.ot, 5_000, 15_000, 333, 2_000, 25 * math.tau / 4096, 50
RULES = ("the body stands", "the body stands, an act first")
WHERE = ("there", "the old place", "on its way", "moved on later", "never")


def turns(before, now):
    """Whether the camera's aim turned between two readings (ms, pose), as fast as `head_settle` calls moving."""
    seconds = max(now[0] - before[0], 1) / 1000
    aim = lambda pose: (pose["base_yaw"], pose["head_roll"], pose["head_pitch"] + pose["shoulder"] - pose["elbow"])  # noqa: E731
    return any(abs(a - b) / seconds > STILL for a, b in zip(aim(before[1]), aim(now[1])))


def ends(rule, sent, off, times, poses, busy, begun):
    """(when the wait ends, when its newest picture was taken), in ms, or None within LONGEST."""
    n_at = lambda at: max(bisect.bisect_right(times, at) - 1, 0)  # noqa: E731
    first, since, still, left, at = poses[n_at(sent)][1], sent, None, not off, sent
    while at <= sent + LONGEST:
        n = n_at(at)
        if n and turns(poses[n - 1], poses[n]):
            still = None
        elif still is None:
            still = times[n]
        if rule == RULES[1] and any(a <= at <= b for a, b in busy):
            since = at
        taken = sent + begun + (at - sent - begun) // APART * APART
        if taken > sent:
            left = left or sp.moved(first, poses[n_at(taken)][1]) > sp.SAME_PLACE
            if (left or at - since >= LIMIT) and still is not None and taken >= still:
                return at, taken
        at += TICK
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
        pose = lambda at: poses[max(bisect.bisect_right(times, at) - 1, 0)][1]  # noqa: E731
        by = {}
        for rule in RULES:
            by[rule] = []
            for n in range(10):
                end = ends(rule, sent, off, times, poses, near, APART * n // 10 + 1)
                if end is None:
                    where = "never"
                elif not turned or end[1] >= arrived:
                    where = "there"
                elif sp.moved(way[0][1], pose(end[1])) <= sp.SAME_PLACE:
                    where = "the old place"
                else:
                    n_ = bisect.bisect_right(times, end[1]) - 1
                    where = "on its way" if turns(poses[n_ - 1], poses[n_]) else "moved on later"
                by[rule].append((where, None if end is None else end[0] - arrived))
        out.append((turned, by))
    return out


def show(every):
    turned, stood = ([by for did, by in every if did is so] for so in (True, False))
    share = lambda some, n: sorted(some)[min(len(some) * n // 10, len(some) - 1)] / 1000 if some else 0.0  # noqa: E731
    print(f"{len(turned)} new names behind which the head turned, {len(stood)} behind which it didn't\n")
    print("| the wait ends, of 100 | " + " | ".join(WHERE) + " | behind the arrival, the middle | nine in ten under | no turn: the middle | nine in ten under | never | |\n|---|" + "---:|" * 10 + "---|")
    built = None
    for rule in RULES:
        its, still = [one for by in turned for one in by[rule]], [one for by in stood for one in by[rule]]
        of = {where: sum(one[0] == where for one in its) for where in WHERE}
        late, waits = [one[1] for one in its if one[0] == "there"], [LONGEST if one[1] is None else one[1] for one in still]
        never = sum(one[0] == "never" for one in still)
        holds = len(turned) >= 10 and 10 * (of["the old place"] + of["on its way"]) <= len(its) and share(late, 5) <= 1 and share(waits, 9) <= 2.5 and 100 * (of["never"] + never) <= len(its + still)
        built = built or (rule if holds else None)
        print(f"| {rule} | " + " | ".join(f"{100 * of[where] / max(len(its), 1):.0f}" for where in WHERE) + f" | {share(late, 5):.2f} s | {share(late, 9):.2f} s | {share(waits, 5):.2f} s | {share(waits, 9):.2f} s | {100 * never / max(len(still), 1):.0f} | {'too few' if len(turned) < 10 else 'held' if holds else '**missed**'} |")
    print("\n- " + ("too few to say" if len(turned) < 10 else f"**{built}** is built" if built else "**none holds**"))
    return built


def test():
    names = ["base_yaw", *sp.ARM]

    def day(late, takes, off=0.8, act=None, yaw=1.0, breath=0.0):
        """Sent at 10 s to a thing off the middle; the arm begins `late` ms later and is under way for `takes` ms."""
        base = lambda at: yaw * min(max((at - 10_000 - late) / takes, 0), 1)  # noqa: E731
        rows = [(at, ot.JOINTS, {"name": names, "position": [base(at), 0.0, 0.0, 0.0, breath * (at / 1000)]}) for at in range(0, 40_000, 80)]
        rows += [(1, ot.MIND, {"attends": {"to": "thing", "step": "s-1"}}), (9_000, ot.MIND, {"attends": {"to": "thing", "step": "s-2"}}), (10_000, ot.GAZE, {"thing": {"look": 2, "x": off, "y": 0.0}})]
        if act:
            rows += [(act[0], sp.ACT, {"id": "a", "kind": "move", "status": "started"}), (act[1], sp.ACT, {"id": "a", "kind": "move", "status": "done"})]
        return count(sorted(rows, key=lambda row: row[0]))

    def of(day_, rule):
        (turned, by), = day_
        return turned, {one[0] for one in by[rule]}, max(LONGEST if one[1] is None else one[1] for one in by[rule])
    # Quick, slow, and beginning just before the 2 s are over (Arena): it ends there each time.
    for late, takes in ((1_000, 800), (300, 4_000), (1_800, 1_000)):
        assert all(of(day(late, takes), rule)[1] == {"there"} and of(day(late, takes), rule)[2] < 1_000 for rule in RULES), (late, takes)
    # An act has the head for 3 s: the 2 s are over before it leaves.
    held = day(3_100, 800, act=(9_500, 13_000))
    assert of(held, RULES[0])[1] == {"the old place"} and of(held, RULES[1])[1] == {"there"}
    # No turn: 2 s where the thing is off the middle, at once where it isn't.
    assert of(day(1, 800, yaw=0), RULES[0])[0] is False and 2_000 <= of(day(1, 800, yaw=0), RULES[0])[2] < 2_500 and of(day(1, 800, yaw=0, off=0.05), RULES[0])[2] < 700
    # An aim that never stands: never.
    assert of(day(1, 800, yaw=0, breath=0.2), RULES[0])[1:] == ({"never"}, LONGEST)
    assert show(day(1_000, 800) * 12) == RULES[0] and show(held * 12) == RULES[1] and show(day(1_000, 800)) is None and show(day(1, 800, breath=0.2) * 12) is None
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
