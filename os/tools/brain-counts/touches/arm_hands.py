#!/usr/bin/env python3
"""The arm says a hand pushes it (`body/hand`). What was the arm doing by itself just then, and which joint was it?

    python3 -B -I arm_hands.py FILE... [--from HH:MM[:SS]] [--to HH:MM[:SS]]
    python3 -B -I arm_hands.py --test

FILE as for `nobody.py`, with `body/hand`, `body/joint_states`, `body/posture`. No model is asked, nothing is started or written, no word is in it.
For each push, from the moment it is first told:
- **the stand** (`body/posture`): folded, standing or between, how far up in percent, and how that had changed in the 6 s before. Up or down by 5 or more
  is "getting up" and "lying down": the lamp's own way, unless a hand did it (`by_hand`).
- **its own move:** what each joint was *asked* to do (`commanded`) in the second before. Asked to turn by a degree or more, it was moving itself.
- **the joint that worked hardest,** of the three that can say "hand" (pitch, roll, base; `pai-body`, `Glimpse::hand`), with how far it was behind where it was
  asked to be, in degrees. Until 30 Dec this was the one furthest behind of all five: mostly the elbow, which can't say it.
- how long the push lasted.
- **which joint the body took for held:** only the head's pitch and roll and the base can say "hand" (`pai-body`, `Glimpse::hand`). Such a joint is told
  to stop pushing, so what is asked of it jumps to where it is, or stops there. A second table has the three from 0.6 s before each push to 0.4 s
  behind it: how far behind, how hard it worked, and where asked and measured met.
- **what it cost:** how long it was told of, and the acts that ended with why `hand` (`act/progress`), each once.
- **by chance:** how much of all the time some joint was asked to turn like that. Pushes that fall into its moves only as often as that say nothing.
It doesn't know whether a hand was there, and a real one comes in the middle of a move as well: that is for whoever knows the room.

**Bar, set before any run (30 Dec 2026),** for hours with nobody there: of the pushes, 5 of 7 in a move of its own, with the gap in a joint that this
move was turning, and it's the arm taking itself for a hand. 2 or fewer, and the cause is another."""
import argparse, collections, json, math, os, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import nobody  # noqa: E402

JOINTS, POSTURE, PROGRESS = "body/joint_states", "body/posture", "act/progress"
nobody.WANTED += (JOINTS, POSTURE, PROGRESS)
ASKED_DEG, SHARE, STAND_S, MOVE_S = 1.0, 5, 6.0, 1.0
ENDED = ("stopped", "failed")  # `ActStatus`: what never began is `stopped` too.
MAY_SAY_HAND, BEFORE_S, BEHIND_S = ("head_pitch", "head_roll", "base_yaw"), 0.6, 0.4


class Arm:
    def __init__(self):
        self.joints, self.stands, self.pushed, self.pushes, self.topics = collections.deque(), collections.deque(), False, [], collections.Counter()
        self.first = self.last = None
        self.looked = self.moved = 0
        self.lost = {}  # An act that ended for a hand: when, by its id, once.

    def take(self, at, topic, body):
        self.topics[topic] += 1
        self.first, self.last = at if self.first is None else self.first, at
        if topic == JOINTS:
            self.joints.append((at, body))
            if self.pushes and at - self.pushes[-1]["at"] <= BEHIND_S:
                self.pushes[-1]["rows"].append((at, body))
            while at - self.joints[0][0] > MOVE_S + 0.5:
                self.joints.popleft()
            if self.topics[topic] % 5 == 0 and body.get("commanded"):
                rows = [one["commanded"] for when, one in self.joints if at - when <= MOVE_S and one.get("commanded")]
                self.looked += 1
                self.moved += any(math.degrees(max(of) - min(of)) >= ASKED_DEG for of in zip(*rows))
        elif topic == POSTURE:
            self.stands.append((at, body))
            while at - self.stands[0][0] > STAND_S:
                self.stands.popleft()
        elif topic == PROGRESS:
            if body.get("why") == "hand" and body.get("status") in ENDED:
                self.lost.setdefault(body.get("id"), at)
        elif topic == nobody.HAND:
            if body["pushed"] and not self.pushed:
                self.pushes.append(self.push(at))
            elif not body["pushed"] and self.pushed and self.pushes:
                self.pushes[-1]["s"] = at - self.pushes[-1]["at"]
            self.pushed = body["pushed"]

    def push(self, at):
        out = {"rows": [(when, body) for when, body in self.joints if at - when <= BEFORE_S], "at": at, "s": None, "stand": "not known", "way": "not known", "asked": {}, "joint": None}
        if self.stands:
            first, now = self.stands[0][1], self.stands[-1][1]
            rose = max((now["share"] - one["share"] for _, one in self.stands), key=abs)
            out["stand"] = f"{now['stand']}, {now['share']}%" + (", by a hand" if now.get("by_hand") else "")
            out["way"] = "getting up" if rose >= SHARE else "lying down" if rose <= -SHARE else f"was {first['stand']}" if first["stand"] != now["stand"] else "as it was"
        rows = [body for when, body in self.joints if at - when <= MOVE_S and body.get("commanded")]
        if rows:
            now = rows[-1]
            for n, name in enumerate(now["name"]):
                asked = [math.degrees(row["commanded"][n]) for row in rows]
                if max(asked) - min(asked) >= ASKED_DEG:
                    out["asked"][name] = asked[-1] - asked[0]
            hard = {n: max((abs(row["effort"][n]) for row in rows if row.get("effort")), default=0.0) for n, name in enumerate(now["name"]) if name in MAY_SAY_HAND}
            if hard:
                most = max(hard, key=hard.get)
                out["joint"] = (now["name"][most], max((math.degrees(row["position"][most] - row["commanded"][most]) for row in rows), key=abs), hard[most])
        return out


