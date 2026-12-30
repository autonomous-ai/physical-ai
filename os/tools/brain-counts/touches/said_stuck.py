"""`pai-body` says of itself "J met resistance and stopped pushing, and has not moved since". Was that joint asked to be anywhere else just then?

    python3 -B -I said_stuck.py FILE... [--from HH:MM[:SS]] [--to HH:MM[:SS]]
    python3 -B -I said_stuck.py --test

FILE as for `nobody.py`, with `diagnostics` and `body/joint_states`. No model is asked, nothing is started or written, no word of a person is in it.

A stretch is one joint said so without a break of more than 5 s. For each: when, how long, and how far the joint stood from its goal in motor counts, most and at the
end; and how far its goal and it itself went in the 10 s behind it. **What it can't see:** where the pose *wants* the joint isn't on the bus, only the goal, and that
waits where the joint stopped for two seconds and more. So a small distance is "not asked elsewhere, or waiting to be", and only a large one is sure.

**Replayed, by the goal:** for how long each would still have been said, had it ended the first time that the joint was
- **near:** within 15 counts of its goal (`a7a5735c8b`, that goes by where the pose wants it), or
- **at rest:** near, or the head's pitch under a goal it was lifted to, by no more than the 50 counts that `pai-body` gives its weight (`held_by_weight`, `WAKE_SETTLE`).
For two seconds behind the stop the goal waits where the joint is, and says nothing of where it's wanted: looked at only from 2.5 s on, so neither can be
shorter than that here. A hold that is made longer, or a stop kept as "how far it goes", keeps the goal there too: "near" can end one here that the program would go on saying.

**Bar for the build with `wanted` in it, set before any run (30 Dec 2026):** no stretch over 5 s in which the joint stood within 15 counts of its goal all the time."""
import argparse, collections, math, os, re, sys  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import nobody  # noqa: E402

SAID, JOINTS, COUNTS, BREAK_S, AFTER_S, NEAR, LONG_S, WEIGHT, HOLD_S = "diagnostics", "body/joint_states", 4096 / 360, 5.0, 10.0, 15, 5.0, 50, 2.5
nobody.WANTED += (SAID, JOINTS)
STUCK = re.compile(r"^(\w+) met resistance and stopped pushing, and has not moved since")


def read(rows):
    stretches, now, been, seen = [], None, collections.deque(), collections.Counter()
    for at, topic, body in rows:
        if topic not in (SAID, JOINTS):
            continue
        if topic == JOINTS:
            if not body.get("commanded"):
                continue
            seen[topic] += 1
            been.append((at, {n: (math.degrees(g) * COUNTS, math.degrees(p) * COUNTS) for n, g, p in zip(body["name"], body["commanded"], body["position"])}))
            continue
        if body.get("name") != "body":
            continue
        seen[topic] += 1
        found = STUCK.search(body.get("message") or "")
        if found and now and now[0] == found[1] and at - now[2] <= BREAK_S:
            now[2] = at
        elif found:
            now = [found[1], at, at]
            stretches.append(now)
        elif now:
            now = None
    out = []
    for joint, first, last in stretches:
        here = [(t, *j[joint]) for t, j in been if first <= t <= last + 1 and joint in j]
        after = [(t, *j[joint]) for t, j in been if last < t <= last + AFTER_S and joint in j]
        off = [abs(g - p) for _, g, p in here]
        went = lambda n: max((abs(one[n] - here[-1][n]) for one in after), default=0) if here else 0
        near = lambda g, p: abs(g - p) <= NEAR
        rests = lambda g, p: near(g, p) or joint == "head_pitch" and 0 < p - g <= WEIGHT  # More counts is down.
        until = lambda ends: next((t - first for t, g, p in here if t >= first + HOLD_S and ends(g, p)), last - first)
        out.append((first, joint, last - first, max(off, default=None), off[-1] if off else None, went(1), went(2), min(until(near), last - first), min(until(rests), last - first)))
    return out, seen


def show(out, seen):
    print(f"read: {dict(seen)}")
    if not seen[SAID]:
        print("nothing the body said of itself is in it: no verdict")
        return None
    print("| from | joint | said for, s | off its goal, most | at the end | in the 10 s behind: its goal went | it went | said for, had it ended near | or at rest |\n|---|---|---:|---:|---:|---:|---:|---:|---:|")
    n = lambda v: "?" if v is None else f"{v:.0f}"
    for at, joint, long, most, end, goal, went, near, rests in out:
        print(f"| {nobody.datetime.datetime.fromtimestamp(at, nobody.ZONE):%H:%M:%S} | {joint} | {long:.0f} | {n(most)} | {n(end)} | {n(goal)} | {n(went)} | {n(near)} | {n(rests)} |")
    of = lambda i: (sum(one[i] for one in out), sum(one[i] > LONG_S for one in out))  # noqa: E731
    print("\n" + "; ".join(f"{name}: {of(i)[0]:.0f} s in all, {of(i)[1]} over {LONG_S:.0f} s" for name, i in (("as it was", 2), ("ended near", 7), ("ended at rest", 8))))
    idle = [one for one in out if one[2] > LONG_S and one[3] is not None and one[3] <= NEAR]
    print(f"\n{len(out)} times said, {sum(one[2] for one in out):.0f} s in all; {len(idle)} of them over {LONG_S:.0f} s and never more than {NEAR} counts off its goal; bar 0: {'held' if not idle else 'MISSED'}")
    return not idle


def test():
    rad = lambda counts: math.radians(counts / COUNTS)
    says = lambda t, on: (t, SAID, {"name": "body", "message": "head_pitch met resistance and stopped pushing, and has not moved since" if on else ""})
    at = lambda t, goal, is_: (t, JOINTS, {"name": ["head_pitch"], "commanded": [rad(goal)], "position": [rad(is_)]})
    rows = [says(0, False), *(row for t in range(1, 9) for row in (says(t, True), at(t, 2000, 1998))), says(9, False), at(10, 1900, 1950)]
    out, seen = read(rows)
    assert len(out) == 1 and out[0][2] == 7 and round(out[0][3]) == 2 and round(out[0][5]) == 100 and round(out[0][6]) == 48, out
    assert show(out, seen) is False
    far = [says(0, False), *(row for t in range(1, 9) for row in (says(t, True), at(t, 1920, 2000)))]
    assert show(*read(far)) is True and show([], collections.Counter()) is None
    lifts = [says(0, False), *(row for t in range(1, 30) for row in (says(t, True), at(t, 2000 if t < 3 else 1920, 2000 if t < 6 else 1957 if t < 20 else 1925)))]
    one = read(lifts)[0][0]  # Told for 28 s: at rest under its goal from the fifth on, near it from the nineteenth.
    assert [round(one[i]) for i in (2, 7, 8)] == [28, 19, 5], one
    print("ok")


if __name__ == "__main__":
    ask = argparse.ArgumentParser()
    ask.add_argument("files", nargs="*")
    ask.add_argument("--from", dest="first")
    ask.add_argument("--to", dest="last")
    ask.add_argument("--test", action="store_true")
    said = ask.parse_args()
    if said.test:
        sys.exit(test())
    show(*read(nobody.rows(said.files, said.first, said.last)))
