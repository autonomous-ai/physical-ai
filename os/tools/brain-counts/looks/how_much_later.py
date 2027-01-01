#!/usr/bin/env python3
"""While somebody is here a changed picture waits for a look with a reason (`describe.rs`, `has_a_reason`, 1 January). For a recorded hour of single looks: how many questions are left, and how much later is each find told? No model is asked, no word printed.

    python3 -B -I how_much_later.py --record FOLDER --bus FILE... --from "YYYY-MM-DD HH:MM" --to "YYYY-MM-DD HH:MM"
    python3 -B -I how_much_later.py --test

RECORD: the thinking's `day.*.jsonl`, plain, gzip or xz. BUS: `world/state`, for who is here.
Each look of the hour is one changed picture. By the program's rules it is asked at once where somebody had turned to the lamp, where the place has no older picture, while nobody is here by the senses, and once more are in view
than at the last look there, or somebody else by name; else it waits, until one of these or 30 s after the first that waits there. What a look found is then told with the question its picture goes along in.
**What it can't say:** whether a question with several finds as much (`gathered.py` does). That nothing moves any more is a reason too, and isn't in the record: with it there are more questions than here and finds are told sooner. So "later" is the upper end and
"questions" the lower. A picture that changed while a look was under way is in neither."""
import argparse, base64, bisect, collections, gzip, json, lzma, pathlib, re, sys, tempfile, time  # noqa: E401

WAITS_MS, SOON_S = 30_000, (5, 20, 30)
Look = collections.namedtuple("Look", "at new pictures found letters")


def lines_of(path):
    with open(path, "rb") as plain:
        head = plain.read(6)
    opened = gzip.open if head[:2] == b"\x1f\x8b" else lzma.open if head == b"\xfd7zXZ\x00" else open
    with opened(path, "rt", errors="replace") as lines:
        try:
            for line in lines:
                try:
                    yield json.loads(line)
                except ValueError:
                    pass
        except EOFError:
            pass


def found(text):
    """What a look found, by its own labels; none of a "no" and of what can't be read."""
    said = {label.lower(): rest.strip() for label, rest in re.findall(r"(?m)^\W*(\w+)\W*:\s*(.*)$", text or "")}
    if not said.get("seen") or re.match(r"\W*no\b", said.get("changed", ""), re.I):
        return ()
    is_ = lambda label, forms: re.match(rf"\W*({forms})\b", said.get(label, ""), re.I)  # noqa: E731
    does = said.get("doing") and not re.match(r"\W*no\b", said["doing"], re.I)
    return tuple(kind for kind, there in (("a thing", is_("thing", "new|gone|moved|changed")), ("who came or left", is_("who", "came|left")), ("what somebody does", does)) if there)


def looks_of(folder, since, until):
    """([each look], how many second questions about a picture that had been asked of)"""
    asked, told = {}, {}
    for path in sorted(pathlib.Path(folder).glob("day.*.jsonl*")):
        for row in lines_of(path):
            name = str(row.get("id")) if isinstance(row, dict) else ""
            if not re.search(r"-look$", name):
                continue
            facts = row.get("facts") or {}
            if row.get("what") == "asked" and since <= (row.get("at_ms") or 0) < until:
                asked[name] = (row["at_ms"], facts.get("new"), facts.get("pictures") or [])
            elif row.get("what") == "answered":
                told[name] = str((row.get("words") or {}).get("text") or "")
    out, again, had = [], 0, set()
    for name, (at, new, pictures) in sorted(asked.items(), key=lambda one: one[1][0]):
        newest = pictures[-1] if pictures else at * 1000
        if newest in had:
            again += 1
            continue
        had.add(newest)
        text = told.get(name, "")
        # Of a picture alone nothing is new beside another.
        out.append(Look(at, new, pictures, found(text) if len(pictures) > 1 else (), len(text)))
    return out, again


def world_of(files, since, until):
    """[(when, how many in view, whether somebody is here by a sense, the names)]"""
    out = []
    for path in files:
        for row in lines_of(path):
            topic = row.get("t") or row.get("topic") or (row.get("header") or {}).get("topic")
            if topic not in (None, "world/state"):
                continue
            try:
                at, body = (row["at"], row["b"]) if "b" in row else (row["header"]["at_unix_ms"], json.loads(base64.b64decode(row["payload_b64"])))
            except (KeyError, ValueError, TypeError):
                continue
            if not isinstance(body, dict) or "here" not in body or not since - 120_000 <= at < until:
                continue
            here, people = body.get("here") or {}, body.get("people") or []
            body_alone = (body.get("signals") or {}).get("body") is not None
            view = max(len(people), int(body_alone))
            sensed = here.get("someone") is not False and here.get("looked_us") is None
            out.append((at, view, sensed or bool(people), frozenset(str(one["person"]) for one in people if one.get("person"))))
    return sorted(out, key=lambda one: one[0])


