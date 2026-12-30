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
import argparse, base64, datetime, gzip, heapq, importlib.util, json, pathlib, re, shutil, subprocess, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("whose_sitting", HERE / "whose_sitting.py")
ws = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ws)

NOT_READ = ("camera/", "mic2/", "mic/")         # large, and nothing of the world's
SOURCES = {ws.WORLD: "lamp_world", "body/hand": "body", "body/motors": "body"}       # the world asks who said these
WANTED = ("humans/faces/tracked", "humans/bodies/tracked", "room/presence", "body/now", "body/posture", "gate/senses", "hearing/line", "act/turns")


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


# What `pai-world` takes in (`Input::ALL`, bdf4432363), and its own word. The rest of a day is most of it, and is passed over by its name, unread.
READS = frozenset("""world/state
    account/state act/progress act/request act/turns air/state attention/focus body/gesture body/hand body/motors body/now body/posture call/open
    call/verdict consent/state controls/gesture controls/pet controls/state controls/touch controls/touch_state ears/classes ears/sudden
    expression/state eyes/light gate/hold gate/muted gate/senses hearing/heard hearing/line hearing/turn humans/bodies/tracked humans/doing
    humans/doing_more humans/doing_now humans/faces/tracked humans/familiar humans/gestures humans/posture light/command light/drawn light/show
    light/sign light/state memory/forgot memory/forgot_one mind/decision mind/state name/heard robot/health room/activity room/presence room/stood_up
    schedule/due schedule/next setup/meeting setup/zone speaker/played stop/heard talk/state tasks/progress tasks/sign_in tasks/status update/status
    voice/line voice/now voice/playout voice/state
""".split())
NAMED = re.compile(r'"(?:topic|t)": ?"([^"\\]+)"')
WHEN = re.compile(r'"(?:at_unix_ms|at)": ?(\d+)')


def in_order(names, folder, ends=(None, None)):
    """What lies in the window, all the files as one, in the order the recorder had it: a day may be written as one file a topic, and all faces before all the
    world is no day (Light on #13080, 29 Dec). Two rows of one millisecond told the other way round can turn a sitting begun anew into one kept (Arena, the same
    day), so it goes by `recv_us` and `n`, in a single file too. A plain record has only the time it was sent. Each line stays as it is, a broken one right
    behind the one before it: whoever reads the file has to see it.

    The lamp's own clock begins anew with the lamp, and a world that is played across that carries people over it who weren't there (Results, the same day): a
    window with such a break in it isn't counted. One recording may hold several stretches, each with its clock; the one the window is in is told by its rows."""
    openers, first = [], []

    def timed(n, name):
        key, at = (0, 0), None
        with open(name, "rb") as plain:
            packed = plain.read(2) == b"\x1f\x8b"
        with (gzip.open if packed else open)(name, "rt", errors="replace") as texts:
            for i, text in enumerate(texts):
                named, when = NAMED.search(text, 0, 600), WHEN.search(text, 0, 600)
                if named and named[1] not in READS:
                    continue
                if when and (ends[0] is not None and int(when[1]) < ends[0] or ends[1] is not None and int(when[1]) > ends[1]):
                    at = int(when[1])
                    continue
                try:
                    one = json.loads(text)
                    if "recording" in one:
                        openers.append(one["recording"])
                        continue
                    at = one["header"]["at_unix_ms"] if "header" in one else one.get("at", at)
                    if at is not None and (ends[0] is not None and at < ends[0] or ends[1] is not None and at > ends[1]):
                        continue
                    if "recv_us" in one:
                        key = (one["recv_us"], one.get("n") or 0)
                        if "header" in one and one["header"]["topic"] in (ws.FACES, ws.PRESENCE, ws.WORLD):
                            sent = one["header"]["at_us"]
                            first.append((sent, at)) if not first else None
                            if abs((at - first[0][1]) * 1000 - (sent - first[0][0])) > 10_000_000:
                                sys.exit("No count: the lamp began anew within the window, or its clock was set. One stretch at a time, please, by --from and --to.")
                    elif "header" in one:
                        key = max(key, (one["header"]["at_us"], 0))
                    else:
                        key = max(key, (one.get("at", 0), 0))
                except (ValueError, KeyError, TypeError, AttributeError):
                    if at is not None and (ends[0] is not None and at < ends[0] or ends[1] is not None and at > ends[1]):
                        continue
                yield key, n, i, text if text.endswith("\n") else text + "\n"

    def settled(rows):
        """A file sorted by the time a message was sent is out of the order it came in by little: ten seconds are held back and put right."""
        held, out = [], (0, 0)
        for row in rows:
            heapq.heappush(held, row)
            while held[0][0][0] < row[0][0] - 10_000_000:
                out = held[0][0]
                yield heapq.heappop(held)
            if row[0] < out:
                sys.exit("No count: the rows are more than ten seconds out of the order they were received in.")
        while held:
            yield heapq.heappop(held)
    body, out = pathlib.Path(folder) / "rows.jsonl", pathlib.Path(folder) / "in-order.jsonl"
    with open(body, "w") as to:
        to.writelines(row[-1] for row in heapq.merge(*(settled(timed(n, name)) for n, name in enumerate(names))))
    with open(out, "w") as to, open(body) as rows:
        if first:
            recv_us, at = first[0]
            mine = [one for one in openers if abs((at - one["recv_unix_ms"]) * 1000 - (recv_us - one["recv_us"])) <= 10_000_000]
            to.write(json.dumps({"recording": mine[0] if mine else {"format": 1, "boot": None, "recv_us": recv_us, "recv_unix_ms": at}}) + "\n")
        shutil.copyfileobj(rows, to)
    body.unlink()
    return [out]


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
        # A day may lie there as one file a topic: by time and not file behind file, else each topic has a world of its own (the PM on #13196, 30 Dec: some forty).
        for at, _, topic, body in heapq.merge(*map(lines, names), key=lambda row: row[0]):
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
    if reasons == "each":
        return each(why(again, Each())[0], why(again, ByReach())[0])
    if reasons == "left":
        reach, its = why(again, ByReach())
        near(*why(again), reach, its)
        print("\n**What is still handed on, with only somebody within reach taking it:**")
        return handed(reach, its)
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
    """`Why`, where only somebody within reach takes a sitting from whoever has it: another number further off is passed over, as if nobody were in view.
    Never the very face it was last on, whatever number that has now (`sitting_of` in `watch.rs`)."""
    def __init__(self):
        super().__init__()
        self.passed = 0

    def step(self, now, faces, closed, whose):
        if self.whose:
            at_the_lamp = [face for face in faces if whose.get(face["id"], self.whose) == self.whose or face["id"] == self.face or face["id"] in getattr(whose, "near", ())]
            self.passed += len(at_the_lamp) < len(faces)
            closed, faces = closed or not at_the_lamp, at_the_lamp
        super().step(now, faces, closed, whose)


