#!/usr/bin/env python3
"""The lamp turns, and then somebody "looks at it": why does the head's word go from no to yes without their eyes being read? Out of the bus's record, no model; no name and no id printed.
topics: humans/faces/tracked attention/focus body/joint_states world/state

    why_it_says_yes.py --day 2026-12-30 --from 14:40 --to 15:35 BUS…
    why_it_says_yes.py --test

Three things may do it (the laptop team's, blue, 8216536443 on #13196), and the look just before, of the same face within 2 s, tells them apart. The eyes say yes to a head turned as far as `allowed_deg` (`facing.rs`): 60 degrees in the middle of the picture, more towards an edge, 90 from five eighths of the way on.
- *not measured before*: there was a face and no word on its head: too narrow (under 0.075 of the picture), or marks outside of it
- *the place alone*: turned as before it counts where it lies now, and turned as now it wouldn't have where it lay
- *the turn alone*: the other way round. A second look at the next 2 s: *it went back*, the turn is nearer to the one before again, so a picture jumped; or *it stayed*, so the head did turn, or is seen from elsewhere
- *either would do*, or only both together
Beside them, as they are no such change: *a new face*, and *the eyes had spoken*, whom "a no of the eyes stands" takes care of.

**By the lamp's own move:** how often an hour it comes within a second of one (2 degrees and more in any joint) and how often in the time without.
**Bars, set before any run,** over at least 100 changes: blue's three, *not measured before*, *the place* and *the turn that went back*: one with half of them and more is *the cause*. A row *hangs on the lamp's move* if it came 20 times and more, and at least twice as often an hour with one as without. **What it can't say:** whether the picture was blurred, only that the turn came back."""
import argparse
import bisect
import collections
import datetime
import statistics
import sys

import glances as gl
import one_thing as ot

NARROW, WIDE, EDGE = 0.075, 60.0, 1.8
CHANGES = ("not measured before, too narrow", "not measured before, else", "the place alone", "the turn alone, and it went back", "the turn alone, and it stayed", "the turn alone, not seen again", "either would do", "only both together")
THREE = {"it couldn't be measured before": CHANGES[:2], "the place in the picture": CHANGES[2:3], "a turn that went back": CHANGES[3:4]}
ASIDE = ("a new face", "the eyes had spoken")
AFTER = 2_000


def look(face):
    middle = abs((face["xmin"] + face["xmax"]) - 1)
    yaw = face.get("yaw")
    return {"turn": abs(yaw) * 57.2958 if isinstance(yaw, (int, float)) else None, "allowed": min(90.0, WIDE * (1 + (EDGE - 1) * min(1.0, middle))), "wide": face["xmax"] - face["xmin"], "facing": face.get("facing")}


def why(before, now, later):
    """Which of CHANGES made a no, or no word, into a yes. `later`: the turns of the next looks."""
    if before["facing"] is None or before["turn"] is None:
        return CHANGES[0] if before["wide"] < NARROW else CHANGES[1]
    place, turn = before["turn"] <= now["allowed"], now["turn"] <= before["allowed"]
    if place and turn:
        return CHANGES[6]
    if not place and not turn:
        return CHANGES[7]
    if place:
        return CHANGES[2]
    if not later:
        return CHANGES[5]
    after = statistics.median(later)
    return CHANGES[3] if abs(after - before["turn"]) < abs(after - now["turn"]) else CHANGES[4]


def yeses(rows):
    """[(when, why)] of each glance whose yes was the head's"""
    looks = collections.defaultdict(list)
    for at, topic, body in rows:
        if topic == gl.FACES:
            for face in body.get("faces") or []:
                looks[face["id"]].append((at, look(face)))
    out = []
    for one in gl.glances(rows):
        if one["way"] != "head":
            continue
        its = looks[one["id"]]
        n = bisect.bisect_left([at for at, _ in its], one["from"])
        if one["begins"] == gl.BEGINS[3] or n == 0:
            out.append((one["from"], ASIDE[0]))
        elif one["begins"] == gl.BEGINS[1]:
            out.append((one["from"], ASIDE[1]))
        else:
            later = [seen["turn"] for at, seen in its[n + 1:] if at <= one["from"] + AFTER and seen["turn"] is not None]
            out.append((one["from"], why(its[n - 1][1], its[n][1], later)))
    return out