class World:
    def __init__(self, told):
        self.told, self.at = told, [one[0] for one in told]

    def now(self, at):
        n = bisect.bisect_right(self.at, at) - 1
        return self.told[n] if n >= 0 else None

    def came(self, before, at):
        """Whether more were in view at once since `before` than were here then, or another by name."""
        then = self.now(before)
        if then is None:
            return True
        here = max(then[1], int(then[2]))
        for _, view, sensed, names in self.told[bisect.bisect_right(self.at, before):bisect.bisect_right(self.at, at)]:
            if not sensed and not view:
                here = 0
            if view > here or len(then[3]) >= here and names - then[3]:
                return True
        return False


def gathers(looks, world):
    """(each question: (when, why, how many new pictures), each find with somebody here: (its kind, how many seconds later), how many looks were with somebody here)"""
    questions, later, waits, looked, place_of, with_somebody = [], [], {}, {}, {}, 0

    def goes(place, at, why, more=()):
        these = waits.pop(place, []) + list(more)
        questions.append((at, why, len(these)))
        later.extend((kind, (at - one.at) / 1000, one in more) for one in these for kind in one.found)

    for n, look in enumerate(looks):
        for place, those in sorted(waits.items(), key=lambda one: one[1][0].at):
            if look.at - those[0].at > WAITS_MS:
                goes(place, those[0].at + WAITS_MS, "30 s over")
                looked[place] = those[0].at + WAITS_MS
        older, newest = (look.pictures[0], look.pictures[-1]) if look.pictures else (None, None)
        place = place_of.get(older, n if len(look.pictures) < 2 else older)
        place_of[newest] = place
        now = world.now(look.at)
        somebody = now is not None and now[2]
        with_somebody += somebody
        why = ("turned to it" if look.new == "turned" else "a place it meets" if len(look.pictures) < 2 else "nobody here" if not somebody
               else "somebody came" if world.came(looked.get(place, looks[n - 1].at if n else look.at), look.at) else None)
        if why is None and place in waits and look.at - waits[place][0].at >= WAITS_MS:
            why = "30 s over"
        if why:
            goes(place, look.at, why, [look])
            looked[place] = look.at
        else:
            waits.setdefault(place, []).append(look)
    for place in list(waits):
        goes(place, waits[place][0].at + WAITS_MS, "30 s over")
    return questions, [(kind, by) for kind, by, _ in later], with_somebody


def part(numbers, share):
    numbers = sorted(numbers)
    return numbers[min(len(numbers) - 1, int(len(numbers) * share))] if numbers else 0


def table(looks, again, world, minutes):
    questions, later, somebody = gathers(looks, world)
    why = collections.Counter(why for _, why, _ in questions)
    went = collections.Counter(many for _, _, many in questions)
    print(f"{minutes:g} minutes, {len(looks)} looks, {somebody} of them with somebody here, and {again} second questions about a picture that had been asked of\n")
    print("| | questions |\n|---|---:|")
    print(f"| today, a look for each | {len(looks)} |\n| **gathered** | **{len(questions)}** |")
    for name, n in why.most_common():
        print(f"| … {name} | {n} |")
    print("| … with 1, 2, 3, 4 and more new pictures | " + " · ".join(str(went[n]) for n in (1, 2, 3)) + f" · {sum(n for many, n in went.items() if many > 3)} |\n")
    print("| found | how many | at once | later: in the middle | nine in ten | the longest | " + " | ".join(f"told within {s} s" for s in SOON_S) + " |\n|---|" + "---:|" * (5 + len(SOON_S)))
    for kind in ("a thing", "who came or left", "what somebody does"):
        by = [late for what, late in later if what == kind]
        if by:
            print(f"| {kind} | {len(by)} | {sum(not late for late in by)} | {part(by, .5):.0f} s | {part(by, .9):.0f} s | {max(by):.0f} s | " + " | ".join(str(sum(late <= s for late in by)) for s in SOON_S) + " |")
    told, had = len(later), sum(len(look.found) for look in looks)
    print(f"\nNone is lost: {told} of {had} finds are in a question." if told == had else f"\n**LOST: {had - told} of {had}**")
    return questions, later


