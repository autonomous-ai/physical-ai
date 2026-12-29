#!/usr/bin/env python3
"""The thinking names a thing, and its head goes there without any act. Has the next thought seen where it looks, or still the picture from before? (Quiet on #13165, 29 Dec: "that's no act, and nobody tells its end".)
No model, no picture, no word, no name of a thing.

    seen_what_it_attends.py [--day YYYY-MM-DD] --from HH:MM --to HH:MM FILE...      with body/gaze_command, body/joint_states, thought/step, mind/state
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

Bar, set before the first run, and Quiet's own for the looks by an act: the first thought saw it in **at least half,** over ten looks and more. Missed: it thinks on with the old picture while its head is already elsewhere, and that is older than the pause.
"""
import argparse, bisect, datetime, pathlib, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import same_place_alone as sp  # noqa: E402

ot, STEP, WITHIN, SOON, BEHIND = sp.ot, "thought/step", 5_000, 60_000, 60
APART = (250, 333, 600)       # following somebody, as Reviewer 5 has it, nobody there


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
    for at, topic, body in rows:
        if topic == ot.JOINTS:
            pose = dict(zip(body.get("name") or [], body.get("position") or []))
            if {"base_yaw", *sp.ARM} <= pose.keys():
                poses.append((at, pose))
        elif topic == ot.GAZE:
            now = (body.get("thing") or {}).get("look")
            if now is not None and now != look:
                looks.append((at, name != had, since))
                had = name
            look = now if now is not None else look
        elif topic == ot.MIND and body.get("at_us"):
            said = body.get("attends") or {}
            if said.get("to") == "thing" and said.get("step") != name:
                name, since = said.get("step"), at
            ahead = at - body["at_us"] / 1000       # said as it is stamped; the newest, as the clock begins anew with each start of the lamp
        elif topic == STEP and ahead is not None and body.get("at_us"):
            seen = body.get("seen_at_us")
            steps.append((body["at_us"] / 1000 + ahead, seen / 1000 + ahead if seen else None, body.get("cause")))
    steps.sort(key=lambda one: one[0])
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
        out.append((arrived - sent, first, its[saw[0]][0] - sent if saw else None, saw[0] if saw else len(its), new, early, by, left, too_early(sent, way)))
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


def by_cause(every):
    print("\n| the first thought of all, by what began it: had seen it | the clock | something that happened | not said |\n|---|---:|---:|---:|")
    for name, new in (("behind a new name, from the name on", True), ("the same name, from the sending on", False)):
        its = [one[6] for one in every if one[4] is new and one[6]]
        print(f"| {name} | " + " | ".join(f"{sum(saw for cause, saw in its if cause == by)} of {sum(cause == by for cause, _ in its)}" for by in ("clock", "change", "not said")) + " |")
    clock = [one[6][1] for one in every if one[4] and one[6] and one[6][0] == "clock"]
    print("\n- of the clock's, behind a new name · bar 9 of 10: " + ("too few to say" if len(clock) < 10 else "held" if sum(clock) * 10 >= len(clock) * 9 else "**missed**"))


def test():
    s, names = 1000, ["base_yaw", *sp.ARM]

    def day(*steps, late=0, turn=0.5, restart=0, named=8_000, cause="clock"):
        """Sent at 10 s, there by 11 s; `steps`: began, picture taken, ended (s)."""
        yaw = lambda at: turn * min(max((at - 10 * s - late) / s, 0), 1)  # noqa: E731
        rows = [(at, ot.JOINTS, {"name": names, "position": [yaw(at), 0.0, 0.0, 0.0, 0.0]}) for at in range(0, 40 * s, 80)]
        rows += [(at, ot.MIND, {"at_us": (at - restart + 7_000) * 1000, "attends": {"to": "thing", "step": "s-1" if at < named else "s-2"}}) for at in range(0, 40 * s, 1000)] + [(1 * s, ot.GAZE, {"thing": {"look": 1}}), (10 * s, ot.GAZE, {"thing": {"look": 2}}), (12 * s, ot.GAZE, {"thing": {"look": 2}})]
        rows += [(ended * s, STEP, {"at_us": int((began * s - restart + 7_000) * 1000), "cause": cause, "seen_at_us": None if seen is None else int((seen * s - restart + 7_000) * 1000)}) for began, seen, ended in steps]
        return count(sorted(rows, key=lambda row: row[0]))
    (way, first, until, before, new, early, by, left, leaks), = day((9, 8.9, 10.5), (10.5, 10.4, 12), (12, 11.9, 13))
    assert (first, until, before) == ("an older picture", 2_000, 1) and 700 <= way <= 1_000, (way, first, until, before)
    assert day((12, 11.5, 13))[0][1:4] == ("saw it", 2_000, 0) and day((12, None, 13), (13, 12.9, 14))[0][1:4] == ("no picture", 3_000, 1)
    assert day((10.5, 10.4, 12))[0][1:4] == ("an older picture", None, 1)
    assert (new, early, by) == (True, 1, ("clock", False)), "one began at 9 s, named at 8, sent at 10"
    assert day((9, 8.9, 10.5), (12, 11.9, 13), named=99_000)[0][4:7] == (False, 0, ("clock", True))
    assert day((8, 7.9, 9.9), (12, 11.9, 13))[0][6] == ("clock", False), "it begins in the breath in which the name is said"
    assert day((12, 11.9, 13), cause="change")[0][6] == ("change", True)
    assert day((12, 11.5, 13), turn=0.05) == [], "it stood there already"
    assert day((12, 11.5, 13), restart=3 * s)[0][1] == "saw it"
    assert left <= 400 and leaks[600] == 0, (left, leaks)
    slow = day((9, 8.9, 10.5), (13, 12.9, 14), late=800)[0]
    # A pair is too early when its second picture is still from before it left, and with 0.6 s between them no pair fits into the turn itself.
    assert slow[7] > 800 and slow[8] == {250: 10, 333: 10, 600: sum(60 * n + 600 < slow[7] for n in range(10))} and 0 < slow[8][600] < 10, slow[7:]
    begins([slow])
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
    every = count(sorted((one for name in args.files for one in ot.messages(name, (STEP,)) if since <= one[0] <= until), key=lambda one: one[0]))
    show(every)
    by_cause(every)
    begins(every)


if __name__ == "__main__":
    main()
