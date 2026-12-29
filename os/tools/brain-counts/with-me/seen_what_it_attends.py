#!/usr/bin/env python3
"""The thinking names a thing, and its head goes there without any act. Has the next thought seen where it looks, or still the picture from before? (Quiet on #13165, 29 Dec: "that's no act, and nobody tells its end".)
No model, no picture, no word, no name of a thing.

    seen_what_it_attends.py [--day YYYY-MM-DD] --from HH:MM --to HH:MM FILE...      with body/gaze_command, body/joint_states, thought/step, mind/state, act/progress
    seen_what_it_attends.py --test

A look counts when `body/gaze_command` sends the head to a thing by a new number (`thing.look`) and, within `WITHIN` ms and before the next one, the lamp then stands at *another place*, by the program's own measure (`same_place_alone.py`).
*Arrived*: from then on it stands at the place where it ends up. Of the first thought that began after the look was sent:
- *saw it*: its newest picture is from after the arrival · *an older picture*: from before it · *no picture*
And how long from the sending to the arrival, and until a thought had a picture from there, and how many thoughts went by before that one.

**First run, 29 Dec, 8:02 to 14:53: missed,** 157 of 514. Two things that print didn't say (added 23:25): a look gets a new number with each thought, as the thing's place is asked for anew each time, so most may be for *the same name found elsewhere* and not for a new thing;
and "the longest 5.0 s" was `WITHIN`, where this stops looking. So now by the name (`mind/state`'s `attends.step`), and how many were still on their way then. And for a new name the thought that is easily forgotten: the one that began *before* the head was even sent, as the place was still being asked for.

**For the piece that makes it wait** (Brain Loop on #13165, 29 Dec, 23:26): what something that happened begins isn't meant to wait, so the first thought by its `cause`, the clock's or a change. And behind a new name the first one is that which begins as the name is said,
before the head is sent (`BEHIND`: the two are said in one breath). **Its bar: of the clock's first thoughts 9 of 10 saw it, over ten and more, behind a new name.**

**Would "two pictures in a row that stand" let the old place through?** (Reviewer 5 and Bus on #13165, 29 Dec, 23:31 and 23:34.) From the sending until it has *left* the old place, by the same measure; and the rule itself played over the way the arm really went:
pictures `APART` ms from each other, begun at ten moments spread over that time, the first two behind the sending that stand at one place. *Too early* when that isn't where it ends up. The times of the pictures are supposed, the way is measured. **Bar: too early in at most 1 of 10 at every spacing, over ten looks and more; else the pictures alone don't do.**

**Second run, 29 Dec, 8:02 to 17:49: missed,** 89, 75 and 53 of 100 behind a new name. But "isn't where it ends up" there holds three things, and one of them is no fault of the rule: a head that had stopped, and that something else moved on later. So `which_end` splits them, and plays three rules (added 30 Dec):
- *two that stand* · *left first*: as built in `turning.rs` (`a2bf2fbde8`), two that stand, once a picture shows that it has left the old place, or `SETTLE` after the sending · *left, and not turning*: that, and by the body's own speeds the camera doesn't turn (`head_settle::aim_speeds` under `STILL`) at the newer picture.
- the end of the wait then is *there* · *the old place* · *on its way*, turning as the picture was taken · *stopped, moved on later* · *none* within the way that was watched (5 s, or until the next sending).
**Bar, set before the run: "the old place" and "on its way" together in at most 1 of 10 behind a new name, at every spacing; and "none" in at most 1 of 10.** Not in it: a thing that lay in the middle already.

**Third run: *left, and not turning* "never on its way", 0 of 100. That was so by its making** (added 30 Dec, 0:20): it ends where nothing turns, and "on its way" was said only of what turns. A pause *within* the turn stood under *stopped, moved on later*, and that was 26 to 45 of 100.
So that is split by what moved the head on, from the stop until it has left that place: *taken*, a move of an act was under way or the head was sent to no thing (a face, a call), and *paused*, none of that: the same turn went on.
**Bar, set before the run: "the old place", "on its way" and "paused" together in at most 1 of 10, "none" in at most 1 of 10.**

**What "had seen it" is held against on the lamp** (added 30 Dec, 0:30, before any build with the wait has run). Until now: a picture from after it arrived where it *ends up* within 5 s. But in 26 to 42 of 100 the head had stopped and an act or a face then took it elsewhere,
and a thought that had seen the place where it stopped stood as a miss: 9 of 10 was out of reach, whatever is built. So in the table by cause the bar goes by where it *first stood* (`stood`): it has left the old place, nothing turns, and what moved it on, if anything did, was no part of the same turn. The old measure stands beside it.

Bar, set before the first run, and Quiet's own for the looks by an act: the first thought saw it in **at least half,** over ten looks and more. Missed: it thinks on with the old picture while its head is already elsewhere, and that is older than the pause.
"""
import argparse, bisect, datetime, math, pathlib, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import same_place_alone as sp  # noqa: E402

