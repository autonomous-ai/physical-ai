#!/usr/bin/env python3
"""Of the hour among people of 31 December 41 of 89 thoughts began as the head pointed at a place the lamp kept no older picture of, and 26 of these followed a thought that had moved it. Its own looks are to begin none (`OwnMove::brought`).
So why did they? From the lamp's own record; no model is asked, and no word of anybody's is printed, only the names of our own moves.

    whose_new_place.py RECORD --from "2026-12-31 09:45" --to "2026-12-31 10:45" --bus FILE...      act/progress body/joint_states
    whose_new_place.py --test

Counted is each thought begun by "a place", with the small look before it, that had no older picture beside it (`new: never seen`, its picture taken at most 5 s before the thought was asked). For each:
- **the last move before that picture,** by `act/progress` (`move.*`, `look.*`; the thinking's own by its id, which is the thought's with a number behind it, a skill's that it had begun by its `cause`; any other by `from`): still going on, or how long ago it had ended. Longer ago than 30 s: no move brought it.
- **is it a look by the program's word** (`is_a_look`: an aim at a place, or a look round)? Any other move turns the head as well, and isn't taken for its own.
- **how far is that place from the nearest at which it had looked in the ten minutes before,** as the program has it (`Pose::moved`, new from 5 % on).

**What it's for, written before any run (Quiet 2, 31 December, 11:35):** of those that a move of the *thinking's* brought (since 11:45, with the first print read: or of a skill that it had begun), half and more
by a move that is no look: the program doesn't know its own moves · 10 to 30 s behind a look: its time is too short · neither: another cause. **And beside it: half and more of all of them less than 10 % from a place it knew: it takes the same place for a new one.**
Under twenty: no verdict.

**And what is left once its own acts begin none** (`ea54af3ce1`), since 13:45, 31 December, the prints of 11:39 and 12:05 read and this row not: of those still there, how many lie 5 to 10 % beside a place it knew. Bar: 6 and more in an hour are worth building
that the older picture is laid under the newer; fewer, and it's left alone."""
import bisect, collections, json, math, pathlib, sys, tempfile  # noqa: E401

import what_it_sees as sees
from what_it_sees import with_me

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "restless"))
import real_talk  # noqa: E402

NAMES = ("base_yaw", "head_pitch", "shoulder", "elbow", "head_roll")
# Half the camera's picture in counts of a servo, across and down (`CAMERA_TURN`).
WIDE, HIGH = (2 * counts * 2 * math.pi / 4096 for counts in (760, 555))
BEHIND = ("still going on", "up to 10 s behind", "10 to 30 s behind", "none")
FAR = ((0.05, "under 5 %: its picture had been let go"), (0.10, "5 to 10 %"), (0.20, "10 to 20 %"), (math.inf, "20 % and more"))
THINKING, ITS_SKILL, NOBODY = "the thinking", "a skill that it had begun", "another part"
NOWHERE, UNPLACED = "nowhere looked at before", "no joints"
LOOKED_MS, MOVE_MS, KNOWN_MS, FEW, WORTH = 5_000, 30_000, 600_000, 20, 6


def is_a_look(what):
    """As the program has it: an aim at a place, and not at a person, or a look round."""
    name = what.split(".")[-1]
    return name.startswith("aim_") and name != "aim_user" or name in ("peek", "scanning")


def moved(was, now):
    aim = lambda pose: pose["head_pitch"] + pose["shoulder"] - pose["elbow"]  # noqa: E731
    return max(abs(was["base_yaw"] - now["base_yaw"]) / WIDE, abs(aim(was) - aim(now)) / HIGH, *(abs(was[name] - now[name]) / HIGH for name in NAMES[1:]))


def step_of(ask):
    """An ask's id is its thought's with a number behind it, and a skill's act has the ask that began the skill as its `cause`."""
    return str(ask).rpartition("-")[0]


