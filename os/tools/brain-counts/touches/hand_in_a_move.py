"""Acts that went on after the lamp had said "a hand": which joint stood off its goal then, by how much, under what load, and
whether the joint was taken from where it was (a hand) or its goal went on without it (it stopped short by itself).

  python3 -I hand_in_a_move.py FOLDER...      folders with body_hand*, act_progress*, body_joint_states* (.jsonl, .gz, .xz)
  python3 -I hand_in_a_move.py --test

No words, no clock times: a folder's own name, the act, seconds and counts."""
import base64, bisect, glob, gzip, json, lzma, math, os, sys

JOINTS = ["base_yaw", "head_roll", "head_pitch"]
COUNTS = 4096 / (2 * math.pi)
OVER_MS = 150      # ms: an end this near to the hand is the hand's
BEFORE, AFTER = 700, 200  # ms around the hand that are looked at


def lines(path):
    opened = gzip.open if path.endswith(".gz") else lzma.open if path.endswith(".xz") else open
    try:
        with opened(path, "rt", errors="replace") as file:
            for line in file:
                try:
                    m = json.loads(line)
                    yield m["header"]["at_unix_ms"], json.loads(base64.b64decode(m["payload_b64"]))
                except (ValueError, KeyError):
                    pass
    except (EOFError, lzma.LZMAError, OSError):
        return


def topic(folder, name):
    return sorted((x for f in glob.glob(f"{folder}/{name}*") for x in lines(f)), key=lambda x: x[0])


def rises(hands):
    out, was = [], False
    for t, p in hands:
        now = bool(p.get("pushed"))
        if now and not was:
            out.append(t)
        was = now
    return out


def judge(states, hand):
    """The joint farthest off its goal as the hand is said; how far its place and its goal had gone since it last stood near it."""
    near = [s for s in states if hand - BEFORE <= s[0] <= hand + AFTER]
    if len(near) < 4:
        return None
    off = lambda s, k: abs(s[1][k] - s[2][k])
    upto = [s for s in near if s[0] <= hand + 40] or near
    k = max(range(3), key=lambda k: max(off(s, k) for s in upto))
    far = max(upto, key=lambda s: off(s, k))
    start = min((s for s in near if s[0] <= far[0]), key=lambda s: off(s, k))
    place, goal = (far[2][k] - start[2][k]) * COUNTS, (far[1][k] - start[1][k]) * COUNTS
    away = (far[2][k] - far[1][k]) * COUNTS
    taken = max(0.0, place if away > 0 else -place)
    return JOINTS[k], abs(away), taken, abs(goal), max(s[3][k] for s in near) * 1000


def acts(progress, hands, states):
    began = {}
    for t, p in progress:
        if p.get("kind") != "move" or not (p.get("what") or "").startswith("act."):
            continue
        if p.get("status") == "started":
            began[p["id"]] = t
        elif p.get("id") in began and p.get("status") in ("done", "stopped", "failed"):
            a = began.pop(p["id"])
            felt = next((h for h in hands if a <= h < t - OVER_MS), None)
            if felt is not None:
                yield p["id"], p["what"], (felt - a) / 1e3, (t - felt) / 1e3, judge(states, felt)


def read(folder):
    states = []
    for t, p in topic(folder, "body_joint_states"):
        try:
            by = lambda key: [dict(zip(p["name"], p[key])).get(j, 0) for j in JOINTS]
            states.append((t, by("commanded"), by("position"), [abs(x) for x in by("effort")]))
        except (KeyError, TypeError):
            pass
    return list(acts(topic(folder, "act_progress"), rises(topic(folder, "body_hand")), states))


def test():
    step = lambda t, goal, place: (t, [0, goal / COUNTS, 0], [0, place / COUNTS, 0], [0, 0.15, 0])
    alone = [step(t, t / 10, 20) for t in range(0, 1000, 80)]           # its goal went on, it stood
    hand = [step(t, 20, 20 + max(0, t - 500) / 5) for t in range(0, 1000, 80)]  # its goal stood, it was taken
    a, h = judge(alone, 900), judge(hand, 900)
    assert a[0] == h[0] == "head_roll" and a[2] < 5 < a[3], a
    assert h[2] > 50 and h[3] < 5, h
    p = [(0, {"kind": "move", "what": "act.nod", "id": "a", "status": "started"}), (2000, {"kind": "move", "what": "act.nod", "id": "a", "status": "done"})]
    assert [x[1:4] for x in acts(p, [900], alone)] == [("act.nod", 0.9, 1.1)]
    assert not list(acts(p, [1900], alone)) and not list(acts(p, [], alone))
    print("green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        seen = set()
        print("folder | act | hand after s | went on s | joint | off its goal | taken by | its goal went | load")
        for folder in sys.argv[1:]:
            for ident, what, after, on, seen_as in read(folder):
                if ident not in seen:
                    seen.add(ident)
                    told = "no joint states" if seen_as is None else " | ".join([seen_as[0]] + [f"{x:.0f}" for x in seen_as[1:]])
                    print(f"{os.path.basename(folder.rstrip('/').removesuffix('/lamp'))} | {what} | {after:.1f} | {on:.1f} | {told}")
