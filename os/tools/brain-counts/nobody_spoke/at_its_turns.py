#!/usr/bin/env python3
"""Lines the ear began while the lamp itself was turning, with nobody there: how many are still somebody to the lamp two seconds after they were over?

    python3 -B -I at_its_turns.py [--from HH:MM] [--to HH:MM] RUN...   |   at_its_turns.py --try

RUN as for nobody_spoke.py. It wants hearing/line, world/state and body/joint_states. No model, no sound; it prints counts and clocks, and no word.

At its turn: a joint was over 5 degrees a second in the half second before the line began. Still somebody: `world/state`, looked at from two seconds after the line was over,
says that somebody last spoke in that line. If another has spoken since, that can't be seen, and the line stands apart. Use it on an hour in which nobody was in the room:
a person's line is right to be somebody.

The bar, written before any run (29 Dec, 5:56): of the lines at its own turn at most 1 in 5 is still somebody. Under ten such lines the hour says nothing either way."""
import argparse, bisect, math, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import nobody_spoke as N

N.TOPICS = ("hearing/line", "world/state", "body/joint_states")
FAST = math.radians(5)
AFTER_MS = 2000


def count(all_rows, say=print):
    lines, spoke, moved, late = {}, [], [], None
    for at, topic, body in sorted(all_rows, key=lambda row: row[0]):
        if topic == "body/joint_states":
            if max(map(abs, body.get("velocity") or [0])) > FAST:
                moved.append(at)
        elif topic == "world/state":
            ago = (body.get("heard") or {}).get("spoke_ms_ago")
            spoke.append((at, None if ago is None else at - ago))
        elif body.get("line") and body.get("start_us"):
            began = body["start_us"] / 1000
            # The lamp's clock against the wall's, by the line that was told soonest after it began: some 0.2 s too late at most.
            late = at - began if late is None else min(late, at - began)
            one = lines.setdefault(body["line"], {"began": began})
            if body.get("final"):
                one.setdefault("over", at)
                one["words"] = one.get("words") or bool(body.get("words"))
    looks = [at for at, _ in spoke]
    found = {True: [], False: []}
    for one in lines.values():
        if not one.get("words") or "over" not in one:
            continue
        began = one["began"] + late
        n = bisect.bisect_left(moved, began - 700)
        turning = n < len(moved) and moved[n] <= began + 100
        n = bisect.bisect_left(looks, one["over"] + AFTER_MS)
        when = spoke[n][1] if n < len(spoke) and spoke[n][0] <= one["over"] + AFTER_MS + 3000 else "not told"
        how = "not told" if when == "not told" else "nobody" if when is None or when < began - 500 else "somebody" if when <= one["over"] + 700 else "another since"
        found[turning].append((one["over"], how))
    for turning, name in ((True, "begun at its own turn"), (False, "begun while it stood")):
        those = found[turning]
        of = lambda how: [at for at, one in those if one == how]
        still = of("somebody")
        say(f"lines with words, {name}: {len(those)}; two seconds later still somebody {len(still)}, nobody {len(of('nobody'))}, another spoke since {len(of('another since'))}, not told {len(of('not told'))}" + (": " + ", ".join(map(N.clock, still[:12])) if turning and still else ""))
    return [[sum(one == how for _, one in found[turning]) for how in ("somebody", "nobody", "another since")] for turning in (True, False)]


def trying():
    t0, day = 1_798_500_000_000, []
    for n, (turns, nobody) in enumerate(((True, True), (True, False), (False, False), (False, True))):
        at = t0 + n * 20_000
        day += [(at - 300, "body/joint_states", {"velocity": [0.0, 0.5 if turns else 0.01]})]
        day += [(at + 200 + n, "hearing/line", {"line": f"l{n}", "start_us": (at - t0) * 1000 + 7_000_000}), (at + 1000, "hearing/line", {"line": f"l{n}", "start_us": (at - t0) * 1000 + 7_000_000, "final": True, "words": "x"})]
        day += [(at + 1000 + k * 1000, "world/state", {"heard": {} if nobody and k > 1 else {"spoke_ms_ago": k * 1000}}) for k in range(6)]
    got = count(day, lambda *_: None)
    assert got == [[1, 1, 0], [1, 1, 0]], got
    print("ok")


if __name__ == "__main__":
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("runs", nargs="*"); ask.add_argument("--from", dest="since", default="00:00"); ask.add_argument("--to", dest="until", default="24:00"); ask.add_argument("--try", dest="trying", action="store_true")
    given = ask.parse_args()
    if given.trying:
        trying(); sys.exit()
    within = lambda now: given.since <= now < given.until if given.since <= given.until else now >= given.since or now < given.until
    count(row for row in N.rows(given.runs) if within(N.clock(row[0])[:5]))