def read(files, steps):
    """([[began, ended or None, what, who asked]] in order, [when], [pose]); `steps` are the ids of the record's thoughts."""
    real_talk.WANTED = ("act/progress", "body/joint_states")
    moves, open_, joints = [], {}, []
    for at, topic, body in sorted((row for name in files for row in real_talk.rows(name)), key=lambda row: row[0]):
        if topic == "body/joint_states":
            pose = dict(zip(body.get("name") or (), body.get("position") or ()))
            if all(name in pose for name in NAMES):
                joints.append((at, pose))
        elif str(body.get("what", "")).startswith(("move.", "look.")):
            if body.get("status") == "started":
                open_[body.get("id")] = move = [at, None, body["what"], THINKING if step_of(body.get("id")) in steps else ITS_SKILL if step_of(body.get("cause")) in steps else body.get("from") or NOBODY]
                moves.append(move)
            elif body.get("status") in ("done", "stopped", "failed") and body.get("id") in open_:
                open_.pop(body["id"])[1] = at
    return moves, [at for at, _ in joints], [pose for _, pose in joints]


def pose_at(times, poses, at):
    n = bisect.bisect_left(times, at)
    near = min((m for m in (n - 1, n) if 0 <= m < len(times)), key=lambda m: abs(times[m] - at), default=None)
    return poses[near] if near is not None and abs(times[near] - at) <= 400 else None


def looks_and_thoughts(folder):
    """([(when the newest picture of a look was taken, whether it had none beside it)], [when a thought was asked that "a place" had begun], {the id of each thought})"""
    looks, thoughts, steps = [], [], set()
    for row in with_me.rows(folder):
        facts = row.get("facts") or {}
        if row.get("by") == "stream" and row.get("what") == "asked":
            steps.add(str(row.get("id")))
        if row.get("by") != "stream" or row.get("what") != "asked" or facts.get("round") not in (1, None):
            continue
        if facts.get("cause") == "look" and facts.get("pictures") and isinstance(row.get("at_us"), int):
            looks.append((row["at_ms"] - (row["at_us"] - max(facts["pictures"])) / 1_000, facts.get("new") == "never seen"))
        elif facts.get("new") == "a place":
            thoughts.append(row["at_ms"])
    return sorted(looks), sorted(thoughts), steps


def count(looks, thoughts, moves, times, poses, inside):
    """[(how long behind which move, who asked, what, is it a look, how far)] of each"""
    out, starts = [], [move[0] for move in moves]
    for at in thoughts:
        seen = [when for when, alone in looks if alone and at - LOOKED_MS <= when <= at]
        if not inside(at) or not seen:
            continue
        seen = seen[-1]
        # One may still go on that began before a shorter one: the last to end counts.
        before = [move for move in moves[max(0, bisect.bisect_right(starts, seen) - 20):bisect.bisect_right(starts, seen)]]
        last = max(before, key=lambda move: move[1] or math.inf, default=None)
        ago = None if last is None else 0 if last[1] is None and seen - last[0] <= 20_000 or last[1] and last[1] >= seen else seen - (last[1] or last[0])
        behind = BEHIND[3] if ago is None or ago > MOVE_MS else BEHIND[0] if ago == 0 else BEHIND[1] if ago <= 10_000 else BEHIND[2]
        now = pose_at(times, poses, seen)
        known = [pose for pose in (pose_at(times, poses, when) for when, _ in looks if seen - KNOWN_MS <= when < seen) if pose]
        far = UNPLACED if now is None else NOWHERE if not known else next(name for most, name in FAR if min(moved(pose, now) for pose in known) < most)
        out.append((behind, *((last[3], last[2], is_a_look(last[2])) if behind != BEHIND[3] else (None, None, None)), far))
    return out


def is_left(one):
    """Whether the thought would still begin with `ea54af3ce1`: not behind an act of the lamp's own, by the thinking or a skill of its, while that has the head and 10 s behind it, unless it turns to somebody."""
    behind, who, what, *_ = one
    at_somebody = (what or "").split(".")[-1] in ("aim_user", "look", "look_at_face")
    return not (who in (THINKING, ITS_SKILL) and behind in BEHIND[:2] and not at_somebody)


