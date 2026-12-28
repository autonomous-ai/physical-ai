#!/usr/bin/env python3
"""Is what the lamp says of its air right, over a whole recording? No model, no lamp, no word of anybody's; nothing is written.

    python3 -B air_day.py [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] FILE_OR_FOLDER...
    python3 -B air_day.py --test

FILE: the bus, {"t", "at", "b"} a line, packed or not; topics: air/state, world/state, act/progress, act/request.
- **Its own word:** `feel` and `dust` against the numbers beside them, by the marks of `os/docs/air.md`, written down here once more.
- **What a sensor can't truly say:** carbon dioxide under 380 ppm, which is less than the air outside has; a step of 300 ppm or more from one reading to the next, five
  seconds; the same carbon dioxide *and* dust to the last figure for ten minutes.
- **What the rest of the lamp hears of it:** `world/state` has the newest reading's `feel` or the one before it, or says that it has none.
- **What comes of it:** each time the air turned stuffy or dusty and stayed so for ten minutes, and whether the lamp began its skill for it within the hour.
Not a comparison with a meter: whether 1,300 ppm were 1,300 nobody can tell from this. Temperature and damp are those inside the warm base; they are printed to show just that.
Bars, set before the run: 99 of 100 readings right by all of the first two; none missing for more than 30 s while it runs; the world right in 99 of 100."""
import argparse
import bisect
import collections
import datetime
import gzip
import json
import os
import sys

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("air/state", "world/state", "act/progress", "act/request")


def rows(files):
    for file in files:
        with open(file, "rb") as plain:
            packed = plain.read(2) == b"\x1f\x8b"
        with (gzip.open if packed else open)(file, "rt", errors="replace") as lines:
            try:
                for text in lines:
                    if any(topic in text for topic in TOPICS):
                        try:
                            row = json.loads(text)
                        except ValueError:
                            continue
                        if row.get("t") in TOPICS and isinstance(row.get("b"), dict):
                            yield row
            except EOFError:
                continue


def feel(ppm):
    return "unknown" if ppm is None else "fresh" if ppm < 800 else "fine" if ppm < 1200 else "stuffy" if ppm < 2000 else "very_stuffy"


def dust(pm):
    return None if pm is None else "dusty" if pm > 35 else "not_elevated"


def judge(air):
    """Each reading, in order: (at, body), with what is wrong with it."""
    wrong, same, before = [], None, None
    for at, one in air:
        why = []
        ppm, pm = one.get("co2_ppm"), one.get("pm2_5")
        if one.get("feel") != feel(ppm):
            why.append("its word for the air isn't its number's")
        if one.get("dust") != dust(pm):
            why.append("its word for the dust isn't its number's")
        if ppm is not None and ppm < 380:
            why.append("less than the air outside has")
        if before and ppm is not None and before[1] is not None and at - before[0] < 8_000 and abs(ppm - before[1]) >= 300:
            why.append("a step no room makes")
        if same and same[1] == (ppm, pm) and ppm is not None:
            if at - same[0] >= 600_000:
                why.append("the same for ten minutes")
        else:
            same = (at, (ppm, pm))
        before = (at, ppm)
        wrong.append(why)
    return wrong


def spells(air, is_so):
    """When it became so and stayed so for ten minutes; a moment of under two minutes that it isn't doesn't end it."""
    found, since, last = [], None, None
    for at, one in air:
        if is_so(one):
            if since is None or at - last > 120_000:
                since = at
            last = at
            if at - since >= 600_000 and (not found or found[-1] != since):
                found.append(since)
    return found


