#!/usr/bin/env python3
"""`whose_sitting.py` once more, with the numbers *this* build's `pai-world` gives, and not those the lamp's world gave that day.

    cargo build --release --locked -p pai-world     (from os/)
    python3 -B -I by_this_world.py PAI_WORLD [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] FILE...
    python3 -B -I by_this_world.py PAI_WORLD --test REC...       REC: `pai-bus record-all`; the way there and back changes nothing

A day's record holds what the world said then, so a mend in the world can't show in it. Here the day is made into a recording again and goes through
`pai-world replay`: what the eyes, the ears and the body said stays as it was, the world is new. What the eyes themselves would say differently today
(`again`, by their print) isn't in it.

`--why` takes the sittings begun anew for another number apart, by what the eyes said of the two over the whole day: the same person, somebody else, or
nothing. Beginning anew for somebody else is right, if they come for the first time. Whoever sat there less than 120 s ago would find their times again, had each
number its own.

`--handed` counts what none of these show: that it goes on, and for somebody else. `--near` asks what comes of it if only somebody the world calls `near` takes a sitting from whoever has it.

First run (29 Dec, 0:16, the day of the 28th): 142 of 472 anew, by the lamp's own world 159 of 464. The bar of 1 in 10 was missed.
`--why` (0:31): of 141, 121 the eyes never compared, 60 of them with a face a tenth of the picture high or more; 15 the same person by the eyes, 5 somebody
else. Its own times for each number would have saved 20; the bar was 47, so that wasn't built.

FILE as in `whose_sitting.py`, but with every topic `pai-world` reads: the count names those that are missing. The recording lies in a folder of its own that
only this user can open, and is deleted at the end: people's words are in it. Only counts are printed.

A `bus.jsonl` line has the wall clock and no header. The lamp's own clock is taken from the newest thing in `world/state`'s `happened`, by the smallest
distance over the day; a program that began anew isn't told apart.

Bars, before any run:
- the lamp's world gives what it gave in the fourth run of 28 Dec, 159 of 464 anew, within 2: else the record or the reading is another one
- by this world at most 1 in 10 openings begins anew: `pai-seen` is green
- fewer than by the lamp's world, else the world's mends don't reach this
- of those that go on, at most 1 in 20 is one who had been in view beside the one it was, and at most 1 in 20 has the number taken back
"""
import argparse, base64, datetime, gzip, importlib.util, json, pathlib, subprocess, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("whose_sitting", HERE / "whose_sitting.py")
ws = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ws)

NOT_READ = ("camera/", "mic2/", "mic/")         # large, and nothing of the world's
SOURCES = {ws.WORLD: "lamp_world", "body/hand": "body", "body/motors": "body"}       # the world asks who said these
WANTED = ("humans/faces/tracked", "humans/bodies", "room/presence", "body/now", "body/posture", "gate/senses", "hearing/line", "act/turns")