def test():
    yes = "changed: yes\nthing: new, a cup\nwho: no\ndoing: no\nseen: a desk"
    assert found(yes) == ("a thing",) and found("changed: no") == () and found("rubbish") == ()
    assert found("changed: yes\nthing: no\nwho: came, somebody\ndoing: they drink\nseen: x") == ("who came or left", "what somebody does")
    # Somebody is here all the while; at 100 s a second one comes; from 200 s on nobody is.
    people = lambda s: [] if s >= 200 else [{"person": None}] * (2 if s >= 100 else 1)  # noqa: E731
    states = [(s * 1000, len(people(s)), s < 200, frozenset()) for s in range(300)]
    look = lambda s, older, new="another", text=yes: Look(s * 1000, new, [older, s] if older is not None else [s], found(text) if older is not None else (), 9)  # noqa: E731
    looks = [look(0, None, "never seen"), look(10, 0), look(20, 10), look(30, 20), look(40, 30), look(60, 40), look(100, 60), look(120, 100), look(125, 120, "turned"), look(150, 125), look(210, 150), look(220, 210)]
    questions, later, somebody = gathers(looks, World(states))
    assert [(at // 1000, why, n) for at, why, n in questions] == [(0, "a place it meets", 1), (40, "30 s over", 4), (90, "30 s over", 1), (100, "somebody came", 1), (125, "turned to it", 2), (180, "30 s over", 1), (210, "nobody here", 1), (220, "nobody here", 1)], questions
    assert somebody == 10 and len(later) == 11 and max(late for _, late in later) == 30.0
    # Another place has its own waiting, and a head that looks down and up is nobody who comes.
    flicker = World([(s * 1000, int(s % 3 > 0), True, frozenset()) for s in range(100)])
    questions, _, _ = gathers([look(0, None, "never seen"), look(1, None, "never seen"), look(12, 0), look(22, 1), look(32, 12)], flicker)
    assert [(at // 1000, n) for at, _, n in questions] == [(0, 1), (1, 1), (42, 2), (52, 1)], questions
    with tempfile.TemporaryDirectory() as folder:
        rows = [{"id": "r-1-look", "what": "asked", "at_ms": 5_000, "facts": {"new": "another", "pictures": [1, 2]}}, {"id": "r-1-look", "what": "answered", "at_ms": 6_000, "words": {"text": yes}},
                {"id": "r-2-look", "what": "asked", "at_ms": 7_000, "facts": {"new": "another", "pictures": [0, 2]}}, {"id": "r-3", "what": "asked", "at_ms": 7_000}]
        pathlib.Path(folder, "day.1.jsonl.gz").write_bytes(gzip.compress("\n".join(map(json.dumps, rows)).encode()))
        looks, again = looks_of(folder, 0, 10_000)
        assert len(looks) == 1 and again == 1 and looks[0].found == ("a thing",)
        bus = pathlib.Path(folder, "bus.jsonl")
        bus.write_text("\n".join(json.dumps({"t": "world/state", "at": at, "b": {"here": {"someone": True}, "people": [{"person": "p1"}]}}) for at in (1_000, 2_000)))
        assert world_of([str(bus)], 0, 10_000) == [(1_000, 1, True, frozenset({"p1"})), (2_000, 1, True, frozenset({"p1"}))]
        table(looks, again, World(world_of([str(bus)], 0, 10_000)), 1)
    print("OK")


if __name__ == "__main__":
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--record")
    a.add_argument("--bus", nargs="+", default=[])
    a.add_argument("--from", dest="since")
    a.add_argument("--to", dest="until")
    a.add_argument("--test", action="store_true")
    o = a.parse_args()
    if o.test:
        sys.exit(test())
    if not (o.record and o.bus and o.since and o.until):
        a.error("--record, --bus, --from and --to, or --test")
    since, until = (int(time.mktime(time.strptime(at, "%Y-%m-%d %H:%M")) * 1000) for at in (o.since, o.until))
    world = world_of(o.bus, since, until)
    if not world:
        sys.exit("no world/state in that stretch: no count")
    looks, again = looks_of(o.record, since, until)
    if not looks:
        sys.exit("no look in that stretch: no count")
    table(looks, again, World(world), (until - since) / 60_000)
