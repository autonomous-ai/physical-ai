#!/usr/bin/env python3
"""The lamp's small look ("what it sees", `describe.rs`) can say what is different in a place only where it still has a picture of that place. How often has it none, and why?

    python3 -B -I why_no_picture.py --day YYYY-MM-DD --part HH:MM-HH:MM [--part …] FILE...     the bus's record with `body/joint_states` and `world/state`
    python3 -B -I why_no_picture.py --test

Nothing of the look itself is on the bus, so this plays the program's own rules over the record: a look every 10 s, a picture kept of each way the lamp stood (`Pose::moved`, 5 %), the newest 32, and let go of as
`Describer::in_view` does. *So it's near the journal's "of a place it kept no picture of" and not the same;* that count stands beside it for whoever compares. Where there is no picture it says why:

- **the head had never pointed there,** and by how much the nearest kept picture missed: a share of the picture's width or height;
- **let go: somebody else was there,** as a face had gone and another number had come, and of these how many were one face alone before and after, by its number only;
- **let go: nobody was here in between,** and then somebody was whom it didn't know again;
- **let go: too many places.**

It prints counts: no word, no name, nobody's number."""
import argparse, collections, datetime, gzip, json, math, os, re, sys

ZONE = datetime.timezone(datetime.timedelta(hours=7))
JOINTS, WORLD = "body/joint_states", "world/state"
NAMES = ("base_yaw", "shoulder", "elbow", "head_roll", "head_pitch")
# `head_settle.rs` and `describe.rs`: the camera's half widths in steps of a turn, what is one place, how many are kept, how often it looks.
WIDE, HIGH = (2 * half * math.tau / 4096 for half in (760, 555))
SAME, MOST, EVERY_S = 0.05, 32, 10
NEVER, ELSE, BETWEEN, FULL = "the head had never pointed there", "let go: somebody else was there", "let go: nobody was here in between", "let go: too many places"
TOPIC = re.compile(r'"(?:t|topic)":\s*"([^"]+)"')