def lines(name):
    """(wall clock in ms, the lamp's clock in us or none, topic, payload as text) of each message."""
    with open(name, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(name, "rt", errors="replace") as texts:
        try:
            for text in texts:
                found = ws.TOPIC.search(text[:600]) or ws.TOPIC.search(text[-300:])
                if not found or found[1].startswith(NOT_READ):
                    continue
                try:
                    one = json.loads(text)
                except ValueError:
                    continue
                if "payload_b64" in one and "header" in one:
                    yield one["header"]["at_unix_ms"], one["header"]["at_us"], one["header"]["topic"], base64.b64decode(one["payload_b64"]).decode()
                elif "b" in one and "at" in one:
                    yield one["at"], None, one["t"], json.dumps(one["b"], ensure_ascii=False)
        except EOFError:
            pass


def clock(names):
    """How far the wall clock is ahead of the lamp's, in us."""
    least = None
    for name in names:
        for at, at_us, topic, body in lines(name):
            if topic != ws.WORLD:
                continue
            for one in (json.loads(body).get("happened") or {}).get("entries") or []:
                if isinstance(one, dict) and isinstance(one.get("at_us"), int):
                    ahead = at * 1000 - one["at_us"]
                    least = ahead if least is None else min(least, ahead)
    return least


def record(names, ends, out):
    """The recording; and what of it `whose_sitting` needs, with the lamp's own world."""
    ahead, rows, topics, first = clock(names) or 0, [], {}, None
    with open(out, "w") as to:
        for n, name in enumerate(names):
            for at, _, topic, body in lines(name):
                if ends[0] is not None and at < ends[0] or ends[1] is not None and at > ends[1]:
                    continue
                at_us = at * 1000 - ahead
                if first is None:
                    first = at
                    to.write(json.dumps({"recording": {"format": 1, "boot": None, "recv_us": at_us, "recv_unix_ms": at}}) + "\n")
                topics[topic] = topics.get(topic, 0) + 1
                if topic == ws.WORLD:
                    rows.append((at, topic, ws.people(body)))
                    body = json.dumps({"people": [], "quiet_hours": json.loads(body).get("quiet_hours", False)})
                elif topic in (ws.FACES, ws.PRESENCE):
                    rows.append((at, topic, json.loads(body)))
                header = {"topic": topic, "kind": "latest", "enc": "json", "source": SOURCES.get(topic, "record"), "boot": "0123456789abcdef",
                          "seq": topics[topic], "at_us": at_us, "at_unix_ms": at}
                to.write(json.dumps({"n": len(rows), "recv_us": at_us, "header": header, "payload_b64": base64.b64encode(body.encode()).decode()}) + "\n")
    return ahead, rows, topics


def by_world(program, recording, ahead, folder):
    """`world/state` as this world gives it: (wall clock, whose each passing id is)."""
    with open(pathlib.Path(folder) / "said", "w+") as said:
        run = subprocess.run([program, "replay", str(recording)], stdout=said, stderr=subprocess.PIPE, text=True)
        said.seek(0)
        moments = [json.loads(line) for line in said]
    if run.returncode or not moments:
        sys.exit("pai-world: " + run.stderr[-300:])
    return [((one["at_us"] + ahead) // 1000, whose(one["replayed"])) for one in moments], run.stderr.strip()


class Whose(dict):
    """Whose each passing id is; and which of them are within reach of the lamp, as the world says."""
    near = frozenset()


def whose(state):
    people = [one for one in state.get("people") or [] if one.get("track")]
    names = Whose({name: one["track"] for one in people for name in one.get("ids") or []})
    names.near = frozenset(name for one in people if one.get("near") for name in one.get("ids") or [])
    return names


def count(program, names, ends, reasons):
    with tempfile.TemporaryDirectory(prefix="this-world-") as folder:
        recording = pathlib.Path(folder) / "rec.jsonl"
        ahead, rows, topics = record(names, ends, recording)
        new, said = by_world(program, recording, ahead, folder)
    missing = [topic for topic in WANTED if topic not in topics]
    print(f"{len(rows)} messages of faces, presence and world. " + (f"**Not in the record: {', '.join(missing)}**" if missing else "All it leans on is there."))
    print(said.split("; ", 1)[-1] + "\n")
    fresh = iter(new)
    again = [(at, topic, next(fresh)[1] if topic == ws.WORLD else body) for at, topic, body in rows]
    ways = {"by the lamp's world, that day": ws.replay(rows)[0]["by the world's number"], "by this build's world": ws.replay(again)[0]["by the world's number"]}
    table = {}
    for name, way in ways.items():
        went, opened = way.did["the same number"], sum(way.did.values()) - way.did["over 120 s"]
        back = way.took_back["after it went on for them"]
        table[name] = ws.anew(way), opened, way.wrong, back, went
        print(f"**{name}:** opened again {opened} times, began anew {ws.anew(way)}; a number taken back at another time: {way.took_back['at another time']}")
        for what, n in way.did.most_common():
            print(f"- {what}: {n}")
        print()
    if reasons == "handed":
        return handed(*why(again))
    if reasons == "near":
        return near(*why(again), *why(again, ByReach()))
    if reasons:
        return tell(*why(again))
    word = lambda ok: "held" if ok else "**missed**"  # noqa: E731
    then, now = table.values()
    print(f"- the lamp's world as in the fourth run, 159 of 464 within 2: {word(abs(then[0] - 159) <= 2 and abs(then[1] - 464) <= 2)}")
    print(f"- this world: {now[0]} of {now[1]} anew · bar 1 in 10: {word(now[1] and now[0] * 10 <= now[1])}")
    print(f"- fewer than by the lamp's world, by share: {word(now[0] * then[1] < then[0] * now[1])}")
    print(f"- went on for one who had been in view beside them: {now[2]} of {now[4]} · bar 1 in 20: {word(now[2] * 20 <= now[4])}")
    print(f"- went on by a number that was taken back: {now[3]} of {now[4]} · bar 1 in 20: {word(now[3] * 20 <= now[4])}")


class Why(ws.ByNumber):
    """`ByNumber`, and of each sitting begun anew for another number: whose it had been, and who was there."""
    def __init__(self):
        super().__init__()
        self.anew, self.seen, self.now, self.ids_now, self.had, self.own = [], [], 0, [], 0, {}
        self.handed, self.since_when = [], 0

    def step(self, now, faces, closed, whose):
        self.now, self.ids_now, self.whose_now, self.gone = now, [face["id"] for face in faces], whose, self.since
        self.high = {face["id"]: face["ymax"] - face["ymin"] for face in faces}
        self.seen.append((now, frozenset(whose[name] for name in self.ids_now if name in whose), frozenset(self.ids_now)))
        super().step(now, faces, closed, whose)
        if self.whose and not closed and any(whose.get(name) == self.whose for name in self.ids_now):
            self.own[self.whose] = now         # when each last sat there as the one whose sitting it was

    def begin(self, whose, face=None):
        n = self.did["begins anew: another number"]
        if n > self.had:
            self.had = n
            self.anew.append({"at": self.now, "gone": self.gone, "was": self.whose, "was_ids": set(self.ids), "ids": self.ids_now, "high": self.high,
                              "now": {self.whose_now[name] for name in self.ids_now}, "own": dict(self.own)})
        elif whose and self.whose and face != self.face:
            # Somebody else is alone in view while it is open: `keep.rs` goes on, and now it is theirs, with all that was seen of the one before.
            self.handed.append({"at": self.now, "was": self.whose, "was_ids": set(self.ids), "ids": [face], "high": self.high, "had_s": (self.now - self.since_when) / 1000})
        if whose != self.whose:
            self.since_when = self.now
        super().begin(whose, face)


class ByReach(Why):
    """`Why`, where only somebody within reach takes a sitting from whoever has it: another number further off is passed over, as if nobody were in view."""
    def __init__(self):
        super().__init__()
        self.passed = 0

    def step(self, now, faces, closed, whose):
        if self.whose:
            at_the_lamp = [face for face in faces if whose.get(face["id"], self.whose) == self.whose or face["id"] in getattr(whose, "near", ())]
            self.passed += len(at_the_lamp) < len(faces)
            closed, faces = closed or not at_the_lamp, at_the_lamp
        super().step(now, faces, closed, whose)


def one_person(rows):
    """What the eyes said of the passing ids by their print, over the whole day: the same as, and somebody else than."""
    up, unlike = {}, set()

    def top(name):
        while up.get(name, name) != name:
            name = up[name]
        return name
    for _, topic, body in rows:
        if topic == ws.FACES:
            for name, before in (body.get("again") or {}).items():
                up[top(name)] = top(before)
            for name, others in (body.get("unlike") or {}).items():
                unlike |= {(name, other) for other in others}
    return top, {(top(a), top(b)) for a, b in unlike} | {(top(b), top(a)) for a, b in unlike}


# How well the eyes had a face, the worst first. By their code (`Ids::unprinted`, `who::NEAR_ENOUGH`, `who::REFOUND_RETRY`): one under a tenth of the
# picture high gets no print; the nearest is asked for again and again, and each other near one is printed once in its life; one poor print tells nothing.
HAD = ("too small for a print", "tall enough for under half a second", "never the nearest: one print at most", "the nearest, and never turned to it",
       "the nearest, and turned to it")


def how_well(rows):
    """Of each passing id, how well the eyes had its face."""
    tall = {}
    for at, topic, body in rows:
        if topic == ws.FACES:
            faces = [(face["ymax"] - face["ymin"], face) for face in body.get("faces") or []]
            most = max((high for high, _ in faces), default=0)
            for high, face in faces:
                if high >= 0.1:
                    tall.setdefault(face["id"], []).append((at, high == most, bool(face.get("facing"))))

    def had(name):
        looks = tall.get(name)
        if not looks:
            return 0
        if looks[-1][0] - looks[0][0] < 500:
            return 1
        nearest = [facing for _, first, facing in looks if first]
        return 2 if not nearest else 4 if any(nearest) else 3
    return had


def why(rows, way=None):
    """What the sittings begun anew for another number are: somebody else, or the same person under a new number."""
    way = way or Why()
    faces, looked, someone, held, whose = [], 0, False, False, {}
    for at, topic, body in rows:            # as `whose_sitting.replay`
        if topic == ws.FACES:
            faces, looked = list(body.get("faces") or []), at
        elif topic == ws.PRESENCE:
            someone = held = bool(body.get("someone")) or held and body.get("nobody_s", ws.HELD) < ws.HELD
        else:
            whose = body
        fresh = faces if at - looked <= ws.STALE else []
        way.step(at, fresh, not fresh or not someone, whose)
    top, unlike = one_person(rows)
    had, pairs = how_well(rows), {}
    looks = {}
    for at, topic, body in rows:
        if topic == ws.FACES:
            for face in body.get("faces") or []:
                looks.setdefault(face["id"], []).append(at)
    table, first = {}, {}
    for at, numbers, _ in way.seen:
        for number in numbers:
            first.setdefault(number, at)
    def what_the_eyes_said(one):
        was, here = {top(name) for name in one["was_ids"]}, {top(name) for name in one["ids"]}
        return ("the same person, by the eyes" if was & here else "somebody else, by the eyes" if here and all(any((a, b) in unlike for b in was) for a in here)
                else "the eyes never said")

    way.handed_on = {}
    for one in way.handed:
        row = way.handed_on.setdefault(what_the_eyes_said(one), dict.fromkeys(("all", "near", "minute", "back"), 0))
        row["all"] += 1
        row["near"] += any(one["high"].get(name, 0) >= 0.1 for name in one["ids"])
        row["minute"] += one["had_s"] >= 60
        row["back"] += any(one["was"] in numbers for at, numbers, _ in way.seen if one["at"] < at <= one["at"] + ws.KEEP)
    for one in way.anew:
        said = what_the_eyes_said(one)
        row = table.setdefault(said, dict.fromkeys(("all", "near", "back", "short", "new", "quick"), 0))
        row["all"] += 1
        if said == "the eyes never said":
            pair = (max((had(name) for name in one["was_ids"]), default=0), max((had(name) for name in one["ids"]), default=0))
            pairs[pair] = pairs.get(pair, 0) + 1
        row["near"] += any(high >= 0.1 for high in one["high"].values())
        row["back"] += any(one["at"] - one["own"].get(number, -ws.KEEP * 9) <= ws.KEEP for number in one["now"])
        row["short"] += all(looks[name][-1] - looks[name][0] < 1000 for name in one["ids"])
        row["new"] += all(first[number] >= one["at"] - 5000 for number in one["now"])
        row["quick"] += one["at"] - (one["gone"] or one["at"]) <= 10_000
    way.pairs = pairs
    return way, table


def tell(way, table):
    pairs = way.pairs
    print(f"\n**The {len(way.anew)} begun anew for another number, by this build's world**\n")
    print("| who is there now | times | a face a tenth of the picture high | seen for under 1 s in all | a number never told before | within 10 s of the closing | had a sitting of their own less than 120 s ago |")
    print("|---|---:|---:|---:|---:|---:|---:|")
    for said, row in sorted(table.items(), key=lambda one: -one[1]["all"]):
        print(f"| {said} | {row['all']} | {row['near']} | {row['short']} | {row['new']} | {row['quick']} | **{row['back']}** |")
    if way.anew:
        back = sum(row["back"] for row in table.values())
        print(f"\n- would have kept their own times, had each number its own: {back} of {len(way.anew)}")
    print("\n**The eyes never said: how well they had the two faces.** Down, the one the sitting was for; across, the one that is there now\n")
    print("| | " + " | ".join(HAD) + " |\n|---|" + "---:|" * len(HAD))
    for was, name in enumerate(HAD):
        print(f"| {name} | " + " | ".join(str(pairs.get((was, now), 0)) for now in range(len(HAD))) + " |")
    both = sum(n for pair, n in pairs.items() if min(pair) >= 2)
    once = sum(n for pair, n in pairs.items() if min(pair) == 2)
    never = sum(n for pair, n in pairs.items() if min(pair) < 2)
    print(f"\n- one of the two had no print at all, or hardly: {never} of {sum(pairs.values())}")
    print(f"- both could be printed, and one of them once at most, as it was never the nearest: {once}")
    print(f"- both were the nearest and could be printed again and again, and still nothing was told: {both - once}")



def handed(way, _):
    """`--handed`. Bar, set on 29 Dec before the run: 20 or more that the eyes don't call the same person, and it is mended."""
    print(f"\n**Handed on without beginning anew: {len(way.handed)} times.** The one it was isn't in view, another number is alone there, and nothing closed between\n")
    print("| who has it now | times | a face a tenth of the picture high | the one before had had it for a minute or more | the one before is in view again within 120 s |")
    print("|---|---:|---:|---:|---:|")
    for said, row in sorted(way.handed_on.items(), key=lambda one: -one[1]["all"]):
        print(f"| {said} | {row['all']} | {row['near']} | {row['minute']} | {row['back']} |")
    others = len(way.handed) - way.handed_on.get("the same person, by the eyes", {"all": 0})["all"]
    print(f"\n- not the same person by the eyes: {others} · bar 20: {'it is mended' if others >= 20 else 'it is left'}")


def near(way, table, reach, its):
    """The bars of `--near`, set on 29 Dec before the run."""
    tell(way, table)
    tell(reach, its)
    opened = lambda one: sum(one.did.values()) - one.did["over 120 s"]  # noqa: E731
    word = lambda ok: "held" if ok else "**missed**"  # noqa: E731
    was, now, went = ws.anew(way), ws.anew(reach), reach.did["the same number"]
    print(f"\n**Only somebody within reach takes the sitting:** opened again {opened(reach)} times, began anew {now} · before {was} of {opened(way)} · looks with "
          f"somebody further off passed over: {reach.passed}")
    print(f"- at least 47 fewer begun anew: {was - now}, {word(was - now >= 47)}")
    print(f"- at most 1 in 10 anew: {word(now * 10 <= opened(reach))}")
    print(f"- over 120 s without the one who sits there, at most 5 more: {way.did['over 120 s']} and {reach.did['over 120 s']}, "
          f"{word(reach.did['over 120 s'] <= way.did['over 120 s'] + 5)}")
    print(f"- went on for one who had been beside them, at most 1 in 20: {reach.wrong} of {went}, {word(reach.wrong * 20 <= went)}")
    back = reach.took_back["after it went on for them"]
    print(f"- went on by a number that was taken back, at most 1 in 20: {back} of {went}, {word(back * 20 <= went)}")


def test_why():
    def face(name):
        return {"id": name, "xmin": 0.4, "xmax": 0.5, "ymin": 0.3, "ymax": 0.5}

    def play(looks, **eyes):
        rows = []
        for n, (seen, whose) in enumerate(looks):
            at = 1_000_000 + n * 1000
            rows += [(at, ws.PRESENCE, {"someone": bool(seen), "nobody_s": 0 if seen else 3}), (at + 1, ws.FACES, {"faces": seen, **(eyes if seen else {})}), (at + 2, ws.WORLD, whose)]
        return why(rows)[1]
    a, away, b, again = ([face("f1")], {"f1": "a"}), ([], {}), ([face("f2")], {"f2": "b"}), ([face("f3")], {"f3": "a"})
    assert play([a, a, away, away, b, b, away, again])["the eyes never said"]["back"] == 1, "the one who comes back had their own; the other sat there for the first time"
    assert play([a, a, away, away, b, b], unlike={"f2": ["f1"]})["somebody else, by the eyes"]["back"] == 0, "somebody else sits there now"
    assert play([a, a, away, away, b, b], again={"f2": "f1"})["the same person, by the eyes"]["all"] == 1, "the world has split them"
    assert play([a, a] + [away] * 8 + [again]) == {}, "the same number is no sitting begun anew"

    def passed(looks):
        rows = []
        for n, (seen, names) in enumerate(looks):
            at = 1_000_000 + n * 1000
            rows += [(at, ws.PRESENCE, {"someone": bool(seen), "nobody_s": 0}), (at + 1, ws.WORLD, names), (at + 2, ws.FACES, {"faces": seen})]
        return len(why(rows)[0].handed)
    both = ([face("f1"), face("f2")], {"f1": "a", "f2": "b"})
    assert passed([a, a, both, (b[0], both[1]), (b[0], both[1])]) == 1, "whoever stays has it now"
    assert passed([a, a, both, a, a]) == 0, "whoever it was stays"
    assert passed([a, a, away, away, away, b, b]) == 0, "that one begins anew, and is counted there"

    def by_reach(looks):
        rows = []
        for n, (seen, names, close) in enumerate(looks):
            at, whose_ = 1_000_000 + n * 1000, Whose(names)
            whose_.near = frozenset(close)
            rows += [(at, ws.PRESENCE, {"someone": bool(seen), "nobody_s": 0 if seen else 3}), (at + 1, ws.WORLD, whose_), (at + 2, ws.FACES, {"faces": seen})]
        return ws.anew(why(rows)[0]), ws.anew(why(rows, ByReach())[0])
    sits, gone, far, takes = (*a, ["f1"]), (*away, []), (*b, []), (*b, ["f2"])
    assert by_reach([sits, sits, gone, gone, far, far, gone, (*again, ["f3"])]) == (2, 0), "somebody at the back of the room takes nobody's place"
    assert by_reach([sits, sits, gone, gone, takes, takes]) == (1, 1), "whoever comes to the lamp does"
    assert by_reach([sits, sits, gone, gone, (*again, []), (*again, [])]) == (0, 0), "whoever sits there may lean back"
    print("test of why: green")
    big = lambda name, **more: {"id": name, "xmin": 0.4, "xmax": 0.6, "ymin": 0.2, "ymax": 0.5, **more}  # noqa: E731
    small = {"id": "s", "xmin": 0.1, "xmax": 0.12, "ymin": 0.2, "ymax": 0.25}
    rows = [(at * 400, ws.FACES, {"faces": [big("near", facing=True), {**big("beside"), "ymax": 0.4}, small]}) for at in range(5)]
    rows += [(3_000, ws.FACES, {"faces": [big("short")]}), (3_100, ws.FACES, {"faces": [big("short")]})]
    rows += [(5_000 + at * 400, ws.FACES, {"faces": [big("turned", facing=False)]}) for at in range(5)]
    had = how_well(rows)
    assert [had(name) for name in ("s", "short", "beside", "turned", "near")] == [0, 1, 2, 3, 4]


def test(program, names):
    """A real recording straight through the world, and made into `bus.jsonl` and back: the same numbers for the same faces."""
    for name in names:
        with tempfile.TemporaryDirectory(prefix="this-world-") as folder:
            folder = pathlib.Path(folder)
            straight, said = by_world(program, name, 0, folder)
            with open(folder / "bus.jsonl", "w") as flat:
                for at, _, topic, body in lines(name):
                    flat.write(json.dumps({"t": topic, "at": at, "b": json.loads(body)}) + "\n")
            ahead, _, _ = record([folder / "bus.jsonl"], (None, None), folder / "again.jsonl")
            back, said_back = by_world(program, folder / "again.jsonl", ahead, folder)
        same = sum(one[1] == other[1] for one, other in zip(straight, back))
        assert same == len(straight) == len(back) and said.split("; ", 1)[-1] == said_back.split("; ", 1)[-1], (same, len(straight), len(back), said, said_back)
        print(f"{same} of {len(straight)} moments the same, {sum(bool(one[1]) for one in straight)} with somebody; {said.split('; ', 1)[-1]}")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("program")
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--why", action="store_true", help="what the sittings begun anew for another number are")
    ask.add_argument("--near", action="store_const", const="near", dest="why", help="and what comes of it if only somebody within reach takes the sitting")
    ask.add_argument("--handed", action="store_const", const="handed", dest="why", help="how often it goes on for somebody else without beginning anew")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to")
    ask.add_argument("--day")
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    if args.test:
        test_why()
        return test(args.program, args.files)
    day = args.day or datetime.datetime.now(ws.ZONE).date().isoformat()
    ends = [datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ws.ZONE).timestamp() * 1000 if at else None for at in (args.since, args.to)]
    count(args.program, sorted(args.files, key=lambda name: next(lines(name), (0,))[0]), ends, args.why)


if __name__ == "__main__":
    main()
