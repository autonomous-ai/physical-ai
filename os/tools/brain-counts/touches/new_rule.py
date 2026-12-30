"""The arm says a hand pushes it (`body/hand`). Would `pai-body` still say so by the rule of #13202 (`hand_on`, `judge_hand`)?

    python3 -B -I new_rule.py FILE... [--from HH:MM[:SS]] [--to HH:MM[:SS]] [--trace]
    python3 -B -I new_rule.py --test

FILE as for `nobody.py`, with `body/hand`, `body/joint_states`, `controls/touch_state`. No model is asked, nothing is started or written, no word is in it.

The rule: a joint is in a hand if, since it last made way toward its goal, it moved more than 6 counts against its motion, or moved while its goal stood
still. Replayed over each joint that can say "hand" (pitch, roll, base), from the measured and the asked position. For each push:
- **by the rule:** whether it says "hand" of any of the three in the 0.6 s up to the push. Behind it nothing can be said: today's build has let the joint go by then.
- **a hand on the pads** within 3 s of it: somebody was there, so the arm may well be right.
- **the hardest** a joint worked in that time: a load over its own bound (the pitch's is 0.24) stays a hand by another rule, which isn't replayed.

`--trace`: for each push without a hand on the pads that is still one by the rule, that joint in the 1.2 s before it, in counts from where it stood at the
first: `ms before: goal, position, load`, with `*` where the rule says "hand"; and how far the other two went in that time. So one sees whether it was turned
back while its goal turned, carried by another joint's move, or really pushed.

**What it can't see:** the record has 12 positions a second, the program 50. A short push back between two of them is missed, so "no" is a little too often said.

**Bars, set before any run (30 Dec 2026):** of the pushes with no hand on the pads, at most 1 in 10 still a hand by the rule or by a load over the bound; of those with
one, at least 8 in 10 still. Fewer than 10 of a kind: no verdict."""
import argparse, collections, math, os, sys  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import nobody  # noqa: E402

JOINTS = "body/joint_states"
nobody.WANTED += (JOINTS,)
SAY, COUNTS, SLACK, BEFORE_S, PADS_S, BOUND, ENOUGH, TRACE_S = ("head_pitch", "head_roll", "base_yaw"), 4096 / 360, 6, 0.6, 3.0, {"head_pitch": 0.24}, 10, 1.2
sign = lambda n: (n > 0) - (n < 0)  # noqa: E731


def judge(made_way, goal, at):
    """One step of `judge_hand`: (goal, position) when it last made way, and now. Whether it's in a hand, and the first of the two anew."""
    goal_was, was = made_way
    if abs(at - was) <= SLACK:
        hand = False
    else:
        way = sign(goal - was) or sign(goal - goal_was)
        hand = way == 0 or sign(at - was) != way
    return hand, (goal, at) if sign(at - was) == sign(goal - was) else made_way


def read(rows):
    ways, said, pushes, pads, pushed, seen = {}, collections.deque(), [], [], False, collections.Counter()
    for at, topic, body in rows:
        seen[topic] += 1
        if topic == JOINTS and body.get("commanded"):
            for n, name in enumerate(body["name"]):
                if name not in SAY:
                    continue
                goal, is_ = (round(math.degrees(body[key][n]) * COUNTS) for key in ("commanded", "position"))
                hand, ways[name] = judge(ways.get(name, (goal, is_)), goal, is_)
                said.append((at, name, hand, abs(body["effort"][n]) if body.get("effort") else 0.0, goal, is_))
            while said and at - said[0][0] > TRACE_S:
                said.popleft()
        elif topic == nobody.STATE:
            if any(source.get("source") == "head" and (source.get("contact_id") or source.get("active")) for source in body.get("sources") or []):
                pads.append(at)
        elif topic == nobody.HAND:
            if body["pushed"] and not pushed:
                near = [one for one in said if at - one[0] <= BEFORE_S]
                hard = max(((load, name) for _, name, _, load, *_ in near), default=(0.0, "?"))
                pushes.append({"at": at, "by": sorted({name for _, name, hand, *_ in near if hand}), "hard": hard, "s": None, "rows": list(said),
                               "over": any(load > BOUND.get(name, 9) for _, name, _, load, *_ in near)})
            elif not body["pushed"] and pushed and pushes:
                pushes[-1]["s"] = at - pushes[-1]["at"]
            pushed = body["pushed"]
    for push in pushes:
        push["pads"] = any(abs(at - push["at"]) <= PADS_S for at in pads)
    return pushes, seen


