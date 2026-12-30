#!/usr/bin/env python3
"""How often in a day did somebody do something that the world tells as a fact and with no event (`Deeds`, `os/crates/thought/src/weigh.rs`): yawn, stretch, cheer,
drink, eat, let go of its head, music that begins or ends? Each is asked about once, so this is how many questions an hour that brings. No model, no word, nothing written.

    python3 -B deeds.py RECORD [--from 10:07] [--to 18:17]        RECORD: the folder with `day.*.jsonl`
    python3 -B deeds.py --test"""
import argparse, collections, datetime, json, sys  # noqa: E401

from with_me import KINDS, ZONE, of, rows, where

TIMES, COUNTS = {"yawns": "yawned_us", "stretches": "stretched_us", "cheers": "celebrated_us"}, {"drinks": "drank_times", "eats": "ate_times"}


class Deeds:
    def __init__(self):
        self.at, self.times, self.music = {}, {}, False

    def came(self, world):
        found, more = [], of(world, "signals", "desk", "seen_more")
        at = {name: more.get(field) for name, field in TIMES.items()} if more is not None else {}
        at["lets go of its head"] = of(world, "signals", "head", "left_us")
        for name, when in at.items():
            if when is not None and when > self.at.get(name, 0):
                self.at[name] = when
                found.append(name)
        if more is not None:
            now = {name: more.get(field, 0) for name, field in COUNTS.items()}
            found += [name for name, n in now.items() if n > self.times.get(name, 0)]
            self.times = now
        heard = world.get("heard") or {}
        music = "music_playing_s" in heard or self.music and "music_stopped_ms_ago" not in heard
        if music != self.music:
            found.append("music begins" if music else "music ends")
        self.music = music
        return found


def count(worlds):
    hours, found, deeds, last = collections.Counter(), collections.Counter(), Deeds(), None
    for at, world in worlds:
        place = where(world)
        if last and at - last[0] < 20_000:
            hours[last[1]] += (at - last[0]) / 3_600_000
        last = (at, place)
        came = deeds.came(world)
        found[place, "asked"] += bool(came)
        for name in came:
            found[place, name] += 1
    return hours, found


def show(hours, found):
    names = [*TIMES, *COUNTS, "lets go of its head", "music begins", "music ends"]
    print("| where people were | minutes | asked for it, an hour | " + " | ".join(names) + " |\n|---|" + "---:|" * (len(names) + 2))
    for place in KINDS:
        if hours[place]:
            print(f"| {place} | {60 * hours[place]:.0f} | {found[place, 'asked'] / hours[place]:.0f} | " + " | ".join(str(found[place, name]) for name in names) + " |")


def test():
    seen = lambda **more: {"people_in_view": 1, "signals": {"desk": {"seen_more": more}}}
    day = [seen(yawned_us=5), seen(yawned_us=5), {"people_in_view": 1}, seen(yawned_us=5, drank_times=1), seen(), seen(drank_times=1),
           {"people_in_view": 1, "heard": {"music_playing_s": 1}}, {"people_in_view": 1}, {"people_in_view": 1, "heard": {"music_stopped_ms_ago": 1}}]
    hours, found = count((1_000 * n, world) for n, world in enumerate(day))
    place = "in the room"
    assert (found[place, "yawns"], found[place, "drinks"], found[place, "music begins"], found[place, "music ends"], found[place, "asked"]) == (1, 2, 1, 1, 5), found
    show(hours, found)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("record", nargs="?")
    parser.add_argument("--from", dest="since", default="00:00")
    parser.add_argument("--to", dest="until", default="24:00")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    minutes = lambda text: int(text.split(":")[0]) * 60 + int(text.split(":")[1])

    def worlds():
        for row in rows(args.record):
            if row.get("by") == "stream" and row.get("what") == "facts" and (world := of(row, "words", "world")):
                at = datetime.datetime.fromtimestamp(row["at_ms"] / 1000, ZONE)
                if minutes(args.since) <= at.hour * 60 + at.minute < minutes(args.until):
                    yield row["at_ms"], world
    show(*count(worlds()))


if __name__ == "__main__":
    sys.exit(main())
