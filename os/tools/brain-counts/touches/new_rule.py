"""The arm says a hand pushes it (`body/hand`). Would `pai-body` still say so by the rule of #13202 (`hand_on`, `judge_hand`)?

    python3 -B -I new_rule.py FILE... [--from HH:MM[:SS]] [--to HH:MM[:SS]] [--trace]
    python3 -B -I new_rule.py --test

FILE as for `nobody.py`, with `body/hand`, `body/joint_states`, `controls/touch_state`. No model is asked, nothing is started or written, no word is in it.

The rule: a joint is in a hand if, since it last made way toward its goal, it moved more than 6 counts against its motion, or moved while its goal stood
still. Replayed over each joint that can say "hand" (pitch, roll, base), from the measured and the asked position. For each push:
- **by the rule:** whether it says "hand" of any of the three in the 0.6 s up to the push. Behind it nothing can be said: today's build has let the joint go by then.
- **a hand on the pads** within 3 s of it: somebody was there, so the arm may well be right.
- **the hardest** a joint worked in that time.
- **by the slip** (`slips_on`, 30 Dec, evening): the joint had been told to stop, its goal came back by 10 counts or more to where it stood. Stays it in the 0.7 s
  behind that between there and the goal it gave up, 6 counts to spare, that's its own tension and no hand; the same if it's pulled back to where it stood.
  Else, or if its load is over its own bound (pitch 0.24, roll 0.15, base 0.22) still 0.4 to 0.7 s behind, it's a hand. With no such stop near the push the rule
  above speaks. *Until the evening of 30 Dec this script knew the pitch's bound alone, so its "still" was too low.*

`--trace`: for each push without a hand on the pads that is still one with the slip, that joint from 1.2 s before it to 1 s behind it, in counts from where it stood at the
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
SAY, COUNTS, SLACK, BEFORE_S, PADS_S, BOUND, ENOUGH, TRACE_S = ("head_pitch", "head_roll", "base_yaw"), 4096 / 360, 6, 0.6, 3.0, {"head_pitch": 0.24, "head_roll": 0.15, "base_yaw": 0.22}, 10, 1.2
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


def slipped(rows):
    """Of one joint around a push, (time, goal, position, load): None without a stop, else whether what came behind it is a hand."""
    for (_, goal, stood, _), (at, back, is_, _) in zip(rows, rows[1:]):
        if abs(goal - stood) >= 15 and abs(back - goal) >= 10 and min(abs(back - stood), abs(back - is_)) <= 10:
            behind = [row for row in rows if at <= row[0] <= at + 0.7]
            way = sign(goal - stood)
            between = all(-SLACK <= way * (row[2] - stood) <= abs(goal - stood) + SLACK for row in behind)
            return {"moved": not between, "loads": [row[3] for row in behind if row[0] >= at + 0.4]}
    return None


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
                if pushes and at - pushes[-1]["at"] <= 1.0:
                    pushes[-1]["then"].append((at, name, hand, abs(body["effort"][n]) if body.get("effort") else 0.0, goal, is_))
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
                pushes.append({"at": at, "by": sorted({name for _, name, hand, *_ in near if hand}), "hard": hard, "s": None, "rows": list(said), "then": [],
                               "over": any(load > BOUND.get(name, 9) for _, name, _, load, *_ in near)})
            elif not body["pushed"] and pushed and pushes:
                pushes[-1]["s"] = at - pushes[-1]["at"]
            pushed = body["pushed"]
    for push in pushes:
        stops = {name: slipped([(at, goal, is_, load) for at, one, _, load, goal, is_ in push["rows"] + push["then"] if one == name]) for name in SAY}
        stops = {name: stop for name, stop in stops.items() if stop}
        push["stops"] = sorted(stops)
        push["slip"] = sorted(name for name, stop in stops.items() if stop["moved"] or stop["loads"] and min(stop["loads"]) > BOUND[name]) if stops else push["by"]
        push["pads"] = any(abs(at - push["at"]) <= PADS_S for at in pads)
    return pushes, seen


def show(pushes, seen):
    print("read: " + ", ".join(f"{topic} {seen[topic]}" for topic in (nobody.HAND, JOINTS, nobody.STATE)))
    print("| push | s | a hand on the pads | still one by the rule | told to stop | still one with the slip | worked hardest |\n|---|---:|---|---|---|---|---|")
    for push in pushes:
        print(f"| {nobody.clock(push['at'])} | {'?' if push['s'] is None else round(push['s'], 1)} | {'yes' if push['pads'] else 'no'} | "
              f"{', '.join(push['by']) or 'no'}{' (and over its bound)' if push['over'] else ''} | {', '.join(push['stops']) or '–'} | {', '.join(push['slip']) or 'no'} | {push['hard'][1]} {push['hard'][0]:.2f} |")
    out = []
    for pads in (False, True):
        of = [push for push in pushes if push["pads"] is pads]
        still, first = sum(bool(push["slip"]) for push in of), sum(bool(push["by"]) or push["over"] for push in of)
        held = still <= 0.1 * len(of) if not pads else still >= 0.8 * len(of)
        out.append(None if len(of) < ENOUGH else held)
        print(f"\n{'with' if pads else 'without'} a hand on the pads: {len(of)}, {sum(push['s'] or 0 for push in of):.0f} s; still a hand by the rule of the afternoon, with every joint's bound: {first}; with the slip: {still}; "
              + ("too few for a verdict" if out[-1] is None else "held" if held else "MISSED"))
    return out


def trace(pushes):
    for push in pushes:
        if push["pads"] or not push["slip"]:
            continue
        print(f"\n{nobody.clock(push['at'])}")
        for name in SAY:
            rows = [row for row in push["rows"] + push["then"] if row[1] == name]
            if not rows:
                continue
            zero = rows[0][5]
            if name in push["slip"]:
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
    sticks = [(8 * n, 0) for n in range(8)]  # The roll: stuck, told to stop, and it slips; the same turned back; the same pressed on.
    for then, hand in (([(0, 11), (0, 33), (0, 30), (0, 15)], False), ([(0, -12), (0, -30), (0, -30)], True), ([(0, 40), (0, 90), (0, 90)], True)):
        rows = [(n / 12, JOINTS, {"name": ["head_roll"], "commanded": [rad(g)], "position": [rad(p)], "effort": [0.0]}) for n, (g, p) in enumerate(sticks + then)]
        found = read(sorted(rows + [(8.5 / 12, nobody.HAND, {"pushed": True}), (2.0, nobody.HAND, {"pushed": False})], key=lambda row: row[0]))[0][0]
        assert found["stops"] == ["head_roll"] and bool(found["slip"]) == hand, (then, found)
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