def own(push):
    return bool(push["joint"]) and push["joint"][0] in push["asked"]


def three(push):
    """For each joint that may say "hand": the most it was behind and the hardest it worked before the push, and by how much the gap closed at once as it came."""
    out = {}
    for name in MAY_SAY_HAND:
        rows = [(at - push["at"], math.degrees(body["position"][n] - body["commanded"][n]), body["effort"][n] if body.get("effort") else 0.0, math.degrees(body["commanded"][n]))
                for at, body in push["rows"] if body.get("commanded") and name in body["name"] for n in [body["name"].index(name)]]
        before, behind = [row for row in rows if row[0] <= 0.02], [row for row in rows if row[0] > 0.02]
        if before and behind:
            speed = (before[-1][3] - before[0][3]) / max(before[-1][0] - before[0][0], 0.05)
            after = (behind[-1][3] - behind[0][3]) / max(behind[-1][0] - behind[0][0], 0.05)
            out[name] = {"behind": max((row[1] for row in before), key=abs), "hard": max(row[2] for row in before), "gap": (before[-1][1], behind[-1][1]), "asked": (speed, after)}
    return out


def gave(push):
    """The joint the body most likely took for held: of the three, the one whose gap closed most as the push came."""
    closed = {name: abs(of["gap"][0]) - abs(of["gap"][1]) for name, of in three(push).items()}
    best = max(closed, key=closed.get, default=None)
    return best if best and closed[best] >= 1.0 else "not shown"


def show(arm):
    print(f"{nobody.clock(arm.first)} to {nobody.clock(arm.last)}, {(arm.last - arm.first) / 60:.1f} min; rows: " + ", ".join(f"{t} {arm.topics[t]}" for t in (nobody.HAND, JOINTS, POSTURE)))
    print("| push | lasted | the stand | in the 6 s before | asked to turn by itself, degrees in the last second | of pitch, roll, base the one that worked hardest, and how far behind | how hard | in its own move |\n|---|---:|---|---|---|---|---:|---|")
    for one in arm.pushes:
        joint, gap, hard = one["joint"] or ("not known", 0, None)
        asked = ", ".join(f"{name} {deg:+.1f}" for name, deg in one["asked"].items()) or "none"
        print(f"| {nobody.clock(one['at'])} | {'–' if one['s'] is None else format(one['s'], '.1f') + ' s'} | {one['stand']} | {one['way']} | {asked} | {joint} {gap:+.1f} | {'–' if hard is None else format(hard, '.2f')} | {'yes' if own(one) else 'no'} |")
    print("\n| push | joint | most behind before, degrees | how hard | gap at the push, and 0.4 s later | asked to turn, degrees a second: before, behind |\n|---|---|---:|---:|---|---|")
    for one in arm.pushes:
        for name, of in three(one).items():
            print(f"| {nobody.clock(one['at'])} | {name} | {of['behind']:+.1f} | {of['hard']:.2f} | {of['gap'][0]:+.1f}, {of['gap'][1]:+.1f} | {of['asked'][0]:+.1f}, {of['asked'][1]:+.1f} |")
    n, mine = len(arm.pushes), sum(map(own, arm.pushes))
    print(f"\n{n} pushes, {mine} in a joint that its own move was turning; " + ", ".join(f"{way} {k}" for way, k in collections.Counter(p["way"] for p in arm.pushes).most_common()))
    longest = max((p["s"] or 0 for p in arm.pushes), default=0)
    print(f"what it cost: {sum(p['s'] or 0 for p in arm.pushes):.0f} s of \"a hand\", the longest {longest:.1f} s; acts that ended for a hand {len(arm.lost)}, at most {max(collections.Counter(int(at // 60) for at in arm.lost.values()).values(), default=0)} in one minute")
    print("which joint worked hardest: " + ", ".join(f"{name} {k}" for name, k in collections.Counter((p["joint"] or ("not known",))[0] for p in arm.pushes).most_common()) + "; which gave way, its gap closed as the push came: " + (", ".join(f"{name} {k}" for name, k in collections.Counter(gave(p) for p in arm.pushes).most_common()) or "none"))
    if arm.looked:
        print(f"by chance: some joint was asked to turn in {100 * arm.moved / arm.looked:.0f} of 100 of the time")
    return 0


