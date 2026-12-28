#!/usr/bin/env python3
"""Does a face stay itself? How many passing ids the eyes gave the near faces, what became of each, and whether the world took the eyes' word.
From the bus's record of one day; no model is asked, nothing is written down.

    python3 -B -I same_face.py --from 16:03 --to 16:54 [--day YYYY-MM-DD] FILE...
    python3 -B -I same_face.py --test

FILE: `bus.jsonl` ({"t", "at", "b"} a line) or `pai-bus record` ({"header", "payload_b64"}), packed or not. It prints counts and seconds: no id, name, place or time of day.

A near face is a tenth of the picture tall or more, as the eyes have it (they print no other). A new id is told by the eyes as `again` (its print: here before), as
`follows` (one was lost right there under 1.5 s before), or as neither: then the world has somebody new, unless exactly one was lost last.
**What it is to show, before any run:**
- *the eyes lose them:* most of the ids are neither, though their face could be read (turned to the lamp, seen for 2 s or longer)
- *the eyes had no chance:* most of those that are neither were turned aside or seen for a moment only
- *the eyes forget them:* none comes back as `again` once 16 others or more came since (they keep 16 people), though many do before that
- *the world doesn't take their word:* ids told as `again` or `follows` have a number of their own in `world/state`"""
import argparse, base64, collections, datetime, gzip, json, re, sys  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
FACES, STATE = "humans/faces/tracked", "world/state"
NEAR, KEPT, TURNED = 0.1, 16, 0.52  # radians, some 30°
TOPIC = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"')


