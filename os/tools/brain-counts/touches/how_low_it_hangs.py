"""The head hangs a little below where it was asked to be, by its own weight. How far, in ordinary hours, and how near is that to being "a hand"?

    python3 -B -I how_low_it_hangs.py FILE... [--from HH:MM[:SS]] [--to HH:MM[:SS]]
    python3 -B -I how_low_it_hangs.py --test

FILE as for `nobody.py`, with `body/joint_states`, `body/posture`, `body/hand`. No model is asked, nothing is started or written, no word is in it.
Looked at is the head's pitch while nothing asks it to move: what it was asked to be stayed within 0.3 degrees for a second. While `body/hand` is told, and
for a second behind it, it isn't looked at: the joint gives way then and lies where it is. Each such stretch counts by its seconds.
- **How far it hangs,** in counts of the motor (4,096 a turn), beside `pai-body`'s 50 (`WAKE_SETTLE`), over which a load is a hand's and no weight's.
- **How often it stands off its goal,** 20 counts and more, for 10 s and longer, the goal not moving: each such stretch, and whether it was told as a hand. That
  is the before and after for a mend of the false hand: one that only stops *telling* it moves them from "told" to "told by nobody" (#13202, 30 Dec). Folded
  isn't counted.
- **By where the head was asked to be,** in steps of ten degrees: if the weight does it, the same angle hangs equally low each time.
- **Load for each count:** a motor that only pushes harder the further it's behind has one and the same number everywhere.

**Bar, set before any run (30 Dec 2026):** of the seconds in which it stands still and isn't folded, 1 in 20 or more hang 40 counts or lower: then the 50 lies in the
middle of its ordinary hanging, and the false hand is no accident. Fewer than 1 in 100: something else holds the head at those times. Between: not said."""
import argparse, collections, json, math, os, statistics, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import nobody  # noqa: E402

JOINTS, POSTURE, PITCH = "body/joint_states", "body/posture", "head_pitch"
nobody.WANTED += (JOINTS, POSTURE)
COUNTS, STILL_DEG, STILL_S, LIMIT, NEAR, OFF, LONG_S = 4096 / 360, 0.3, 1.0, 50, 40, 20, 10.0


class Head:
    def __init__(self):
        self.asked, self.stand, self.pushed, self.free = collections.deque(), "not known", False, 0.0
        self.last = self.first = None
        self.still, self.topics = [], collections.Counter()
        self.stood, self.stands_off = [], None  # Stretches in which it stands off its goal: [from, to, seconds told as a hand, stand].

    def take(self, at, topic, body):
        self.topics[topic] += 1
        self.first = at if self.first is None else self.first
        if topic == POSTURE:
            self.stand = body.get("stand") or "not known"
        elif topic == nobody.HAND:
            if self.pushed or body.get("pushed"):
                self.free = at + STILL_S
            self.pushed = bool(body.get("pushed"))
        elif topic == JOINTS and body.get("commanded") and body.get("effort") and PITCH in body["name"]:
            n = body["name"].index(PITCH)
            asked = math.degrees(body["commanded"][n])
            self.asked.append((at, asked))
            self.off(at, (math.degrees(body["position"][n]) - asked) * COUNTS)
            while at - self.asked[0][0] > STILL_S:
                self.asked.popleft()
            whole = at - self.asked[0][0] >= STILL_S * 0.8
            steady = max(a for _, a in self.asked) - min(a for _, a in self.asked) <= STILL_DEG
            if whole and steady and at >= self.free and self.last is not None and at - self.last <= 0.5:
                behind = (math.degrees(body["position"][n]) - asked) * COUNTS
                self.still.append((at - self.last, self.stand, asked, behind, abs(body["effort"][n]) * 1000))
            self.last = at


    def off(self, at, behind):
        """Off its goal by OFF counts or more, the goal not moving: one stretch, whatever `body/hand` says."""
        now, step = self.stands_off, at - (self.last or at)
        goal_stands = len(self.asked) > 1 and abs(self.asked[-1][1] - self.asked[-2][1]) <= STILL_DEG and step <= 0.5
        stays = abs(behind) >= OFF and goal_stands
        if stays and now:
            now[1], now[2] = at, now[2] + (step if self.pushed else 0)
        elif stays:
            self.stands_off = [at, at, 0.0, self.stand]
        elif now and not (goal_stands and at - now[1] <= 0.5):  # A read or two of 19 counts end nothing.
            self.over()

    def over(self):
        if self.stands_off and self.stands_off[1] - self.stands_off[0] >= LONG_S and self.stands_off[3] != "folded":
            self.stood.append(self.stands_off)
        self.stands_off = None


def share(rows, low):
    whole = sum(r[0] for r in rows)
    return sum(r[0] for r in rows if abs(r[3]) >= low) / whole if whole else 0.0