def read(files, first=None, last=None):
    arm = Arm()
    for at, topic, body in nobody.rows(files, first, last):
        if topic is not None and isinstance(body, dict):
            arm.take(at, topic, body)
    return arm


def test():
    base, rows = 1_798_474_000.0, []
    say = lambda s, topic, body: rows.append((base + s, topic, body))  # noqa: E731
    say(-1, nobody.STATE, {"session_id": "s", "enabled": True, "sources": []})
    for n in range(300):
        s = n / 10
        up = min(max(s - 5, 0), 5) * 10  # It gets up from second 5 to 10: the pitch is asked to turn, and stays behind from 8 on. The elbow is behind much further, and it can't say "hand".
        asked, is_at = up / 2, up / 2 if s < 8 else min(up / 2, 15)
        pushed = 8.5 <= s < 9 or 20 <= s < 21
        roll = 6.0 if 19.5 <= s < 21 else 0.0  # A hand at rest: a joint nobody had asked.
        say(s, JOINTS, {"name": ["elbow", "head_pitch", "head_roll"], "position": [0.5, math.radians(is_at if s < 10 else 25), math.radians(roll)], "velocity": [0, 0, 0], "effort": [0.9, 0.6 if s < 10 else 0.1, 0.2],
                        "commanded": [0.0, math.radians(asked), math.radians(roll) if pushed and s >= 20.1 else 0.0]})  # It gives way.
        say(s, POSTURE, {"stand": "standing" if s > 10 else "folded", "share": round(up), "moving": 5 < s < 10, "by_hand": False})
        if n in (201, 203, 205):
            say(s, PROGRESS, {"id": f"a{n // 204}", "status": "stopped", "why": "hand"})
        say(s + 0.01, nobody.HAND, {"pushed": pushed, "since_us": 1 if pushed else 0})
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as out:
            for at, topic, body in sorted(rows, key=lambda r: r[0]):
                print(json.dumps({"t": topic, "at": round(at * 1000), "b": body}), file=out)
        arm = read([folder])
    first, second = arm.pushes
    assert (own(first), first["way"], first["joint"][0], round(first["s"], 1)) == (True, "getting up", "head_pitch", 0.5), first
    assert (own(second), second["way"], second["joint"][0], second["asked"]) == (False, "as it was", "head_roll", {}), second
    of = three(second)["head_roll"]
    assert (round(of["behind"]), of["hard"], [round(gap) for gap in of["gap"]]) == (6, 0.2, [6, 0]), of
    assert len(arm.lost) == 2 and gave(second) == "head_roll" and gave(first) == "not shown", (arm.lost, gave(first), gave(second))
    show(arm)
    print("ok")
    return 0


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("files", nargs="*")
    args.add_argument("--from", dest="first")
    args.add_argument("--to", dest="last")
    args.add_argument("--test", action="store_true")
    args = args.parse_args()
    if args.test:
        return test()
    arm = read(args.files, args.first, args.last)
    if arm.first is None:
        sys.exit("nothing of it in these files at that time")
    return show(arm)


if __name__ == "__main__":
    sys.exit(main())