def rows(file):
    with open(file, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(file, "rt", errors="replace") as lines:
        try:
            for text in lines:
                topic = TOPIC.search(text[:300]) or TOPIC.search(text[-300:])
                if topic and topic[1] in (JOINTS, WORLD):
                    try:
                        row = json.loads(text)
                        yield int(row["at"]), topic[1], row["b"]
                    except (ValueError, TypeError, KeyError):
                        continue
        except EOFError:        # one still being written
            return


def pose(body):
    at = dict(zip(body.get("name") or (), body.get("position") or ()))
    return tuple(at[name] for name in NAMES) if all(name in at for name in NAMES) else None


def moved(one, other):
    """`Pose::moved`: by the turn of the aim, or by one joint alone."""
    aim = lambda at: at[4] + at[1] - at[2]
    return max(abs(one[0] - other[0]) / WIDE, abs(aim(one) - aim(other)) / HIGH, *(abs(a - b) / HIGH for a, b in zip(one[1:], other[1:])))


def who(world):
    people = [((one.get("face") or {}).get("n"), one.get("person")) for one in world["people"]] if isinstance(world.get("people"), list) else []
    return [one for one in people if one != (None, None)]


def has(those, one):
    return any(a is not None and a == b for other in those for a, b in zip(other, one))


def gave_way(those, there):
    return any(not has(there, one) for one in those) and any(not has(those, one) for one in there)


class Looks:
    def __init__(self):
        self.places, self.gone, self.why, self.missed_by, self.looks, self.by_number = [], [], collections.Counter(), [], 0, 0
        self.now, self.somebody = [], False

    def lets_go(self, place, why, number=False):
        self.gone = [one for one in self.gone if moved(one[0], place["pose"]) > SAME][-500:] + [(place["pose"], why, number)]

    def in_view(self, world):
        near = world.get("people_in_view") or 0
        there, nobody = who(world), (world.get("here") or {}).get("someone") is False and not near
        somebody = near > 0 or (world.get("signals") or {}).get("body") is not None
        back, kept = somebody and not nobody, []
        for place in self.places:
            place["left"] |= place["somebody"] and nobody and not somebody
            if place["left"] and back and not (place["who"] and all(has(there, one) for one in place["who"])):
                self.lets_go(place, BETWEEN)
            elif gave_way(place["who"], there):
                one = len(place["who"]) == len(there) == 1 and None in (place["who"][0][1], there[0][1])
                self.lets_go(place, ELSE, one)
            else:
                place["left"] &= not back
                kept.append(place)
        self.places, self.now, self.somebody = kept, there, somebody

    def look(self, at):
        self.looks += 1
        here = next((place for place in reversed(self.places) if moved(place["pose"], at) <= SAME), None)
        if not here:
            why, number = next(((why, number) for was, why, number in reversed(self.gone) if moved(was, at) <= SAME), (NEVER, False))
            self.why[why] += 1
            self.by_number += number
            if why == NEVER and self.places:
                self.missed_by.append(min(moved(place["pose"], at) for place in self.places))
        self.places = [place for place in self.places if moved(place["pose"], at) > SAME] + [{"pose": at, "who": self.now, "somebody": self.somebody, "left": False}]
        if len(self.places) > MOST:
            self.lets_go(self.places.pop(0), FULL)


def play(found):
    """The looks and the minutes they were in."""
    looks, last, seconds = Looks(), None, set()
    for at, topic, body in found:
        if topic == WORLD:
            looks.in_view(body)
        elif (stood := pose(body)) and (last is None or at - last >= EVERY_S * 1000):
            looks.look(stood)
            last = at
        seconds.add(at // 1000)
    return looks, len(seconds) / 60


def tell(name, looks, minutes):
    none = sum(looks.why.values())
    print(f"\n**{name}, {minutes:.0f} min: a look every {EVERY_S} s would be {looks.looks}, without a picture of the place {none}**" + (f", {100 * none / looks.looks:.0f} of 100" if looks.looks else "") + "\n\n| why | looks | of 100 without one |\n|---|---:|---:|")
    for why, n in looks.why.most_common():
        print(f"| {why} | {n} | {100 * n / none:.0f} |")
    near = [sum(low < by <= high for by in looks.missed_by) for low, high in ((0, 0.1), (0.1, 0.25), (0.25, 99))]
    print(f"\n- never pointed there: the nearest kept one was off by up to a tenth of the picture in {near[0]}, by up to a quarter in {near[1]}, by more in {near[2]}")
    print(f"- somebody else was there: one face alone before and after, of whom at least once no name was known, in {looks.by_number}")


def test():
    stands = lambda yaw: {"name": list(NAMES), "position": [yaw, 0, 0, 0, 0]}
    world = lambda *people, here=True: {"people": [{"face": {"n": n}, "person": name} for n, name in people], "people_in_view": len(people), "here": {"someone": here}, "signals": {}}
    at = lambda s, topic, body: (s * 1000, topic, body)
    far = 0.2 * WIDE
    found = [at(0, WORLD, world((1, None)))] + [at(s, JOINTS, stands(0)) for s in (0, 5, 10)] + [at(20, JOINTS, stands(far)), at(30, JOINTS, stands(0.04 * WIDE))]
    # Another number, and the same place; then a name it knows again under another number.
    found += [at(31, WORLD, world((2, None))), at(40, JOINTS, stands(0)), at(41, WORLD, world((2, "ana"))), at(50, JOINTS, stands(0)), at(51, WORLD, world((3, "ana"))), at(60, JOINTS, stands(0))]
    # Nobody here, and somebody whom it doesn't know.
    found += [at(61, WORLD, world(here=False)), at(62, WORLD, world((4, None))), at(70, JOINTS, stands(0))]
    looks, _ = play(found)
    assert looks.looks == 8 and looks.why == {NEVER: 2, ELSE: 1, BETWEEN: 1} and looks.by_number == 1, (looks.looks, looks.why, looks.by_number)
    assert [round(by, 2) for by in looks.missed_by] == [0.2]
    many, _ = play([at(10 * n, JOINTS, stands(n % 40 * far)) for n in range(80)])
    assert many.why == {NEVER: 40, FULL: 40}
    tell("test", looks, 1)
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--day", default="2026-12-30")
    given.add_argument("--part", action="append", default=[])
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    files = [os.path.join(one, name) for one in given.files if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name] + [one for one in given.files if os.path.isfile(one)]
    if not files or not given.part:
        sys.exit("no file, or no part of the day")
    parts = [(part, *(int(datetime.datetime.fromisoformat(f"{given.day}T{at}").replace(tzinfo=ZONE).timestamp() * 1000) for at in part.split("-"))) for part in given.part]
    found = {part: [] for part, *_ in parts}
    for file in files:
        for row in rows(file):
            for part, begin, end in parts:
                if begin <= row[0] < end:
                    found[part].append(row)
    for part, *_ in parts:
        if missing := [topic for topic in (JOINTS, WORLD) if not any(row[1] == topic for row in found[part])]:
            print(f"\n**{part}: not one {' and '.join(missing)} in this record**")
            continue
        tell(part, *play(sorted(found[part], key=lambda row: row[0])))


main()