class Each(ByReach):
    """`ByReach`, where whoever takes the place has their own times, and the first one's are set aside for the 120 s (`Seat::step` in `keep.rs`)."""
    def __init__(self):
        super().__init__()
        self.aside, self.open_at, self.changes = {}, 0, []

    def step(self, now, faces, closed, whose):
        self.was = self.whose, self.open_at, len(self.anew), len(self.handed)
        self.alone = whose.get(faces[0]["id"]) if len(faces) == 1 else None
        super().step(now, faces, closed, whose)
        was, left, anew, handed_on = self.was
        self.aside = {one: at for one, at in self.aside.items() if now - at < ws.KEEP}
        if (len(self.anew), len(self.handed)) != (anew, handed_on):
            last = self.anew[-1] if len(self.anew) > anew else self.handed[-1]
            self.aside[was] = left
            self.changes.append({**last, "back": self.aside.pop(self.alone, None) is not None, "closed": len(self.anew) > anew})
        if self.whose and not closed:
            self.open_at = now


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

    for one in getattr(way, "changes", ()):
        one["said"] = what_the_eyes_said(one)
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
        row["near"] += any(high >= 0.1 for high in one["high"].values())
        row["back"] += any(one["at"] - one["own"].get(number, -ws.KEEP * 9) <= ws.KEEP for number in one["now"])
        row["short"] += all(looks[name][-1] - looks[name][0] < 1000 for name in one["ids"])
        row["new"] += all(first[number] >= one["at"] - 5000 for number in one["now"])
        row["quick"] += one["at"] - (one["gone"] or one["at"]) <= 10_000
    return way, table


def tell(way, table):
    print(f"\n**The {len(way.anew)} begun anew for another number, by this build's world**\n")
    print("| who is there now | times | a face a tenth of the picture high | seen for under 1 s in all | a number never told before | within 10 s of the closing | had a sitting of their own less than 120 s ago |")
    print("|---|---:|---:|---:|---:|---:|---:|")
    for said, row in sorted(table.items(), key=lambda one: -one[1]["all"]):
        print(f"| {said} | {row['all']} | {row['near']} | {row['short']} | {row['new']} | {row['quick']} | **{row['back']}** |")
    if way.anew:
        back = sum(row["back"] for row in table.values())
        print(f"\n- would have kept their own times, had each number its own: {back} of {len(way.anew)}")