def show(head):
    if head.first is None or not head.still:
        print("no second in which the head stood still with nobody at it")
        return None
    print(f"{nobody.clock(head.first)} to {nobody.clock(head.last)}; rows: " + ", ".join(f"{t} {head.topics[t]}" for t in (JOINTS, POSTURE, nobody.HAND)))
    print("\n| the lamp | still, min | behind in the middle, counts | nine in ten | 20 and more | 30 and more | 40 and more | 50 and more, and no hand told |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    stands = collections.defaultdict(list)
    for row in head.still:
        stands[row[1]].append(row)
    for stand, rows in sorted(stands.items(), key=lambda kv: -sum(r[0] for r in kv[1])):
        by = sorted(abs(r[3]) for r in rows)
        print(f"| {stand} | {sum(r[0] for r in rows) / 60:.1f} | {statistics.median(by):.0f} | {by[int(0.9 * (len(by) - 1))]:.0f} | " + " | ".join(f"{100 * share(rows, low):.1f} %" for low in (20, 30, NEAR, LIMIT)) + " |")
    up = [r for r in head.still if r[1] not in ("folded", "not known")]
    if not up:
        print("\nit was folded all the time")
        return None
    print("\n| up, the pitch asked to be at | still, min | behind, middle | one in ten under, over | load, middle |\n|---|---:|---:|---|---:|")
    angles = collections.defaultdict(list)
    for row in up:
        angles[math.floor(row[2] / 10) * 10].append(row)
    for angle, rows in sorted(angles.items()):
        if sum(r[0] for r in rows) < 5:
            continue
        by = sorted(r[3] for r in rows)
        print(f"| {angle} to {angle + 10} degrees | {sum(r[0] for r in rows) / 60:.1f} | {statistics.median(by):+.0f} | {by[len(by) // 10]:+.0f}, {by[-1 - len(by) // 10]:+.0f} | {statistics.median(r[4] for r in rows):.0f} |")
    each = [r[4] / abs(r[3]) for r in up if abs(r[3]) >= 15]
    if each:
        each.sort()
        print(f"\nload for each count behind, from 15 on: {statistics.median(each):.1f} in the middle, eight in ten between {each[len(each) // 10]:.1f} and {each[-1 - len(each) // 10]:.1f}")
    head.over()
    print(f"\nit stood {OFF} counts and more off a goal that didn't move, for {LONG_S:.0f} s and longer: {len(head.stood)} times, {sum(b - a for a, b, *_ in head.stood):.0f} s; "
          f"told as a hand most of that time {sum(t > (b - a) / 2 for a, b, t, _ in head.stood)}, told by nobody {sum(t <= (b - a) / 2 for a, b, t, _ in head.stood)}")
    for a, b, told, stand in head.stood[:30]:
        print(f"    {nobody.clock(a)} {b - a:.1f} s, a hand told for {told:.1f} s, {stand}")
    near = share(up, NEAR)
    said = "the limit lies in its ordinary hanging" if near >= 0.05 else "something else holds it at those times" if near < 0.01 else "not said"
    print(f"\nup and still {sum(r[0] for r in up) / 60:.1f} min, 40 counts or lower {100 * near:.1f} of 100 of it: {said}")
    return near


def read(files, first=None, last=None):
    head = Head()
    for at, topic, body in nobody.rows(files, first, last):
        if topic is not None and isinstance(body, dict):
            head.take(at, topic, body)
    return head


def test():
    base, rows = 1_798_474_000.0, []
    say = lambda s, topic, body: rows.append((base + s, topic, body))  # noqa: E731
    say(-1, nobody.STATE, {"session_id": "s", "enabled": True, "sources": []})
    for n in range(2400):
        s = n / 12
        # Folded, then up: 45 counts low at -15 degrees, 10 low at +5; a move from 100 to 104 s; a hand from 150 to 160 s, in which it lies where it is.
        asked = -15.0 if s < 100 else -15 + min((s - 100) * 5, 20)
        low = 0 if s < 40 or 150 <= s < 160 else 45 if s < 100 else 10
        say(s, POSTURE, {"stand": "folded" if s < 40 else "standing", "share": 0 if s < 40 else 100})
        say(s + 0.01, nobody.HAND, {"pushed": 150 <= s < 160, "since_us": 0})
        say(s + 0.02, JOINTS, {"name": ["elbow", PITCH], "position": [0.0, math.radians(asked + low / COUNTS)], "velocity": [0, 0], "effort": [0.9, low * 4.5 / 1000], "commanded": [0.5, math.radians(asked)]})
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as out:
            for at, topic, body in sorted(rows, key=lambda r: r[0]):
                print(json.dumps({"t": topic, "at": round(at * 1000), "b": body}), file=out)
        head = read([folder])
        near = show(head)
        assert show(read([folder], "23:06:41", "23:07:10")) is None, "folded"
    assert [(round(b - a), round(told)) for a, b, told, _ in head.stood] == [(60, 0)], head.stood  # 45 low from 40 to 100 s; 10 low is no such stretch.
    told = [(at, topic, {"pushed": base + 60 <= at < base + 100, "since_us": 0} if topic == nobody.HAND else body) for at, topic, body in rows]
    again = Head()
    for at, topic, body in sorted(told, key=lambda r: r[0]):
        if topic != nobody.STATE:
            again.take(at, topic, body)
    again.over()
    assert [(round(b - a), round(t)) for a, b, t, _ in again.stood] == [(60, 40)], again.stood
    up = [r for r in head.still if r[1] == "standing"]
    assert abs(sum(r[0] for r in up if abs(r[3]) > 40) - 60) < 1.5 and abs(sum(r[0] for r in up) - 60 - 84) < 3, "not while it moves, nor while a hand is told"
    assert 0.35 < near < 0.47 and not any(abs(r[3]) < 5 for r in up)
    assert {round(r[2]) for r in up} == {-15, 5}
    print("ok")
    return 0


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("files", nargs="*")
    args.add_argument("--from", dest="first")
    args.add_argument("--to", dest="last")
    args.add_argument("--test", action="store_true")
    args = args.parse_args()
    if args.test:
        sys.exit(test())
    show(read(args.files, args.first, args.last))
