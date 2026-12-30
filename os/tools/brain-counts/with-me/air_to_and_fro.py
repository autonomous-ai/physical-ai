#!/usr/bin/env python3
"""How often does the air "change" because its reading hangs about a mark, and how long does it count as stuffy? (#13196, 30 December: 29 events of the air in 55 minutes.)
`air/state` says each five seconds how the air feels, by CO₂ alone and by the marks 800, 1,200 and 2,000 (`AirFeel::of_co2`). With nothing between them a reading that trembles about one is another feeling
each time: `pai-world` tells an event once it has held for five seconds, and "stuffy since" begins anew with each dip under 1,200.
No model, no word. Topics: air/state world/events.

    python3 -B air_to_and_fro.py BUS… --day 2026-12-30 --from 14:40 --to 15:35 | air/state world/events
    python3 -B air_to_and_fro.py --test

**The table** asks how it would be if the way back needed more than the way there: a feeling is left upwards at its mark as today, and downwards only so far under it. It proposes no number; the row "as much as two
readings in a row differ, nine in ten" is the sensor's own tremble in that stretch."""
import argparse, datetime, gzip, json, re, sys  # noqa: E401

ZONE, MARKS = datetime.timezone(datetime.timedelta(hours=7)), (800, 1_200, 2_000)
TOPIC = re.compile(r'"t": ?"([^"]+)"')


def rows(files, since, until):
    for file in files:
        with open(file, "rb") as plain:
            packed = plain.read(2) == b"\x1f\x8b"
        with (gzip.open if packed else open)(file, "rt", errors="replace") as lines:
            while True:
                try:
                    text = lines.readline()
                except EOFError:        # one still being written
                    break
                if not text:
                    break
                topic = TOPIC.search(text)
                if topic and topic[1] in ("air/state", "world/events"):
                    try:
                        row = json.loads(text)
                        if since <= row["at"] < until:
                            yield row["at"], topic[1], row["b"]
                    except (ValueError, TypeError, KeyError):
                        continue


def feels(readings, back=0):
    """[(ms, level)] of each reading, where a level is left downwards only `back` under its mark."""
    level, out = None, []
    for at, ppm in readings:
        up = sum(ppm >= mark for mark in MARKS)
        if level is None or up > level:
            level = up
        while level > up and ppm < MARKS[level - 1] - back:
            level -= 1
        out.append((at, level))
    return out


def changes(felt):
    return [at for (_, was), (at, now) in zip(felt, felt[1:]) if was != now]


def longest_stuffy(felt):
    best, since = 0, None
    for at, level in felt:
        since = (since if since is not None else at) if level >= 2 else None
        best = max(best, at - since if since is not None else 0)
    return best / 60_000


def show(readings, events):
    if len(readings) < 100:
        return "too few readings"
    hours = (readings[-1][0] - readings[0][0]) / 3_600_000
    ppm, steps = sorted(one for _, one in readings), sorted(abs(a - b) for (_, a), (_, b) in zip(readings, readings[1:]))
    at = lambda some, share: some[min(len(some) - 1, int(share * len(some)))]
    tremble = at(steps, .9)
    near = sum(any(abs(one - mark) <= tremble for mark in MARKS) for one in ppm)
    print(f"{len(readings)} readings in {60 * hours:.0f} min; CO₂ {ppm[0]} to {ppm[-1]}, middle {at(ppm, .5)}; two in a row differ by {at(steps, .5)}, nine in ten {tremble}, at most {steps[-1]}")
    print(f"{100 * near / len(ppm):.0f} of 100 readings lie within {tremble} of a mark; `pai-world` told {events} events of the air, {events / hours:.0f} an hour")
    print("\n| the way back, under the mark | another feeling, an hour | longest it was stuffy at one go, min |\n|---|---:|---:|")
    for name, back in (("0, as today", 0), (f"{tremble}, as much as two readings in a row differ, nine in ten", tremble), ("50", 50), ("100", 100)):
        felt = feels(readings, back)
        print(f"| {name} | {len(changes(felt)) / hours:.0f} | {longest_stuffy(felt):.0f} |")
    return None


def test():
    hang = [(n * 5_000, 1_195 if n % 4 == 0 else 1_210) for n in range(400)]
    assert len(changes(feels(hang))) == 199 and len(changes(feels(hang, 20))) == 1 and longest_stuffy(feels(hang)) < 1 and longest_stuffy(feels(hang, 20)) > 30
    fall = [(0, 2_100), (1, 1_990), (2, 1_190), (3, 790), (4, 500)]
    assert [level for _, level in feels(fall)] == [3, 2, 1, 0, 0] and [level for _, level in feels(fall, 50)] == [3, 3, 2, 1, 0], feels(fall, 50)
    assert show(hang, 7) is None and show(hang[:5], 0) == "too few readings"


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("OK")
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    found = sorted(rows(given.files, ms(given.begin), ms(given.to)), key=lambda one: one[0])
    readings = [(at, body["co2_ppm"]) for at, topic, body in found if topic == "air/state" and isinstance(body.get("co2_ppm"), int)]
    return sys.exit(show(readings, sum(topic == "world/events" and body.get("kind") == "air" for _, topic, body in found)))


if __name__ == "__main__":
    main()