def left(found):
    """How many an hour a second mend could spare: of those that are left the ones a little beside a place it knew, 5 to 10 %, where the older picture might be laid under the newer."""
    still = [one for one in found if is_left(one)]
    far = collections.Counter(one[4] for one in still)
    beside = far[FAR[1][1]]
    print(f"\n**Without what its own acts begin (`ea54af3ce1`): {len(still)} of {len(found)} are left**\n\n| how far of these | |\n|---|---:|\n" + "\n".join(f"| {name} | {far[name]} |" for name in (*(name for _, name in FAR), NOWHERE, UNPLACED)))
    said = "BUILD IT" if beside >= WORTH else "leave it"
    print(f"\n**{beside} of them 5 to 10 % beside a place it knew; {WORTH} an hour are worth a mend: {said}**")
    return len(still), beside, said


def tell(found):
    print(f"{len(found)} thoughts begun by \"a place\", each with its look")
    print("\n| the last move before that picture | " + " | ".join(BEHIND[:3]) + " |\n|---|---:|---:|---:|")
    by = collections.Counter((one[1], "a look" if one[3] else "another move", one[0]) for one in found if one[1])
    for who, what in sorted({key[:2] for key in by}):
        print(f"| {who}: {what} | " + " | ".join(str(by[who, what, behind]) for behind in BEHIND[:3]) + " |")
    print(f"| no move within 30 s | {sum(one[1] is None for one in found)} | | |")
    print("\nThe moves: " + (" · ".join(f"{who} {what} {n}" for (who, what), n in collections.Counter((one[1], one[2]) for one in found if one[1]).most_common(14)) or "none"))
    far = collections.Counter(one[4] for one in found)
    print("\n| how far from the nearest place it had looked at in ten minutes | |\n|---|---:|\n" + "\n".join(f"| {name} | {far[name]} |" for name in (*(name for _, name in FAR), NOWHERE, UNPLACED)))
    own = [one for one in found if one[1] in (THINKING, ITS_SKILL)]
    if len(found) < FEW:
        words = ("no verdict, too few",) * 2
    else:
        cause = "ITS OWN MOVES AREN'T KNOWN" if own and 2 * sum(not one[3] for one in own) >= len(own) else "ITS TIME IS TOO SHORT" if own and 2 * sum(one[3] and one[0] == BEHIND[2] for one in own) >= len(own) else "another cause"
        words = cause, "THE SAME PLACE IS TAKEN FOR A NEW ONE" if 2 * (far[FAR[0][1]] + far[FAR[1][1]]) >= len(found) else "they are other places"
    print(f"\n**{len(own)} of {len(found)} behind a move of the thinking's or of a skill it had begun: {words[0]} · {words[1]}**")
    return words