ot, STEP, WITHIN, SOON, BEHIND = sp.ot, "thought/step", 5_000, 60_000, 60
APART = (250, 333, 600)       # following somebody, as Reviewer 5 has it, nobody there


SETTLE, STILL = 2_000, 25 * math.tau / 4_096       # `head_settle::SETTLE_AT_MOST_US`, `STILL_RADIANS_A_SECOND`
RULES, ENDS = ("two that stand", "left first", "left, and not turning"), ("there", "the old place", "on its way", "paused, the same turn", "stopped, taken elsewhere", "none")


def turning(way, n):
    """Whether the camera turns, by the speeds the body says; without them by the pose before."""
    pose = way[n][1]
    speeds = pose.get("speeds")
    if speeds is None:
        if not n or way[n][0] <= way[n - 1][0]:
            return False
        speeds = {joint: (pose[joint] - way[n - 1][1][joint]) / (way[n][0] - way[n - 1][0]) * 1000 for joint in ("base_yaw", *sp.ARM)}
    return max(abs(speeds["base_yaw"]), abs(speeds.get("head_roll", 0)), abs(speeds["head_pitch"] + speeds["shoulder"] - speeds["elbow"])) > STILL


def went_on(way, n, busy, away):
    """What moved it on from where it stood at `n`."""
    goes = next((at for at, pose in way[n:] if sp.moved(way[n][1], pose) > sp.SAME_PLACE), None)
    if goes is None:
        return "stayed"
    other = any(a <= goes and b >= way[n][0] for a, b in busy) or any(way[n][0] <= at <= goes for at in away)
    return "stopped, taken elsewhere" if other else "paused, the same turn"


def stood(way, arrived, busy, away):
    """When it first stood after it had left; a pause within the turn isn't that."""
    for n, (at, pose) in enumerate(way):
        if at >= arrived:
            break
        if sp.moved(way[0][1], pose) > sp.SAME_PLACE and not turning(way, n) and went_on(way, n, busy, away) != "paused, the same turn":
            return at
    return arrived


def which_end(sent, way, busy=(), away=()):
    """{(rule, ms between pictures): [what the end of the wait was, for each of ten beginnings]}"""
    at_, out = [at for at, _ in way], {}
    which = lambda at: max(bisect.bisect_right(at_, at) - 1, 0)  # noqa: E731
    same = lambda one, other: sp.moved(way[one][1], way[other][1]) <= sp.SAME_PLACE  # noqa: E731

    for rule in RULES:
        for apart in APART:
            ends = out[rule, apart] = []
            for begun in range(10):
                at, before, newest, left, end = sent + apart * (begun + 1) / 10, None, None, rule == RULES[0], "none"      # from after the sending
                stands = lambda: before is not None and same(before, newest) and not (rule == RULES[2] and turning(way, newest))  # noqa: E731
                while at <= at_[-1] or at - apart < sent + SETTLE <= at_[-1]:
                    # The program asks between two pictures as well: as the time runs out it goes by the two it has (Arena on #13165, 29 Dec, 23:58).
                    late = not left and at - sent > SETTLE
                    left = left or late
                    if not (late and stands()):
                        if at > at_[-1]:
                            break
                        before, newest = newest, which(at)
                        left = left or not same(0, newest) or at - sent >= SETTLE
                    if left and stands():
                        end = "there" if same(newest, -1) else "the old place" if same(0, newest) else "on its way" if turning(way, newest) else went_on(way, newest, busy, away)
                        break
                    at += apart
                ends.append(end)
    return out