def show(pushes, seen):
    print("read: " + ", ".join(f"{topic} {seen[topic]}" for topic in (nobody.HAND, JOINTS, nobody.STATE)))
    print("| push | s | a hand on the pads | still one by the rule | worked hardest |\n|---|---:|---|---|---|")
    for push in pushes:
        print(f"| {nobody.clock(push['at'])} | {'?' if push['s'] is None else round(push['s'], 1)} | {'yes' if push['pads'] else 'no'} | "
              f"{', '.join(push['by']) or 'no'}{' (and over its bound)' if push['over'] else ''} | {push['hard'][1]} {push['hard'][0]:.2f} |")
    out = []
    for pads in (False, True):
        of = [push for push in pushes if push["pads"] is pads]
        still = sum(bool(push["by"]) or push["over"] for push in of)
        held = still <= 0.1 * len(of) if not pads else still >= 0.8 * len(of)
        out.append(None if len(of) < ENOUGH else held)
        print(f"\n{'with' if pads else 'without'} a hand on the pads: {len(of)}, {sum(push['s'] or 0 for push in of):.0f} s; still a hand: {still}; "
              + ("too few for a verdict" if out[-1] is None else "held" if held else "MISSED"))
    return out


def trace(pushes):
    for push in pushes:
        if push["pads"] or not push["by"]:
            continue
        print(f"\n{nobody.clock(push['at'])}")
        for name in SAY:
            rows = [row for row in push["rows"] if row[1] == name]
            if not rows:
                continue
            zero = rows[0][5]
            if name in push["by"]:
                print(f"  {name}: " + "  ".join(f"{1000 * (push['at'] - at):.0f}: {goal - zero:+d}, {is_ - zero:+d}, {load:.2f}{'*' if hand else ''}" for at, _, hand, load, goal, is_ in rows))
            else:
                went = [row[5] - zero for row in rows]
                print(f"  {name}: went {min(went):+d} to {max(went):+d}, asked {rows[0][4] - zero:+d} to {rows[-1][4] - zero:+d}")


def test():
    rad = lambda counts: math.radians(counts / COUNTS)  # noqa: E731
    def run(steps, pads=False):  # (goal, position) twelve times a second, and then the push.
        rows = [(n / 12, JOINTS, {"name": ["head_pitch"], "commanded": [rad(g)], "position": [rad(p)], "effort": [0.13]}) for n, (g, p) in enumerate(steps)]
        end = (len(steps) - 1) / 12
        rows += [(end, nobody.STATE, {"sources": [{"source": "head", "contact_id": 3}]})] if pads else []
        return read(rows + [(end, nobody.HAND, {"pushed": True}), (end + 2, nobody.HAND, {"pushed": False})])
    lags = [(2000 - 8 * n, 2000 - max(0, 8 * n - 48)) for n in range(20)]  # On its way, 48 behind.
    stuck = [(2000 - 8 * n, max(2000 - 8 * n, 1950)) for n in range(20)]  # Held still while its goal goes on.
    back = lags[:12] + [(2000 - 8 * n, 1960 + 5 * (n - 11)) for n in range(12, 20)]  # Pushed back against its way.
    taken = [(2000, 2000)] * 8 + [(2000, 2000 + 5 * n) for n in range(8)]  # Moved while its goal stood still.
    for steps, hand in ((lags, False), (stuck, False), (back, True), (taken, True)):
        pushes, seen = run(steps)
        assert [bool(push["by"]) for push in pushes] == [hand], (steps, pushes)
        assert not pushes[0]["pads"] and round(pushes[0]["s"]) == 2
    assert run(taken, True)[0][0]["pads"]
    trace(run(back)[0])
    many = [dict(run(steps)[0][0], pads=pads) for steps, pads in ((lags, False), (taken, True)) for _ in range(12)]
    assert show(many, collections.Counter()) == [True, True] and show(many[:3], collections.Counter()) == [None, None]
    print("ok")


if __name__ == "__main__":
    args = argparse.ArgumentParser()
    args.add_argument("files", nargs="*")
    args.add_argument("--from", dest="first")
    args.add_argument("--to", dest="last")
    args.add_argument("--test", action="store_true")
    args.add_argument("--trace", action="store_true")
    said = args.parse_args()
    if said.test:
        sys.exit(test())
    found = read(nobody.rows(said.files, said.first, said.last))
    show(*found)
    if said.trace:
        trace(found[0])
