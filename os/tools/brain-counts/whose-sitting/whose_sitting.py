#!/usr/bin/env python3
"""How often `pai-seen` begins anew because it takes whoever sits there for somebody else, from a day's record: by the eyes' passing id, as the program goes
today, and by the world's number for them. No model is asked and nothing is written; it prints counts alone.

    python3 -B -I whose_sitting.py [--from HH:MM] [--to HH:MM] [--day YYYY-MM-DD] FILE...
    python3 -B -I whose_sitting.py --test

FILE: `bus.jsonl` ({"t", "at", "b"} a line) or `pai-bus record` ({"header", "payload_b64"}), packed or not. Of it: `humans/faces/tracked`,
`room/presence`, `world/state`.

What is replayed is `keep.rs` for the sitting's timers, by `watch.rs`: *closed* while no face is in the newest look, that look is over 2 s old, or nobody has
been at the lamp for 20 s. Opening again, it goes on for the same id; for another one within 4 s, alone in view, whose middle is no further off than its
width; else all is wiped, and "drank five minutes ago" with it. Closed for 120 s it is wiped in both ways. The hold (`hold.rs`), sleep and the slide aren't
in here: with the hold a closing is rarer, so the program's own figure is lower than the first column.

By the world: the sitting is the number's (`people[].track`, by its `ids`) that was last alone in view. Opening again it goes on if that number is
in view, alone or not. A face the world has no number for yet is waited for, up to 3 s; after that it is somebody else. (The program waits as long as
it keeps anything, 120 s from the closing.)

First run (28 Dec, 09:55 to 18:20, with the sitting staying the first one's until it began anew): by the id 445 of 582 anew, by the number 175 of 463, and 1
of 288 that went on had been beside the one it was. All three bars held.
Second run, as the program has it: 160 of 465 anew, 1 of 305. Third: 2 of the 305 were a guess that the world took back and told as themselves; those it knew
from earlier that day it didn't count yet.

Bars, before any run:
- today's rule begins anew at half of its openings or more, else this is not the cause
- by the world's number at most half as many begin anew as today
- of those that go on by the number alone, at most 1 in 20 is one the eyes had in view beside the one it was, in the same look: that is somebody else
- of the same, at most 1 in 20 has the number taken back while they sit there: the world had guessed by the time alone (World's row, 28 Dec, 21:15)
- somebody in view all the time while the first one leaves (Bench's row): worth a mend if they are gone for good 8 times in the day or more; and waiting for
  them, as after a closing, may leave at most 1 in 10 of the minutes with somebody in view unsaid
Tomorrow, with World's `cadb948327` and Look-up's `0bfddd9bec` on the lamp: at most 1 in 10 openings begins anew.
"""
import argparse, base64, collections, datetime, gzip, json, re  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
FACES, PRESENCE, WORLD = "humans/faces/tracked", "room/presence", "world/state"
TOPIC = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"')
AT = re.compile(r'"at"\s*:\s*(\d+)')
PEOPLE, DECODE = re.compile(r'"people"\s*:\s*(?=\[)'), json.JSONDecoder().raw_decode
STALE, HELD, KEEP, CARRY, WAITS = 2_000, 20, 120_000, 4_000, 3_000


def people(text):
    """Whose each passing id is, by the world."""
    found = PEOPLE.search(text)
    listed = DECODE(text, found.end())[0] if found else []
    return {name: one["track"] for one in listed if isinstance(one, dict) and one.get("track") for name in one.get("ids") or []}