def handed(way, _):
    """`--handed`. Bar, set on 29 Dec before the run: 20 or more that the eyes don't call the same person, and it is mended."""
    print(f"\n**Handed on without beginning anew: {len(way.handed)} times.** The one it was isn't in view, another number is alone there, and nothing closed between\n")
    print("| who has it now | times | a face a tenth of the picture high | the one before had had it for a minute or more | the one before is in view again within 120 s |")
    print("|---|---:|---:|---:|---:|")
    for said, row in sorted(way.handed_on.items(), key=lambda one: -one[1]["all"]):
        print(f"| {said} | {row['all']} | {row['near']} | {row['minute']} | {row['back']} |")
    others = len(way.handed) - way.handed_on.get("the same person, by the eyes", {"all": 0})["all"]
    print(f"\n- not the same person by the eyes: {others} · bar 20: {'it is mended' if others >= 20 else 'it is left'}")


def each(way, reach):
    """`--each`. Bars, set on 29 Dec before the run."""
    rows = {}
    for one in way.changes:
        row = rows.setdefault((one["said"], "after nobody was in view" if one["closed"] else "with somebody in view all the time"), [0, 0])
        row[0] += 1
        row[1] += one["back"]
    print(f"\n**Whoever takes the place has their own times:** the sitting changes {len(way.changes)} times\n")
    print("| who has it now | | times | gets their own times back | begins |\n|---|---|---:|---:|---:|")
    for (said, when), (times, back) in sorted(rows.items(), key=lambda one: -one[1][0]):
        print(f"| {said} | {when} | {times} | {back} | {times - back} |")
    word = lambda ok: "held" if ok else "**missed**"  # noqa: E731
    lost = sum(one["said"].startswith("the same") and not one["back"] and not one["closed"] for one in way.changes)
    right = sum(not one["said"].startswith("the same") and not one["closed"] for one in way.changes)
    anew = sum(one["closed"] and not one["back"] for one in way.changes) + way.did["begins anew: the world has no number for it"]
    print(f"\n- begun anew after nobody was in view: {anew}, before {ws.anew(reach)} · bar no more: {word(anew <= ws.anew(reach))}")
    print(f"- with somebody in view all the time, the same person by the eyes and their times are gone: {lost}, against {right} that aren't handed somebody else's any more · "
          f"bar a third at most: {word(lost * 3 <= right)}")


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
    beside = ([face("f1"), face("f2")], {"f1": "a", "f2": "b"})

    def left(close):
        rows = []
        for n, (seen, names) in enumerate([a, a, beside, (b[0], beside[1]), (b[0], beside[1])]):
            at, whose_ = 1_000_000 + n * 1000, Whose(names)
            whose_.near = frozenset(close)
            rows += [(at, ws.PRESENCE, {"someone": True, "nobody_s": 0}), (at + 1, ws.WORLD, whose_), (at + 2, ws.FACES, {"faces": seen})]
        return len(why(rows, ByReach())[0].handed)
    assert (left(["f1"]), left(["f1", "f2"])) == (0, 1), "handed on to nobody at the back of the room, and still to whoever is at the lamp"

    def changes(looks):
        rows = []
        for n, (seen, names) in enumerate(looks):
            at, whose_ = 1_000_000 + n * 1000, Whose(names)
            whose_.near = frozenset(names)
            rows += [(at, ws.PRESENCE, {"someone": bool(seen), "nobody_s": 0 if seen else 3}), (at + 1, ws.WORLD, whose_), (at + 2, ws.FACES, {"faces": seen})]
        return [(one["closed"], one["back"]) for one in why(rows, Each())[0].changes]
    stays = (b[0], beside[1])
    assert changes([a, a, beside, stays, stays, again, again, b, b]) == [(False, False), (False, True), (False, True)], "each has their own, and gets it back"
    assert changes([a, a, beside] + [stays] * 130 + [again, again]) == [(False, False), (False, False)], "not after 120 s"
    assert changes([a, a, away, away, away, b, b, away, away, away, again, again])[0] == (True, False), "and after nobody was in view"
    known = ([face("f1")], {"f1": "earlier"}, [])
    assert by_reach([sits, sits, known, known, gone, gone, known])[1] == by_reach([sits, sits, known, known, gone, gone, known])[0], "the very face is never passed over"
    print("test of why: green")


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
    ask.add_argument("--left", action="store_const", const="left", dest="why", help="`--near`, and how often it is still handed on then")
    ask.add_argument("--each", action="store_const", const="each", dest="why", help="and what comes of it if whoever takes the place has their own times")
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
    with tempfile.TemporaryDirectory(prefix="this-world-") as folder:
        count(args.program, in_order(args.files, folder, ends), ends, args.why)


if __name__ == "__main__":
    main()
