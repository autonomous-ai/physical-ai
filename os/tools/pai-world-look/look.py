"""pai.world on a real robot, reading only: which fields it tells, which are "unknown", how steady that is.

It reads world/state (as it is, and through pai.world), setup/language, setup/zone, setup/voice, apps/installed,
apps/tools and apps/context. It asks the robot to do nothing and writes no file. It prints names of FIELDS, kinds,
counts and times: no value of a person, no word, no name, no place.
"""

import logging
import sys
import time

import pai

# The bridge's own status lines would come out here too, and a line of those could hold a word.
logging.getLogger("pai").disabled = True

host, seconds = sys.argv[1], float(sys.argv[2])
if not 5 <= seconds <= 120:
    sys.exit("between 5 and 120 seconds")
U = "unknown"


def kind(v):
    if v == U:
        return U
    if v is None:
        return "none"
    if isinstance(v, bool):
        return "yes/no"
    if isinstance(v, (int, float)):
        return "number"
    if isinstance(v, str):
        return "a word (not shown)"
    return "a list" if isinstance(v, list) else "group"


def main():
    with pai.connect(host, timeout=8) as robot:
        raw, came = {}, []

        def take(state):  # kept in memory alone, the newest 200
            came.append(time.monotonic())
            raw[state.get("seq")] = state
            if len(raw) > 200:
                raw.pop(next(iter(raw)))

        listening = robot.subscribe("world/state", take)
        t = time.monotonic()
        first = robot.world.now()
        a = time.monotonic() - t
        t = time.monotonic()
        robot.world.now()
        b = time.monotonic() - t
        print(
            f"1. now(): the first after {a * 1000:.0f} ms, the next after {b * 1000:.1f} ms; fields {len(first)}, all unknown: {all(v == U for k, v in first.items())}"
        )
        time.sleep(1.5)
        newest = raw[max(raw)] if raw else {}
        has_list = isinstance(newest.get("unknown"), list)
        print("2. the robot names what it can't tell (0.607):", "yes" if has_list else "NO, this build doesn't")
        me, can, apps = robot.world.me(), robot.world.can(), robot.world.apps()
        print("3. me():", {k: kind(v) for k, v in me.items()}, "| can():", {k: kind(v) for k, v in can.items()}, "| apps():", kind(apps))
        print("   closed, all unknown:", [robot.world.known(), robot.world.today(), robot.world.happened()] == [U] * 3)
        n = same = unmatched = 0
        wrong = {}
        was = {}
        turns = {}
        dark = {}
        silent = 0
        began = last = time.monotonic()
        for now in robot.world.listen(seconds=seconds):
            n += 1
            at = time.monotonic()
            names = {k for k, v in now.items() if v == U and k != U}
            for k in was.get("names", ()):
                dark[k] = dark.get(k, 0.0) + at - last
            if "names" in was:
                for k in was["names"] ^ names:
                    turns[k] = turns.get(k, 0) + 1
            was["names"], last = names, at
            if now["seq"] == U:
                silent += 1
                continue
            state = raw.get(now["seq"])
            if state is None:
                time.sleep(0.05)
                state = raw.get(now["seq"])
            if state is None:
                unmatched += 1
                continue
            listed = set(state.get("unknown") or ())
            bad = {k for k in listed if now.get(k) != U} | {k for k, v in state.items() if k != "unknown" and k not in listed and now.get(k) != v}
            for k in bad:
                wrong[k] = wrong.get(k, 0) + 1
            same += not bad
        for k in was.get("names", ()):
            dark[k] = dark.get(k, 0.0) + time.monotonic() - last
        took = time.monotonic() - began
        listening.close()
        gaps = [y - x for x, y in zip(came, came[1:])]
        print(
            f"4. {took:.0f} s of listen(): {n} moments, {same} the same as the robot's own, wrong: {wrong or 'none'}, not compared {unmatched}, silences {silent}"
        )
        print(
            f"5. world/state came {len(came)} times, the longest wait between two {max(gaps, default=0):.2f} s, over 1.5 s: {sum(g > 1.5 for g in gaps)}, over 3 s: {sum(g > 3 for g in gaps)}"
        )
        print(
            "6. unknown, share of the time and how often it turned:",
            {k: f"{100 * s / took:.0f} %, {turns.get(k, 0)}" for k, s in sorted(dark.items())} or "none",
        )
        other = {k: kind(v) for k, v in first.items() if v != U and k != U}
        print("7. told at the first look:", other)


try:
    main()
    print("END: read only, the connection is closed.")
except KeyboardInterrupt:
    print("STOPPED by hand; the connection is closed.")
except Exception as e:  # the message could hold more than a field's name
    print("FAILED:", type(e).__name__, "| nothing was asked of the robot")
    sys.exit(1)