def messages(name):
    """(ms, topic, body) of the two topics in one file; a line that can't be read is counted under None."""
    with open(name, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(name, "rt", errors="replace") as lines:
        try:
            for text in lines:
                found = TOPIC.search(text[:600]) or TOPIC.search(text[-300:])
                if not found or found[1] not in (FACES, STATE):
                    continue
                try:
                    one = json.loads(text)
                    if "payload_b64" in one:
                        yield one["header"]["at_unix_ms"], one["header"]["topic"], json.loads(base64.b64decode(one["payload_b64"]))
                    elif "b" in one:
                        yield one["at"], one["t"], one["b"]
                except (ValueError, KeyError, TypeError):
                    yield 0, None, None
        except EOFError:        # one still being written
            pass


class Id:
    def __init__(self, at):
        self.first = self.last = at
        self.near = self.turned_to = 0
        self.tall, self.beside, self.said, self.since, self.tracks = 0.0, 0, None, None, []
        self.why = None


def why(ids, new, was, at, in_look, people):
    """What may keep the world from going on with `was`, as the eyes say so for the first time. `people`: each id's number in the world, and when it last had it."""
    if was not in people:
        return "the world never had the one it was" + ("" if was in ids else ", nor was that one near in this recording")
    number, had = people[was]
    if any(people.get(name, (None,))[0] == number for name in in_look if name != new):
        return "that number was in view under another face"
    if new not in in_look:
        return "the new face was out of view by then"
    away = (ids[new].first - had) / 1000
    return "it had been away " + ("under a minute" if away < 60 else "1 to 10 minutes" if away < 600 else "longer")


def count(rows):
    ids, order, most, bad, looks, people = {}, [], 0, 0, 0, {}
    for at, topic, body in rows:
        if topic is None:
            bad += 1
        elif topic == FACES:
            looks += 1
            faces = body.get("faces") or []
            near = [one for one in faces if one["ymax"] - one["ymin"] >= NEAR]
            most = max(most, len(near))
            for one in near:
                name = one["id"]
                if name not in ids:
                    ids[name] = Id(at)
                    ids[name].beside = len(near) - 1
                    order.append(name)
                face = ids[name]
                face.last = at
                face.near += 1
                face.tall = max(face.tall, one["ymax"] - one["ymin"])
                face.turned_to += one.get("yaw") is not None and abs(one["yaw"]) <= TURNED
                if one.get("follows") and not face.said:
                    face.said = "follows"
            for new, was in (body.get("again") or {}).items():
                if new in ids and ids[new].said != "again":
                    ids[new].said = "again"
                    ids[new].why = why(ids, new, was, at, [one["id"] for one in faces], people)
                    if was in ids:
                        ids[new].since = sum(1 for other in order if ids[was].last < ids[other].first < ids[new].first)
        else:
            for one in body.get("people") or []:
                for name in one.get("ids") or []:
                    if one.get("track"):
                        people[name] = one["track"], at
                    if name in ids and one.get("track") and one["track"] not in ids[name].tracks:
                        ids[name].tracks.append(one["track"])
    return ids, order, most, bad, looks


def seconds(face):
    return (face.last - face.first) / 1000


def show(result):
    ids, order, most, bad, looks = result
    print(f"{looks} looks, {bad} lines not read. Near faces: **{len(ids)} passing ids**, at most {most} in one look.")
    if not ids:
        return
    said = collections.Counter(face.said or "neither" for face in ids.values())
    print("The eyes say of a new id: " + ", ".join(f"{what} {said[what]}" for what in ("again", "follows", "neither")) + ".")
    print("\n| | ids | under 0.5 s | 0.5 to 2 s | 2 s and more | seen for, middle | never turned to it within 30° | tallest, middle | nobody else near as it came |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    for what in ("again", "follows", "neither"):
        those = [face for face in ids.values() if (face.said or "neither") == what]
        if those:
            long, tall = sorted(map(seconds, those)), sorted(face.tall for face in those)
            print(f"| {what} | {len(those)} | {sum(s < 0.5 for s in long)} | {sum(0.5 <= s < 2 for s in long)} | {sum(s >= 2 for s in long)} | {long[len(long) // 2]:.1f} s "
                  f"| {sum(not face.turned_to for face in those)} | {tall[len(tall) // 2]:.2f} | {sum(not face.beside for face in those)} |")
    could = [face for face in ids.values() if not face.said and seconds(face) >= 2 and face.turned_to]
    print(f"\n- **Could be read and was told as nobody's:** {len(could)} ids, seen 2 s or more and turned to it at least once.")
    since = sorted(face.since for face in ids.values() if face.since is not None)
    print(f"- **How many new near ids came between their going and their `again`,** of {len(since)}: "
          + (f"none {sum(n == 0 for n in since)}, 1 to 5 {sum(1 <= n <= 5 for n in since)}, 6 to {KEPT - 1} {sum(6 <= n < KEPT for n in since)}, {KEPT} and more {sum(n >= KEPT for n in since)}; the most {since[-1]}" if since else "nobody came back"))
    told = [face for face in ids.values() if face.tracks]
    numbers = {face.tracks[-1] for face in told}
    print(f"- **The world:** {len(told)} of these ids are in its people, under **{len(numbers)} numbers**.")
    seen, own = set(), collections.Counter()
    for name in order:
        face = ids[name]
        if face.tracks:
            own[face.said or "neither", face.tracks[-1] in seen] += 1
            seen.update(face.tracks)
    seen, reasons = set(), collections.Counter()
    for name in order:
        face = ids[name]
        if face.tracks:
            if face.why:
                reasons[face.why, face.tracks[-1] in seen] += 1
            seen.update(face.tracks)
    print("- **Those told as `again`, by what stood in the way** (went on · a number of their own):")
    for reason in sorted({reason for reason, _ in reasons}):
        print(f"  - {reason}: {reasons[reason, True]} · {reasons[reason, False]}")
    for what in ("again", "follows", "neither"):
        if own[what, True] + own[what, False]:
            print(f"  - {what}: {own[what, True]} went on under a number that was there, {own[what, False]} got one of their own")


def test():
    def look(at, *faces, **more):
        return at, FACES, {"faces": [{"id": name, "ymin": 0.1, "ymax": 0.1 + tall, "confidence": 0.9, "yaw": yaw, **extra} for name, tall, yaw, extra in faces], **more}
    rows = [look(0, ("f1", 0.2, 0, {}), ("f9", 0.05, 0, {})), look(3000, ("f1", 0.2, 0, {})),
            (3100, STATE, {"people": [{"track": "f1", "ids": ["f1"]}]}),
            look(4000, ("f2", 0.2, 1.0, {"follows": "f1"})), look(9000, ("f3", 0.2, 0, {})),
            look(20000, ("f4", 0.2, 0, {}), again={"f4": "f1"}), look(23000, ("f4", 0.2, 0, {}), again={"f4": "f1"}),
            (23100, STATE, {"people": [{"track": "f1", "ids": ["f1", "f4"]}, {"track": "f3", "ids": ["f3"]}]}), (0, None, None)]
    ids, order, most, bad, looks = count(rows)
    assert (order, most, bad, looks) == (["f1", "f2", "f3", "f4"], 1, 1, 6), "one that is far is none of them"
    assert [ids[name].said for name in order] == [None, "follows", None, "again"]
    assert (ids["f4"].since, ids["f2"].turned_to, seconds(ids["f1"])) == (2, 0, 3.0)
    assert ids["f4"].why == "it had been away under a minute"
    faces = {"f8": Id(700000), "f1": Id(0)}
    for was, at, in_look, people, says in (("f7", 1, ["f8"], {}, "the world never had the one it was, nor was that one near in this recording"), ("f1", 1, ["f8"], {}, "the world never had the one it was"),
                                           ("f1", 1, ["f8", "f2"], {"f1": ("a", 1), "f2": ("a", 1)}, "that number was in view under another face"),
                                           ("f1", 1, [], {"f1": ("a", 1)}, "the new face was out of view by then"), ("f1", 1, ["f8"], {"f1": ("a", 1)}, "it had been away longer"),
                                           ("f1", 1, ["f8"], {"f1": ("a", 600000)}, "it had been away 1 to 10 minutes")):
        assert why(faces, "f8", was, at, in_look, people) == says
    assert (ids["f4"].tracks, ids["f2"].tracks) == (["f1"], [])
    show((ids, order, most, bad, looks))
    print("\nthe script's own test: green")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to", dest="until", default="23:59")
    ask.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    ask.add_argument("files", nargs="*")
    asked = ask.parse_args()
    if asked.test:
        return test()
    if not asked.files or not asked.since:
        ask.error("--from and at least one file")
    since, until = (datetime.datetime.strptime(f"{asked.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000 for clock in (asked.since, asked.until))
    rows = [row for name in asked.files for row in messages(name) if row[1] is None or since <= row[0] <= until]
    show(count(sorted(rows, key=lambda row: row[0])))


if __name__ == "__main__":
    sys.exit(main())