def test():
    assert [is_a_look(what) for what in ("move.aim_desk", "move.aim_user", "move.scanning", "move.peek", "move.nod", "move.look_at_face")] == [True, False, True, True, False, False]
    zero = dict.fromkeys(NAMES, 0.0)
    assert abs(moved(zero, {**zero, "base_yaw": math.radians(13.36)}) - 0.1) < 1e-3

    def play(steps, inside=lambda at: True):
        """Steps of (second of the look's picture, had it none beside it, was a thought begun by it, the move before it: (name, who, began, ended) or None, how the head was turned, as a part of the picture)."""
        rows, bus = [], []
        for n, (at, alone, begins, move, turned) in enumerate(steps):
            rows.append({"by": "stream", "id": f"s-{n}-look", "what": "asked", "at_ms": at * 1_000 + 200, "at_us": at * 1_000_000 + 200_000, "facts": {"cause": "look", "new": "never seen" if alone else "another", "pictures": [at * 1_000_000]}})
            if begins:
                rows.append({"by": "stream", "id": f"s-{n}", "what": "asked", "at_ms": at * 1_000 + 900, "at_us": 0, "facts": {"cause": "clock", "round": 1, "new": "a place"}})
            if move:
                name, who, began, ended = move
                act = {"id": f"s-{n}-2" if who == THINKING else f"m-{n}", "what": name, "asked_by": "l-1", **({"cause": f"s-{n}-1"} if who == ITS_SKILL else {} if who in (THINKING, NOBODY) else {"from": who})}
                bus.append((began, "act/progress", {**act, "status": "started"}))
                if ended is not None:
                    bus.append((ended, "act/progress", {**act, "status": "done"}))
            bus.append((at, "body/joint_states", {"name": list(NAMES), "position": [turned * WIDE, 0, 0, 0, 0]}))
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
            file = pathlib.Path(folder, "bus.jsonl")
            file.write_text("\n".join(json.dumps({"t": topic, "at": int(at * 1_000), "b": body}) for at, topic, body in bus))
            looks, thoughts, steps = looks_and_thoughts(folder)
            return count(looks, thoughts, *read([str(file)], steps), inside)

    got = play([(100, True, True, None, 0.0), (130, True, True, ("move.listening", THINKING, 120, 122), 0.07), (160, True, True, ("move.aim_desk", THINKING, 145, 147), 0.5), (200, True, True, ("move.nod", "reflex", 199, None), 0.51),
                (300, True, True, ("move.aim_desk", THINKING, 210, 212), 0.62), (400, False, True, None, 0.0), (1_200, True, True, None, 3.0), (1_300, True, False, None, 9.0)])
    assert got == [(BEHIND[3], None, None, None, NOWHERE), (BEHIND[1], THINKING, "move.listening", False, FAR[1][1]), (BEHIND[2], THINKING, "move.aim_desk", True, FAR[3][1]), (BEHIND[0], "reflex", "move.nod", False, FAR[0][1]),
                   (BEHIND[3], None, None, None, FAR[2][1]), (BEHIND[3], None, None, None, NOWHERE)], got
    many = lambda name, behind, step: [(1_000 + i * 60, True, True, (name, THINKING, 990 + i * 60 - behind, 1_000 + i * 60 - behind), (i % 2) * step) for i in range(20)]  # noqa: E731
    assert tell(play(many("move.listening", 3, 0.07))) == ("ITS OWN MOVES AREN'T KNOWN", "THE SAME PLACE IS TAKEN FOR A NEW ONE")
    assert tell(play(many("move.aim_desk", 12, 0.0)))[0] == "ITS TIME IS TOO SHORT" and tell(play(many("move.aim_desk", 3, 0.0)))[0] == "another cause" and tell(play(many("move.nod", 3, 0.0)[:19])) == ("no verdict, too few",) * 2
    assert [one[1] for one in play([(100, True, True, ("move.drawn", ITS_SKILL, 90, 95), 0.0), (200, True, True, ("move.drawn", NOBODY, 190, 195), 0.0)])] == [ITS_SKILL, NOBODY]
    assert tell(play([(1_000 + i * 60, True, True, None, i * 0.3) for i in range(20)])) == ("another cause", "they are other places")
    assert len(play(many("move.nod", 3, 0.0), lambda at: at >= 1_600_000)) == 10
    known = lambda who, what, behind, far: (behind, who, what, False, far)  # noqa: E731
    rows_ = [known(ITS_SKILL, "move.drawn", BEHIND[0], FAR[1][1]), known(THINKING, "move.fold", BEHIND[1], FAR[1][1]), known(THINKING, "move.fold", BEHIND[2], FAR[1][1]), known(THINKING, "move.aim_user", BEHIND[0], FAR[1][1]),
             known(NOBODY, "move.look_at_face", BEHIND[0], FAR[2][1]), known(None, None, BEHIND[3], FAR[1][1])]
    assert [is_left(one) for one in rows_] == [False, False, True, True, True, True]
    assert left(rows_) == (4, 3, "leave it") and left(rows_ * 2) == (8, 6, "BUILD IT")
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if len(sys.argv) < 8 or sys.argv[1].startswith("-") or "--bus" not in sys.argv:
        raise SystemExit(__doc__)
    since, until = sees.clock("--from", None), sees.clock("--to", None)
    looks, thoughts, steps = looks_and_thoughts(sys.argv[1])
    moves, times, poses = read(sys.argv[sys.argv.index("--bus") + 1:], steps)
    if not moves or not times:
        raise SystemExit(f"NO RESULT: {len(moves)} moves on act/progress, {len(times)} readings of all five joints")
    found = count(looks, thoughts, moves, times, poses, lambda at: since <= at < until)
    print(f"{sum(since <= at < until for at in thoughts)} thoughts begun by \"a place\" in that time; ", end="")
    tell(found)
    left(found)


if __name__ == "__main__":
    main()