def too_early(sent, way):
    """{ms between pictures: in how many of ten the first two that stand aren't where it ends up}; one that finds no such two within the way is none."""
    at_, out = [at for at, _ in way], {}
    pose = lambda at: way[max(bisect.bisect_right(at_, at) - 1, 0)][1]  # noqa: E731
    for apart in APART:
        out[apart] = 0
        for begun in range(10):
            at = sent + apart * begun / 10
            while at + apart <= at_[-1]:
                if sp.moved(pose(at), pose(at + apart)) <= sp.SAME_PLACE:
                    out[apart] += sp.moved(pose(at + apart), way[-1][1]) > sp.SAME_PLACE
                    break
                at += apart
    return out


def count(rows):
    """[(ms from sending to arrival, what the first thought had, ms until one had seen it or None, thoughts before that one)]"""
    poses, looks, steps, ahead, look, name, had, since = [], [], [], None, None, None, None, None
    busy, away, moves = [], [], {}
    for at, topic, body in rows:
        if topic == ot.JOINTS:
            pose = dict(zip(body.get("name") or [], body.get("position") or []))
            if {"base_yaw", *sp.ARM} <= pose.keys():
                speeds = dict(zip(body.get("name") or [], body.get("velocity") or []))
                poses.append((at, {**pose, "speeds": speeds if pose.keys() <= speeds.keys() else None}))
        elif topic == ot.GAZE:
            now = (body.get("thing") or {}).get("look")
            if now is None:
                away.append(at)
            if now is not None and now != look:
                looks.append((at, name != had, since))
                had = name
            look = now if now is not None else look
        elif topic == sp.ACT and body.get("kind") == "move":
            if body.get("status") == "started":
                moves.setdefault(body["id"], at)
            elif body.get("status") in ("done", "stopped", "failed"):
                busy.append((moves.pop(body["id"], at - (body.get("took_ms") or 0)), at))
        elif topic == ot.MIND and body.get("at_us"):
            said = body.get("attends") or {}
            if said.get("to") == "thing" and said.get("step") != name:
                name, since = said.get("step"), at
            ahead = at - body["at_us"] / 1000       # said as it is stamped; the newest, as the clock begins anew with each start of the lamp
        elif topic == STEP and ahead is not None and body.get("at_us"):
            seen = body.get("seen_at_us")
            steps.append((body["at_us"] / 1000 + ahead, seen / 1000 + ahead if seen else None, body.get("cause")))
    steps.sort(key=lambda one: one[0])
    moved = [*busy, *((at, float("inf")) for at in moves.values())]
    times, began, out = [at for at, _ in poses], [at for at, *_ in steps], []
    for (sent, new, named), after in zip(looks, [*(at for at, *_ in looks[1:]), float("inf")]):
        if after - sent < 500:
            continue
        way = poses[max(bisect.bisect_right(times, sent) - 1, 0):bisect.bisect_right(times, min(sent + WITHIN, after))]
        if len(way) < 5 or sent - way[0][0] > sp.FRESH or sp.moved(way[0][1], way[-1][1]) <= sp.SAME_PLACE:
            continue
        elsewhere = [at for at, pose in way if sp.moved(pose, way[-1][1]) > sp.SAME_PLACE]
        arrived = next(at for at, _ in way if at > elsewhere[-1])
        left = next((at for at, pose in way if at > sent and sp.moved(way[0][1], pose) > sp.SAME_PLACE), way[-1][0]) - sent
        its = [one for one in steps[bisect.bisect_left(began, sent):] if one[0] < min(sent + SOON, after)]
        if not its:
            continue
        saw = [n for n, (_, seen, _) in enumerate(its) if seen is not None and seen >= arrived]
        first = "no picture" if its[0][1] is None else "saw it" if 0 in saw else "an older picture"
        early = bisect.bisect_left(began, sent) - bisect.bisect_left(began, named) if new and named is not None else 0
        # The first behind the name itself, for a new one; behind the sending for one it goes on with.
        whole = steps[bisect.bisect_left(began, named - BEHIND):] if new and named is not None and named <= sent else its
        after_it = next((one for one in whole if one[0] < min(sent + SOON, after)), None)
        by = (after_it[2] or "not said", after_it[1] is not None and after_it[1] >= arrived) if after_it else None
        near, gone = [one for one in moved if one[1] >= sent and one[0] <= way[-1][0]], away[bisect.bisect_left(away, sent):bisect.bisect_right(away, way[-1][0])]
        if by:
            by = (*by, after_it[1] is not None and after_it[1] >= stood(way, arrived, near, gone))
        out.append((arrived - sent, first, its[saw[0]][0] - sent if saw else None, saw[0] if saw else len(its), new, early, by, left, too_early(sent, way), which_end(sent, way, near, gone)))
    return out