def show(all_rows, begin=0, end=float("inf")):
    air, world, began = [], [], []
    for row in all_rows:
        at, body = row["at"], row["b"]
        if not begin <= at < end:
            continue
        if row["t"] == "air/state":
            air.append((at, body))
        elif row["t"] == "world/state":
            world.append((at, body.get("air")))
        else:
            text = json.dumps(body)
            began += [(at, name) for name in ("stuffy-air", "smoky-air") if name in text]
    air.sort(key=lambda one: one[0])
    if not air:
        sys.exit("no air/state in it")
    wrong = judge(air)
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%d %b %H:%M")
    kinds = collections.defaultdict(collections.Counter)
    for (_, one), why in zip(air, wrong):
        for kind in (feel(one.get("co2_ppm")), dust(one.get("pm2_5")) or "dust not known"):
            kinds[kind]["right" if not why else "wrong"] += 1
    right = sum(not why for why in wrong)
    print(f"{len(air)} readings, {clock(air[0][0])} to {clock(air[-1][0])}. **Right: {right}, {100 * right / len(air):.2f} of 100**\n")
    print("| the air was | right | wrong |\n|---|---:|---:|")
    for kind, n in kinds.items():
        print(f"| {kind} | {n['right']} | {n['wrong']} |")
    for why, n in collections.Counter(why for each in wrong for why in each).most_common():
        print(f"- {why}: {n}")
    gaps = sorted(((b[0] - a[0]) / 1000 for a, b in zip(air, air[1:])), reverse=True)
    print(f"\nBetween two readings: {gaps[len(gaps) // 2]:.1f} s in the middle; longer than 30 s {sum(gap > 30 for gap in gaps)} times, the longest {gaps[0]:.0f} s." if gaps else "")
    for name, field, unit in (("carbon dioxide", "co2_ppm", "ppm"), ("fine dust", "pm2_5", "µg/m³"), ("inside the base", "temperature", "°C"), ("inside the base", "humidity", "% damp")):
        its = sorted(one[field] for _, one in air if one.get(field) is not None)
        if its:
            print(f"- {name}: {its[0]:.0f} to {its[-1]:.0f} {unit}, {its[len(its) // 2]:.0f} in the middle; {len(its)} readings have it")
    times, seen = [at for at, _ in air], collections.Counter()
    for at, told in world:
        i = bisect.bisect_right(times, at) - 1
        if i < 0 or at - times[i] > 15_000:
            continue
        near = {one.get("feel") for _, one in air[max(i - 1, 0):i + 2]}
        seen["says nothing of it" if not told else "right" if told.get("feel") in near else "another word"] += 1
    if seen:
        print(f"\nThe world, with a reading of the last 15 s: " + ", ".join(f"{how} {n}" for how, n in seen.items()))
    for what, is_so in (("stuffy", lambda one: one.get("feel") in ("stuffy", "very_stuffy")), ("dusty", lambda one: one.get("dust") == "dusty")):
        each = spells(air, is_so)
        after = [next(((at - since) / 60_000 for at, name in sorted(began) if name == "stuffy-air" and 0 <= at - since < 3_600_000), None) for since in each]
        print(f"- turned {what} and stayed so: {len(each)} times; its skill began within the hour in {sum(one is not None for one in after)}" + "".join(f" · {clock(since)}: {'nothing' if one is None else f'after {one:.0f} min'}" for since, one in zip(each, after)))
    return right, len(air), wrong


def test():
    at = lambda n: 5_000 * n
    body = lambda ppm, pm, **more: {"co2_ppm": ppm, "pm2_5": pm, "feel": feel(ppm), "dust": dust(pm), "temperature": 40.0, "humidity": 20.0, **more}
    made = [body(700, 10.0), body(702, 36.0), body(1100, 5.0), body(1102, 5.0, feel="fresh"), body(370, 5.0), body(None, None)]
    made += [body(1300 + n % 3, 40.0) for n in range(130)] + [body(500, 9.0)] * 125
    air = [{"t": "air/state", "at": at(n), "b": one} for n, one in enumerate(made)]
    world = [{"t": "world/state", "at": at(3), "b": {"air": {"feel": "fresh"}}}, {"t": "world/state", "at": at(20), "b": {"air": {"feel": "fresh"}}}, {"t": "world/state", "at": at(21), "b": {}}]
    skill = [{"t": "act/progress", "at": at(60), "b": {"by": "skill:stuffy-air"}}]
    _, count, wrong = show([*air, *world, *skill])
    assert count == len(made) and wrong[:2] == [[], []] and wrong[2] == ["a step no room makes"], wrong[:6]
    assert wrong[3] == ["its word for the air isn't its number's"] and "less than the air outside has" in wrong[4] and wrong[5] == [], wrong[:6]
    assert wrong[-1] == ["the same for ten minutes"] and wrong[-10] == [], wrong[-10:]
    assert len(spells([(row["at"], row["b"]) for row in air], lambda one: one["feel"] == "stuffy")) == 1


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    files = [os.path.join(one, name) for one in given.files if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name] + [one for one in given.files if os.path.isfile(one)]
    if not files:
        sys.exit("no file")
    if not given.day:
        return show(rows(files))
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)
    return show(rows(files), ms(given.begin), ms(given.to))


if __name__ == "__main__":
    main()
