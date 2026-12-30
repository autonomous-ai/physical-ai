#!/usr/bin/env python3
"""What of the air and the light turned in a recorded hour, and why: for the door of `pai-thought` (#13196).

    what_turned.py HOUR.jsonl...                  how often each part turned, by three rules
    what_turned.py HOUR.jsonl --steady OUT.jsonl  the same hour with the air as `pai-world` tells it since 30 December
    what_turned.py --test

HOUR is the replay's own: one JSON a line, {"t": topic, "at": ms, "b": body}. Nobody's words are in what it prints.

every turn    each time the part says something else, "can't tell" and the lamp's own light among it
known turns   from one known state to another known one: what the waits of `waits.rs` count
steady turns  the same, once a reading has to be past its mark by more than the sensor may be off (`still_feels` in
              `pai-world`; no build had it in the hours recorded before that). For the dust it is a trial, in no program
"""
import json
import sys

CO2_OFF = 100           # As `CO2_OFF_PPM` in `os/crates/world/src/view.rs`.
FEELS = ["fresh", "fine", "stuffy", "very_stuffy"]
DUSTY_ABOVE, DUST_OFF = 35.0, 5.0   # The mark as in `air.rs`; Sensirion's page: 5 off, up to 100.
PARTS = ["how it feels", "dust", "dark in the picture", "the person's own light"]


def of_co2(ppm):
    return 0 if ppm < 800 else 1 if ppm < 1200 else 2 if ppm < 2000 else 3


def still_feels(felt, air):
    """`felt` and what comes back are names, as in `pai-world`."""
    feel, ppm = air.get("feel"), air.get("co2_ppm")
    if feel not in FEELS or felt not in FEELS or ppm is None:
        return feel
    now, was, may = FEELS.index(feel), FEELS.index(felt), of_co2(ppm + CO2_OFF)
    return feel if min(was, may) <= now else felt if was <= may else FEELS[may]


def still_dusty(was, air):
    dust, much = air.get("dust"), air.get("pm2_5_ug_m3")
    return "dusty" if was == "dusty" and dust == "not_elevated" and much is not None and much > DUSTY_ABOVE - DUST_OFF else dust


def parts(world):
    """Each part as it stands: (what it says, whether that is known)."""
    air = world.get("air") or {}
    dark = ((world.get("seen") or {}).get("light") or {}).get("dark")
    light = (world.get("self") or {}).get("light") or {}
    whose = light.get("whose")
    theirs = json.dumps([light.get("on"), light.get("colour"), light.get("level")])
    feel, dust = air.get("feel"), air.get("dust")
    return [(feel, feel in FEELS), (dust, dust is not None), (dark, dark is not None),
            (theirs if whose == "person" else whose, whose == "person")]


def read(path):
    with open(path, encoding="utf-8") as lines:
        for line in lines:
            if line.strip():
                yield json.loads(line)


def turned(rows):
    """For each part its turns by the three rules, and which they were; and how long the hour is."""
    every, known, steady = ([0] * 4 for _ in range(3))
    kinds = [{} for _ in PARTS]
    said, was, held = [None] * 4, [None] * 4, [None] * 4
    times = []
    for row in rows:
        if row.get("t") != "world/state":
            continue
        times.append(row["at"])
        air = row["b"].get("air") or {}
        smooth = [still_feels(held[0], air), still_dusty(held[1], air), None, None]
        for n, (now, is_known) in enumerate(parts(row["b"])):
            every[n] += len(times) > 1 and now != said[n]
            said[n] = now
            if not is_known:
                continue
            if was[n] is not None and now != was[n]:
                known[n] += 1
                kind = "another of theirs" if n == 3 else f"{was[n]} > {now}"
                kinds[n][kind] = kinds[n].get(kind, 0) + 1
            was[n] = now
            now = now if n > 1 else smooth[n]
            steady[n] += held[n] is not None and now != held[n]
            held[n] = now
    return every, known, steady, kinds, (max(times) - min(times)) / 3_600_000 if times else 0


def steadied(rows):
    felt = None
    for row in rows:
        air = row["b"].get("air") if row.get("t") == "world/state" else None
        if air and air.get("feel") in FEELS:
            felt = air["feel"] = still_feels(felt, air)
        yield row


def show(path):
    every, known, steady, kinds, hours = turned(read(path))
    print(f"{hours * 60:.0f} min of world/state" if hours else "no world/state: nothing can be said")
    print("| part | every turn | known turns | steady turns | which known ones |\n|---|---:|---:|---:|---|")
    for n, part in enumerate(PARTS):
        most = ", ".join(f"{kind} {many}" for kind, many in sorted(kinds[n].items(), key=lambda one: -one[1])[:4])
        print(f"| {part} | {every[n]} | {known[n]} | {steady[n]} | {most} |")


def test():
    def world(feel=None, ppm=None, dust=None, pm=None, dark=None, whose=None, level=1):
        air = {"feel": feel, "co2_ppm": ppm, "dust": dust, "pm2_5_ug_m3": pm}
        return {"t": "world/state", "at": 0, "b": {
            "air": air, "seen": {"light": {"dark": dark}}, "self": {"light": {"whose": whose, "level": level}}}}

    def counts(worlds):
        return [list(one) for one in zip(*turned(worlds)[:3])]
    hovering = [world("stuffy" if n % 2 else "very_stuffy", 1990 if n % 2 else 2010) for n in range(10)]
    assert counts(hovering)[0] == [9, 9, 0]
    assert counts([world("fresh", 700), world("unknown"), world("fresh", 700), world("stuffy", 1300)])[0] == [3, 1, 1]
    assert counts([world("very_stuffy", 2010), world("fine", 1000)])[0] == [1, 1, 1], "a window is opened"
    assert counts([world(dust="dusty" if n % 2 else "not_elevated", pm=36 if n % 2 else 34) for n in range(6)])[1] == [5, 5, 1]
    assert counts([world(dark=False), world(), world(dark=False), world(dark=True)])[2] == [3, 1, 1]
    seen = [world(whose="person"), world(whose="mood"), world(whose="person"), world(whose="person", level=9)]
    assert counts(seen)[3] == [3, 1, 1]
    assert {row["b"]["air"]["feel"] for row in steadied(hovering)} == {"very_stuffy"}
    # As `still_feels` has it: worse at once, better only past the mark by 100.
    for felt, ppm, wanted in [("fine", 1200, "stuffy"), ("stuffy", 1150, "stuffy"), ("stuffy", 1099, "fine"),
                              ("very_stuffy", 1150, "stuffy"), ("unknown", 900, "fine"), ("fresh", 2500, "very_stuffy")]:
        assert still_feels(felt, {"feel": FEELS[of_co2(ppm)], "co2_ppm": ppm}) == wanted, (felt, ppm)
    print("ok")


def main(args):
    if args == ["--test"]:
        return test()
    out = None
    if "--steady" in args:
        at = args.index("--steady")
        out = args[at + 1]
        args = args[:at] + args[at + 2:]
    if not args or out and (len(args) != 1 or out == args[0]):
        sys.exit(__doc__)
    if out:
        with open(out, "w", encoding="utf-8") as to:
            to.writelines(json.dumps(row, ensure_ascii=False) + "\n" for row in steadied(read(args[0])))
        args = [args[0], out]
    for path in args:
        show(path)


if __name__ == "__main__":
    main(sys.argv[1:])