def messages(name):
    with open(name, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(name, "rt", errors="replace") as lines:
        try:
            for text in lines:
                found = TOPIC.search(text[:600]) or TOPIC.search(text[-300:])
                if not found or found[1] not in (FACES, PRESENCE, WORLD):
                    continue
                try:
                    at = AT.search(text[:200]) or AT.search(text[-200:])
                    if found[1] == WORLD and '"payload_b64"' not in text and at:
                        yield int(at[1]), WORLD, people(text)
                        continue
                    one = json.loads(text)
                    if "payload_b64" in one:
                        body = base64.b64decode(one["payload_b64"]).decode()
                        yield one["header"]["at_unix_ms"], found[1], people(body) if found[1] == WORLD else json.loads(body)
                    elif "b" in one:
                        yield one["at"], one["t"], one["b"]
                except (ValueError, KeyError, TypeError):
                    yield 0, None, None
        except EOFError:        # one still being written
            pass


def middle(face):
    return (face["xmin"] + face["xmax"]) / 2, (face["ymin"] + face["ymax"]) / 2


class ById:
    """`Away::timer`, as `keep.rs` has it."""
    def __init__(self):
        self.face, self.since, self.did = None, None, collections.Counter()

    def step(self, now, faces, closed, whose):
        alone = faces[0] if len(faces) == 1 and faces[0]["id"] else None
        if closed:
            self.since = self.since or now
            if self.face and now - self.since >= KEEP:
                self.did["over 120 s"] += 1
                self.face = None
            return
        gap, self.since = now - self.since if self.since else None, None
        if gap is not None and self.face:
            same = alone and alone["id"] == self.face["id"]
            if same:
                self.did["the same id"] += 1
            elif alone and gap <= CARRY and self.near(alone):
                self.did["another id in the same place"] += 1
            else:
                self.did["begins anew: two in view" if len(faces) > 1 else "begins anew: another id"] += 1
                self.face = None
        self.face = alone or self.face

    def near(self, face):
        (x, y), (was_x, was_y) = middle(face), middle(self.face)
        return ((x - was_x) ** 2 + (y - was_y) ** 2) ** 0.5 <= face["xmax"] - face["xmin"]


class ByNumber:
    """The same, for whoever the world says it is."""
    def __init__(self):
        self.whose, self.since, self.opened, self.did, self.ids, self.beside, self.wrong = None, None, None, collections.Counter(), set(), set(), 0
        self.face, self.by_number, self.took_back = None, False, collections.Counter()

    def step(self, now, faces, closed, whose):
        ids = [face["id"] for face in faces]
        if len(ids) > 1 and self.ids & set(ids):
            self.beside |= set(ids) - self.ids
        if closed:
            self.since = self.since or now
            self.opened = None
            if self.whose and now - self.since >= KEEP:
                self.did["over 120 s"] += 1
                self.begin(None)
            return
        if self.since and self.whose:
            self.opened = self.opened or now
            back = [name for name in ids if whose.get(name) == self.whose]
            if back:
                self.did["the same number"] += 1
                self.face, self.by_number = back[0], back[0] != self.face
                self.wrong += not (set(back) & self.ids) and bool(set(back) & self.beside)
            elif all(name in whose for name in ids):
                self.did["begins anew: another number"] += 1
                self.begin(None)
            elif now - self.opened < WAITS:
                return
            else:
                self.did["begins anew: the world has no number for it"] += 1
                self.begin(None)
        self.since = self.opened = None
        if self.whose and self.face and self.whose != self.face and whose.get(self.face, self.whose) != self.whose:
            # The world gives them another now: it had only guessed.
            self.took_back["after it went on for them" if self.by_number else "at another time"] += 1
            self.begin(None)
        if len(ids) == 1 and whose.get(ids[0], self.whose) != self.whose:
            self.begin(whose[ids[0]], ids[0])       # whoever is alone in view while it is open, as `belongs_to` has it
        if len(ids) == 1 and self.whose and whose.get(ids[0]) == self.whose and self.face != ids[0]:
            self.face, self.by_number = ids[0], False
        self.ids |= {name for name in ids if self.whose and whose.get(name) == self.whose}

    def begin(self, whose, face=None):
        self.whose, self.ids, self.beside, self.face, self.by_number = whose, set(), set(), face, False


class HandedOn:
    """While somebody is in view all the time nothing closes: the first one leaves beside a second, and what was the first one's goes on for the second
    (Bench M2 (b), 28 Dec, 21:42). How often that is so, and what waiting for the first one would cost: nothing said, for up to 120 s."""
    def __init__(self):
        self.whose, self.gone, self.before, self.did, self.waits, self.seen = None, None, None, collections.Counter(), 0, 0

    def step(self, now, faces, closed, whose):
        gone_by, self.before = min(now - self.before, STALE) if self.before else 0, now
        if closed:                      # the other rule's
            self.whose = self.gone = None
            return
        self.seen += gone_by
        numbers = [whose.get(face["id"]) for face in faces]
        if self.whose in numbers:
            if self.gone and self.whose:
                self.did["the first one is back within 120 s"] += 1
            self.gone = None
        elif self.whose and all(numbers):
            self.gone = self.gone or now
            self.waits += gone_by
            if now - self.gone < KEEP:
                return
            self.did["the first one is gone for good"] += 1
            self.whose = self.gone = None
        if self.whose is None and len(numbers) == 1:
            self.whose = numbers[0]


def replay(rows, handed=None):
    ways, bad, hours = {"by the eyes' passing id (today)": ById(), "by the world's number": ByNumber()}, 0, 0.0
    faces, looked, someone, held, whose, first, last = [], 0, False, False, {}, None, 0
    for at, topic, body in rows:
        if topic is None:
            bad += 1
            continue
        first, last = first or at, at
        if topic == FACES:
            faces, looked = [face for face in body.get("faces") or []], at
        elif topic == PRESENCE:
            someone = held = bool(body.get("someone")) or held and body.get("nobody_s", HELD) < HELD
        else:
            whose = body
        fresh = faces if at - looked <= STALE else []
        for way in ways.values():
            way.step(at, fresh, not fresh or not someone, whose)
        if handed:
            handed.step(at, fresh, not fresh or not someone, whose)
    if first:
        hours = (last - first) / 3_600_000
    return ways, bad, hours


def anew(way):
    return sum(n for what, n in way.did.items() if what.startswith("begins anew"))


def show(ways, bad, hours):
    print(f"{hours:.1f} h, {bad} messages not read\n")
    openings = {}
    for name, way in ways.items():
        openings[name] = sum(way.did.values()) - way.did["over 120 s"]
        print(f"**{name}:** opened again {openings[name]} times, began anew {anew(way)}")
        for what, n in way.did.most_common():
            print(f"- {what}: {n}")
        print()
    old, new = ways.values()
    first, second = openings.values()
    word = lambda ok: "held" if ok else "**missed**"  # noqa: E731
    print(f"- today anew: {anew(old)} of {first} · bar at least half: {word(anew(old) * 2 >= first)}")
    print(f"- by the number: {anew(new)} of {second} · bar at most half as many as today: {word(anew(new) * 2 <= anew(old))}")
    went_on = new.did["the same number"]
    print(f"- went on for a face that had been in view beside the one it was: {new.wrong} of {went_on} · bar at most 1 in 20: {word(new.wrong * 20 <= went_on)}")
    guessed, others = new.took_back["after it went on for them"], new.took_back["at another time"]
    print(f"- went on by a number that the world took back while they sat there: {guessed} of {went_on} · bar at most 1 in 20: {word(guessed * 20 <= went_on)}")
    print(f"- a number taken back at another time, and all begun anew: {others}")
    print(f"- anew by the number, those taken back with it: {anew(new) + guessed + others} · bar at most half as many as today: {word((anew(new) + guessed + others) * 2 <= anew(old))}")
    print(f"- tomorrow's bar, 1 in 10 anew: {word(anew(new) * 10 <= second)}")


def show_handed(handed):
    back, good = handed.did["the first one is back within 120 s"], handed.did["the first one is gone for good"]
    word = lambda ok: "held" if ok else "**missed**"  # noqa: E731
    print("\n**The first one leaves beside a second, and somebody is in view all the time**")
    print(f"- goes on for the second today: {back + good} times; the first one is back within 120 s {back} times, gone for good {good}")
    print(f"- worth a mend, once an hour or more gone for good: {word(good >= 8)}")
    print(f"- waiting for them would leave {handed.waits / 60_000:.0f} of {handed.seen / 60_000:.0f} minutes with somebody in view unsaid · bar at most 1 in 10: {word(handed.waits * 10 <= handed.seen)}")


def test():
    def face(name, x=0.4):
        return {"id": name, "xmin": x, "xmax": x + 0.1, "ymin": 0.3, "ymax": 0.5}

    def play(looks):
        """Each second: the faces in view, and whose they are."""
        rows = []
        for n, (seen, whose) in enumerate(looks):
            at = 1_000_000 + n * 1000
            rows += [(at, PRESENCE, {"someone": bool(seen), "nobody_s": 0 if seen else 3}), (at + 1, FACES, {"faces": seen}), (at + 2, WORLD, whose)]
        old, new = replay(rows)[0].values()
        return anew(old), anew(new), new.wrong
    a, away = ([face("f1")], {"f1": "a"}), ([], {})
    assert play([a, a, away, away, a]) == (0, 0, 0)
    back = ([face("f2", 0.8)], {"f2": "a"})
    assert play([a, a] + [away] * 8 + [back] * 2) == (1, 0, 0), "back after eight seconds, under a new id"
    other = ([face("f3", 0.8)], {"f3": "b"})
    assert play([a, a] + [away] * 8 + [other] * 2) == (1, 1, 0), "somebody else"
    both = ([face("f2"), face("f3", 0.8)], {"f2": "a", "f3": "b"})
    assert play([a, a, away, away, both, both]) == (1, 0, 0), "back with somebody beside them"
    late = ([face("f2", 0.8)], {})
    assert play([a, a] + [away] * 8 + [late, back, back]) == (1, 0, 0), "the world knows a second later"
    assert play([a, a] + [away] * 8 + [late] * 6) == (1, 1, 0), "the world never does"
    assert play([a, a] + [away] * 130 + [back]) == (0, 0, 0), "over two minutes it is over for both"
    guess, itself = ([face("f2", 0.8)], {"f2": "a"}), ([face("f2", 0.8)], {"f2": "f2"})
    rows = []
    for n, (seen, whose) in enumerate([a, a, away, away, away, guess, guess, itself, itself]):
        at = 1_000_000 + n * 1000
        rows += [(at, PRESENCE, {"someone": bool(seen), "nobody_s": 0 if seen else 3}), (at + 1, FACES, {"faces": seen}), (at + 2, WORLD, whose)]
    assert dict(replay(rows)[0]["by the world's number"].took_back) == {"after it went on for them": 1}, "it was only a guess"
    earlier = ([face("f2", 0.8)], {"f2": "ben"})
    rows = [(at, topic, earlier[1] if topic == WORLD and body == {"f2": "f2"} else body) for at, topic, body in rows]
    assert dict(replay(rows)[0]["by the world's number"].took_back) == {"after it went on for them": 1}, "nor was it, known from earlier"
    beside = ([face("f1"), face("f3", 0.8)], {"f1": "a", "f3": "b"})
    taken = ([face("f3", 0.8)], {"f3": "a"})
    assert play([a, beside, away, taken])[2] == 1, "the one beside them, under their number"
    def handed_on(looks):
        rows = []
        for n, (seen, whose) in enumerate(looks):
            at = 1_000_000 + n * 1000
            rows += [(at, PRESENCE, {"someone": bool(seen), "nobody_s": 0}), (at + 1, FACES, {"faces": seen}), (at + 2, WORLD, whose)]
        handed = HandedOn()
        replay(rows, handed)
        return dict(handed.did), round(handed.waits / 1000)
    only_b = ([face("f3", 0.8)], {"f3": "b"})
    # A look comes a moment before the world's word for it, so a second more or less.
    assert handed_on([a, beside] + [only_b] * 130 + [only_b])[0] == {"the first one is gone for good": 1}
    did, waited = handed_on([a, beside] + [only_b] * 10 + [beside, beside])
    assert did == {"the first one is back within 120 s": 1} and 8 <= waited <= 11, (did, waited)
    assert handed_on([a, beside, away, away, away, only_b])[0] == {}, "it closed in between"
    show_handed(HandedOn())
    show(*replay([(1_000_000, FACES, {"faces": [face("f1")]})]))
    print("test: green")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to")
    ask.add_argument("--day")
    ask.add_argument("files", nargs="*")
    args = ask.parse_args()
    if args.test:
        return test()
    day = args.day or datetime.datetime.now(ZONE).date().isoformat()
    ends = [datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ZONE).timestamp() * 1000 if at else None for at in (args.since, args.to)]
    rows = [row for name in args.files for row in messages(name)]
    rows = [row for row in rows if row[1] is None or (ends[0] is None or row[0] >= ends[0]) and (ends[1] is None or row[0] <= ends[1])]
    rows.sort(key=lambda row: row[0])
    handed = HandedOn()
    show(*replay(rows, handed))
    show_handed(handed)


if __name__ == "__main__":
    main()