def tell(rows, hours):
    found, own = yeses(rows), gl.moves(rows)
    if not own:
        print("**The lamp moved not once here: nothing can be said of its moves.**")
        return None
    end = rows[-1][0]
    moving = sum(min(b - a, 1_000) for a, b in zip(own, own[1:] + [end])) / 3_600_000
    still = max(hours - moving, 1e-9)

    def near(at):
        n = bisect.bisect_right(own, at)
        return n > 0 and at - own[n - 1] <= 1_000
    print(f"{len(found)} glances by the head's word alone in {hours:.2f} h, {100 * moving / hours:.0f} of 100 of it within a second of the lamp's own move\n\n| why it was a yes now | times | of 100 changes | an hour, with a move of its own | an hour, without | |\n|---|---:|---:|---:|---:|---|")
    changes = sum(name in CHANGES for _, name in found)
    said = {}
    for name in (*CHANGES, *ASIDE):
        its = [near(at) for at, one in found if one == name]
        with_it, without = sum(its), len(its) - sum(its)
        hangs = None if len(its) < 20 else with_it / moving >= 2 * without / still
        said[name] = hangs
        words = {None: [], True: ["hangs on its own move"], False: ["not on its own move"]}[hangs]
        print(f"| {name} | {len(its)} | " + (f"{100 * len(its) / changes:.0f}" if name in CHANGES and changes else "–") + f" | {with_it / moving:.0f} | {without / still:.0f} | {', '.join(words)} |")
    of = {name: sum(one in kinds for _, one in found) for name, kinds in THREE.items()}
    cause = next((name for name, n in of.items() if 2 * n >= changes), None) if changes >= 100 else None
    print(f"\n- {changes} changes: " + " · ".join(f"{name} {n}" for name, n in of.items()) + " · **" + ("too few to say" if changes < 100 else f"the cause: {cause}" if cause else "none of the three has half") + "**")
    return cause, said


def test():
    def seen(turn, middle=0.0, wide=0.2, facing=None):
        centre = 0.5 + middle / 2
        face = {"id": "a", "xmin": centre - wide / 2, "xmax": centre + wide / 2, "yaw": None if turn is None else turn / 57.2958}
        allowed = look(face)["allowed"]
        return {**face, "facing": None if turn is None else turn <= allowed if facing is None else facing}
    assert look(seen(10, 0.5))["allowed"] == 84 and look(seen(10, 1.0))["allowed"] == 90
    as_is = lambda *one, **more: look(seen(*one, **more))  # noqa: E731
    assert why(as_is(None, wide=0.05), as_is(40), []) == CHANGES[0] and why(as_is(None), as_is(40), []) == CHANGES[1]
    assert why(as_is(70), as_is(70, 0.5), [70]) == CHANGES[2]
    assert why(as_is(70), as_is(40), [69, 71]) == CHANGES[3] and why(as_is(70), as_is(40), [38, 41]) == CHANGES[4] and why(as_is(70), as_is(40), []) == CHANGES[5]
    assert why(as_is(70), as_is(50, 0.5), [50]) == CHANGES[6] and why(as_is(88), as_is(80, 0.5), [80]) == CHANGES[7]
    # Two hours: each 30 s the lamp turns, and somebody who sits half turned lies farther out in the picture for a second and counts.
    rows = []
    for n in range(240):
        at = 30_000 * n
        rows += [(at + 100 * k, ot.JOINTS, {"position": [0.01 * k if k < 10 else 0.1]}) for k in range(12)]
        rows += [(at + 250 * k, gl.FACES, {"faces": [seen(70, 0.6 if 2 <= k < 6 else 0.0)]}) for k in range(120)]
    rows.sort(key=lambda one: one[0])
    cause, said = tell(rows, 2.0)
    assert cause == "the place in the picture" and said["the place alone"] is True and said["a new face"] is None, (cause, said)
    still = [(at + 15_000 * (topic == gl.FACES), topic, body) for at, topic, body in rows]
    assert tell(sorted(still, key=lambda one: one[0]), 2.0)[1]["the place alone"] is False
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--day")
    given.add_argument("--from", dest="begin")
    given.add_argument("--to")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    zone = datetime.timezone(datetime.timedelta(hours=7))
    since, until = (datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=zone).timestamp() * 1000 for clock in (given.begin, given.to))
    rows = ot.need(sorted((one for name in given.files for one in ot.messages(name, (gl.FACES,)) if since <= one[0] <= until), key=lambda one: one[0]), gl.FACES, ot.JOINTS)
    tell(rows, (rows[-1][0] - rows[0][0]) / 3_600_000)


if __name__ == "__main__":
    sys.exit(main())