def show(every):
    middle = lambda some: sorted(some)[len(some) // 2] / 1000  # noqa: E731
    print("| the first thought behind a look at a thing | a new name | the same name, found elsewhere |\n|---|---:|---:|")
    parts = [[one for one in every if one[4] is new] for new in (True, False)]
    for what in ("saw it", "an older picture", "no picture"):
        print(f"| {what} | " + " | ".join(str(sum(one[1] == what for one in out)) for out in parts) + " |")
    print(f"| still on its way after {WITHIN / 1000:.0f} s | " + " | ".join(str(sum(one[0] > WITHIN - 500 for one in out)) for out in parts) + " |")
    for name, out in zip(("a new name", "the same name"), parts):
        if not out:
            continue
        saw, seen = sum(one[1] == "saw it" for one in out), [one[2] for one in out if one[2] is not None]
        print(f"\n- {name}: the first thought saw it in {saw} of {len(out)} · bar half: " + ("too few to say" if len(out) < 10 else "held" if saw * 2 >= len(out) else "**missed**"))
        print(f"- the way {middle([one[0] for one in out]):.1f} s in the middle, nine in ten under {sorted(one[0] for one in out)[len(out) * 9 // 10] / 1000:.1f}" + (f" · until a thought that saw it began {middle(seen):.1f} s" if seen else ""))
        if out[0][4]:
            print(f"- thoughts begun after the name was said and before the head was sent: {sum(one[5] for one in out)}, in {sum(one[5] > 0 for one in out)} of {len(out)}")


def begins(every):
    print("\n| two pictures in a row that stand | looks | left the old place after, the middle | nine in ten under | " + " | ".join(f"too early, pictures {apart / 1000:.2f} s apart" for apart in APART) + " |\n|---|---:|---:|---:|" + "---:|" * len(APART))
    for name, its in (("a new name", [one for one in every if one[4]]), ("the same name", [one for one in every if not one[4]])):
        if its:
            left = sorted(one[7] / 1000 for one in its)
            print(f"| {name} | {len(its)} | {left[len(left) // 2]:.2f} s | {left[len(left) * 9 // 10]:.2f} s | " + " | ".join(f"{sum(one[8][apart] for one in its) * 10 / len(its):.0f} of 100" for apart in APART) + " |")
    print("\n- too early in at most 1 of 10, at every spacing: " + ("too few to say" if len(every) < 10 else "held" if all(sum(one[8][apart] for one in every) <= len(every) for apart in APART) else "**missed**"))


def rules(every):
    its = [one[9] for one in every if one[4]]
    print(f"\n| behind a new name, {len(its)} looks: the wait ends, of 100 | pictures apart | " + " | ".join(ENDS) + " | bar |\n|---|---:|" + "---:|" * len(ENDS) + "---|")
    for rule in RULES if its else ():
        for apart in APART:
            all_ = [end for one in its for end in one[rule, apart]]
            of = {end: 100 * all_.count(end) / len(all_) for end in ENDS}
            held = of["the old place"] + of["on its way"] + of["paused, the same turn"] <= 10 and of["none"] <= 10
            print(f"| {rule} | {apart / 1000:.2f} s | " + " | ".join(f"{of[end]:.0f}" for end in ENDS) + f" | {'too few' if len(its) < 10 else 'held' if held else '**missed**'} |")


def by_cause(every):
    print("\n| the first thought of all, by what began it: had seen it | held against | the clock | something that happened | not said |\n|---|---|---:|---:|---:|")
    for name, new in (("behind a new name, from the name on", True), ("the same name, from the sending on", False)):
        its = [one[6] for one in every if one[4] is new and one[6]]
        for against, which in (("where it first stood", 2), ("where it ends up, as before", 1)):
            print(f"| {name} | {against} | " + " | ".join(f"{sum(one[which] for one in its if one[0] == by)} of {sum(one[0] == by for one in its)}" for by in ("clock", "change", "not said")) + " |")
    clock = [one[6][2] for one in every if one[4] and one[6] and one[6][0] == "clock"]
    print("\n- of the clock's, behind a new name, where it first stood · bar 9 of 10: " + ("too few to say" if len(clock) < 10 else "held" if sum(clock) * 10 >= len(clock) * 9 else "**missed**"))


def test():
    s, names = 1000, ["base_yaw", *sp.ARM]

    def day(*steps, late=0, turn=0.5, on=0.0, speeds=False, more=(), takes=1, restart=0, named=8_000, cause="clock"):
        """Sent at 10 s, there by 11 s; `steps`: began, picture taken, ended (s)."""
        yaw = lambda at: turn * min(max((at - 10 * s - late) / s / takes, 0), 1) + (on if at > 13 * s else 0)  # noqa: E731
        rows = [(at, ot.JOINTS, {"name": names, "position": [yaw(at), 0.0, 0.0, 0.0, 0.0], **({"velocity": [(yaw(at + 40) - yaw(at - 40)) / 0.08, 0.0, 0.0, 0.0, 0.0]} if speeds else {})}) for at in range(0, 40 * s, 80)]
        rows += [(at, ot.MIND, {"at_us": (at - restart + 7_000) * 1000, "attends": {"to": "thing", "step": "s-1" if at < named else "s-2"}}) for at in range(0, 40 * s, 1000)] + [(1 * s, ot.GAZE, {"thing": {"look": 1}}), (10 * s, ot.GAZE, {"thing": {"look": 2}}), (12 * s, ot.GAZE, {"thing": {"look": 2}})]
        rows += [(ended * s, STEP, {"at_us": int((began * s - restart + 7_000) * 1000), "cause": cause, "seen_at_us": None if seen is None else int((seen * s - restart + 7_000) * 1000)}) for began, seen, ended in steps]
        return count(sorted([*rows, *more], key=lambda row: row[0]))
    (way, first, until, before, new, early, by, left, leaks, _), = day((9, 8.9, 10.5), (10.5, 10.4, 12), (12, 11.9, 13))
    assert (first, until, before) == ("an older picture", 2_000, 1) and 700 <= way <= 1_000, (way, first, until, before)
    assert day((12, 11.5, 13))[0][1:4] == ("saw it", 2_000, 0) and day((12, None, 13), (13, 12.9, 14))[0][1:4] == ("no picture", 3_000, 1)
    assert day((10.5, 10.4, 12))[0][1:4] == ("an older picture", None, 1)
    assert (new, early, by) == (True, 1, ("clock", False, False)), "one began at 9 s, named at 8, sent at 10"
    assert day((9, 8.9, 10.5), (12, 11.9, 13), named=99_000)[0][4:7] == (False, 0, ("clock", True, True))
    assert day((8, 7.9, 9.9), (12, 11.9, 13))[0][6] == ("clock", False, False), "it begins in the breath in which the name is said"
    assert day((12, 11.9, 13), cause="change")[0][6] == ("change", True, True)
    assert day((12, 11.5, 13), turn=0.05) == [], "it stood there already"
    assert day((12, 11.5, 13), restart=3 * s)[0][1] == "saw it"
    assert left <= 400 and leaks[600] == 0, (left, leaks)
    slow = day((9, 8.9, 10.5), (13, 12.9, 14), late=800)[0]
    # A pair is too early when its second picture is still from before it left, and with 0.6 s between them no pair fits into the turn itself.
    assert slow[7] > 800 and slow[8] == {250: 10, 333: 10, 600: sum(60 * n + 600 < slow[7] for n in range(10))} and 0 < slow[8][600] < 10, slow[7:]
    begins([slow])
    for speeds in (False, True):
        ends = day((9, 8.9, 10.5), (13, 12.9, 14), late=800, speeds=speeds)[0][9]
        assert set(ends["two that stand", 250]) == {"the old place"}, ends
        assert all(set(ends[rule, apart]) == {"there"} for rule in RULES[1:] for apart in APART), ends
        crawl = day((9, 8.9, 10.5), (13, 12.9, 14), turn=0.45, takes=3, speeds=speeds)[0][9]
        assert "on its way" in crawl["left first", 250] and set(crawl["left, and not turning", 250]) == {"there"}, crawl
        later = day((9, 8.9, 10.5), (13, 12.9, 14), on=0.3, speeds=speeds)[0][9]
        assert set(later["left first", 600]) == set(later["left, and not turning", 250]) == {"paused, the same turn"}, "by itself, a second after it had stopped"
        for more in ([(12_900, sp.ACT, {"id": "a", "kind": "move", "status": "started"})], [(12_900, ot.GAZE, {})]):
            other = day((9, 8.9, 10.5), (13, 12.9, 14), on=0.3, speeds=speeds, more=more)[0][9]
            assert set(other["left first", 600]) == {"stopped, taken elsewhere"}, other
        gone = day((9, 8.9, 10.5), (13, 12.9, 14), on=0.3, more=[(10_200, ot.GAZE, {}), (9_000, sp.ACT, {"id": "a", "kind": "move", "status": "started"}), (10_100, sp.ACT, {"id": "a", "kind": "move", "status": "done"})])[0][9]
        assert set(gone["left first", 600]) == {"paused, the same turn"}, "what was over before the stop doesn't count"
    # Arena's play, by the built `Turning` itself: it leaves at 1.8 s, and at 2.0 s two pictures of the old place are the newest, at every beginning.
    edge = day((9, 8.9, 10.5), (13, 12.9, 14), late=1_800)[0][9]
    assert all(set(edge["left first", apart]) == {"the old place"} for apart in APART), edge
    # It thinks at 12 s, with a picture of where it stands. At 13 s an act takes it on: seen. Goes the same turn on by itself: not seen.
    act = [(12_900, sp.ACT, {"id": "a", "kind": "move", "status": "started"})]
    assert day((12, 11.9, 13), on=0.3, more=act)[0][6] == ("clock", False, True) and day((12, 11.9, 13), on=0.3)[0][6] == ("clock", False, False)
    assert day((10.5, 10.4, 13), on=0.3, more=act)[0][6] == ("clock", False, False), "on the way to the first place it has seen neither"
    # It stands at 0.46, swings out to 0.50 and comes back to 0.44: farther than one place from the end, and never from where it stood (print 3411 fell over it).
    swing = [(at, {"base_yaw": yaw, **dict.fromkeys(sp.ARM, 0.0)}) for at, yaw in ((0, 0.0), (80, 0.2), (160, 0.46), (240, 0.46), (320, 0.505), (400, 0.44), (480, 0.44))]
    assert went_on(swing, 3, [], []) == "stayed" and stood(swing, 400, [], []) == 240, "it stood there, and nothing took it away"
    held = day((9, 8.9, 10.5), (13, 12.9, 14), late=2_500)[0][9]
    assert set(held["left first", 250]) == {"the old place"}, "it waits no longer than SETTLE"
    rules([slow])
    show(day((9, 8.9, 10.5), (10.5, 10.4, 12), (12, 11.9, 13)))
    by_cause(day((9, 8.9, 10.5), (12, 11.9, 13)))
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
    every = count(ot.need(sorted((one for name in args.files for one in ot.messages(name, (STEP, sp.ACT)) if since <= one[0] <= until), key=lambda one: one[0]), ot.GAZE, ot.JOINTS, ot.MIND, STEP))
    show(every)
    by_cause(every)
    begins(every)
    rules(every)


if __name__ == "__main__":
    main()
