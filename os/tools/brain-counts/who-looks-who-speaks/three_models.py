#!/usr/bin/env python3
"""Three models that were only tried on photos and played faces, held against a day with people: whose lips fit the sound (Light-ASD, `speaking.lips`),
where somebody looks (XGaze, `looking`), and the same voice again (CAM++, `sound.voice`). How often is there an answer, in time, and do they agree?
From the bus's record; no model is asked, nothing is written down. It prints counts and seconds: no word, name, id, number of a voice, place or time of day.

    python3 -B -I three_models.py --from 10:07 [--to 18:17] [--day YYYY-MM-DD] FILE...
    python3 -B -I three_models.py --test

FILE: `bus.jsonl` ({"t", "at", "b"} a line) or `pai-bus record` ({"header", "payload_b64"}), packed or not.

**No truth is recorded:** nobody wrote down who spoke. So this shows where a model is silent, late or against the others, and never by itself that it is right.
A *near* face is a tenth of the picture tall. *Turned*: its head within 30° of the camera. A *line* is one of a person's with words, a second long or more.
*Its speaker by the lips*: of the faces read in that line the one whose lips fit best, if they fit (over 0 in the middle) and nobody else's do.

**Bars, before any run.** Fewer than 20 of something have no verdict.
- lips, an answer: of lines with a near face turned to it, 8 in 10 have a second read · in time: 8 in 10 of those by 0.5 s after the line's end
- lips, one: of lines with two or more read, at most 1 in 10 have two that fit
- gaze, an answer: of looks with a near face turned to it, `looking` is said of the largest in 7 of 10
- gaze, steady: with one and the same face it changes back within a second at most 2 times a minute
- gaze and to whom: of lines for the lamp the speaker looked at it in 7 of 10, and in 3 of 10 more than of lines for others
- voice, an answer: of lines with 1.2 s of speech or more, 8 in 10 have a number
- voice and lips: two lines after each other of one face have one number in 8 of 10 · of two faces that were in view together, at most 1 in 10"""
import argparse, base64, bisect, collections, datetime, gzip, json, lzma, re, sys  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
FACES, LINE, VERDICT, WORLD, ACT = "humans/faces/tracked", "hearing/line", "call/verdict", "world/state", "act/progress"
FOCUS, VOICE = "attention/focus", "voice/state"
NEAR, TURNED, S = 0.1, 0.52, 1_000_000
TOPIC = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"')
IDS = re.compile(r'"people"\s*:\s*(?=\[)')
DECODE = json.JSONDecoder().raw_decode


DECODE = json.JSONDecoder().raw_decode
HAPPENED = re.compile(r'"happened"\s*:\s*\{[^\[\]]{0,300}?"entries"\s*:\s*(?=\[)')
PEOPLE, AT = re.compile(r'"people"\s*:\s*(?=\[)'), re.compile(r'"at"\s*:\s*(\d+)')


def people_of(text):
    """The people of a long `world/state` without reading the rest of it; None where they don't look like them. With nobody in view it has no such list at all: until 29 Dec, 05:20, such a one was
    read as if it said nothing, also of who had said each line, and most lines "not in the record" were said with nobody in view."""
    found = PEOPLE.search(text)
    people = DECODE(text, found.end())[0] if found else []
    return people if people is not None and all(isinstance(one, dict) and "track" in one for one in people) else None


def said_of(text):
    """What the world says of each line it still tells of: {line: whose face said it, or `nobody_in_view`, `not_looked`, or None}."""
    found = HAPPENED.search(text)
    if found:
        entries = DECODE(text, found.end())[0]
    else:       # something with brackets of its own stands before the list
        whole = json.loads(text)
        return said_in(whole.get("b") or whole)
    return said_by(entries)


def said_in(world):
    return said_by((world.get("happened") or {}).get("entries") or [])


def said_by(entries):
    """Whose face said it: by the number of the very face, which stands beside the line, else by the eyes' passing id, which another face may have after the eyes began anew (Arena, 29 Dec, #13080)."""
    heard = {one["ref"]: one for one in entries if isinstance(one, dict) and isinstance(one.get("heard"), dict) and one.get("ref")}
    number = lambda one: f"face {one['face']['n']}" if isinstance(one.get("face"), dict) and one["face"].get("n") is not None and one["heard"].get("face") else one["heard"].get("face")
    return {name: (one["heard"].get("seen_by"), number(one)) for name, one in heard.items()}


PACKED = {b"\x1f\x8b": gzip.open, b"\xfd7zXZ\0": lzma.open}
UNKNOWN = b"BZh", b"\x28\xb5\x2f\xfd", b"PK\x03\x04", b"7z\xbc\xaf"


def opened(name):
    """A recording's lines, plain or packed, told by what is in it and not by its name: from 31 Dec on the lamp packs its closed ones as `.xz`. One packed in a way that isn't known here is said, or it would count as an hour in
    which nothing was (Light, 8238534308 on #13270)."""
    with open(name, "rb") as plain:
        head = plain.read(4096)
    how = next((how for mark, how in PACKED.items() if head.startswith(mark)), None)
    if not how and (head.startswith(UNKNOWN) or b"\0" in head):
        raise SystemExit("a recording is packed in a way this can't read: unpack it first, or it counts as empty")
    return (how or open)(name, "rt", errors="replace")


def messages(name):
    """(ms, topic, body); of `world/state` its people and what it says of who said each line, in either packing and each time: with every fifth alone, what came to be known at a recording's end was
    missed (Arena, #13080, 29 Dec). A line that can't be read is counted under None."""
    told = None, {}
    with opened(name) as lines:
        try:
            for text in lines:
                found = TOPIC.search(text[:600]) or TOPIC.search(text[-300:])
                if not found or found[1] not in (FACES, LINE, VERDICT, WORLD, ACT, FOCUS, VOICE):
                    continue
                try:
                    if found[1] == WORLD and '"payload_b64"' not in text:
                        people, at = people_of(text), AT.search(text[:200]) or AT.search(text[-200:])
                        if people is not None and at:
                            # What it says of the lines is the same for many states on end: read once.
                            found_ = HAPPENED.search(text)
                            lines_ = text[found_.start():] if found_ else text
                            mark = hash(lines_[:lines_.rfind(']') + 1])
                            if mark != told[0]:
                                told = mark, said_of(text)
                            yield int(at[1]), WORLD, {"people": people, "said": told[1]}
                            continue
                    one = json.loads(text)
                    if "payload_b64" in one:
                        body = json.loads(base64.b64decode(one["payload_b64"]))
                        if one["header"]["topic"] == WORLD:
                            body = {"people": body.get("people") or [], "said": said_in(body)}
                        row = one["header"]["at_unix_ms"], one["header"]["topic"], body
                    elif "b" in one:
                        row = one["at"], one["t"], one["b"]
                    else:
                        continue
                    # A verdict that names no line, a kind and an end alone, is of no line here (two of 1,275 on 30 Dec, 8205345849 on #13165).
                    if row[1] not in (LINE, VERDICT) or (row[2] or {}).get("line"):
                        yield row
                except (ValueError, KeyError, TypeError):
                    yield 0, None, None
        except EOFError:        # one still being written
            pass


def one_clock(rows):
    """The same rows with one clock through a day in which the lamp began anew, sorted by Unix time: its own clock begins at nothing then, so a line of the afternoon would be looked for in the morning
    (29 Dec, 10:04: no power for seven minutes). Each piece's times are put on the first one's clock. What is numbered since the start, a face or a voice, is kept apart from the same number before.
    Returns the rows and how many pieces they were."""
    stamps = [(n, at * 1000 - body["at_us"]) for n, (at, topic, body) in enumerate(rows) if topic in (ACT, VERDICT) and isinstance(body, dict) and body.get("at_us")]
    cuts, offsets = [], [stamps[0][1]] if stamps else []
    for (before, was), (n, now) in zip(stamps, stamps[1:]):
        # The one clock runs with the other but for what a message takes to come; only a new start puts it off by all the time the lamp had been on.
        if now - was > 60 * S:
            cuts.append(max(range(before + 1, n + 1), key=lambda at: rows[at][0] - rows[at - 1][0]))
            offsets.append(now)
    out, piece = [], 0
    for n, (at, topic, body) in enumerate(rows):
        while piece < len(cuts) and n >= cuts[piece]:
            piece += 1
        out.append((at, topic, moved(topic, body, offsets[piece] - offsets[0], piece * 1_000_000) if piece and body else body))
    return out, len(cuts) + 1


def moved(topic, body, by, apart):
    body = json.loads(json.dumps(body))
    for key in ("at_us", "start_us"):
        if body.get(key):
            body[key] += by
    if topic == FACES:
        for one in body.get("faces") or []:
            lips = (one.get("speaking") or {}).get("lips")
            if lips:
                lips["end_us"] += by
    elif topic == LINE:
        for one in [body.get("sound") or {}, *(body.get("voices") or [])]:
            if one.get("voice") is not None:
                one["voice"] += apart
    elif topic == WORLD:
        for one in body.get("people") or []:
            face = one.get("face")
            if face and face.get("n") is not None:
                face.update(n=face["n"] + apart, **({"was": [n + apart for n in face["was"]]} if face.get("was") else {}))
        number = lambda who: f"face {int(who[5:]) + apart}" if isinstance(who, str) and who.startswith("face ") else who
        body["said"] = {name: (how[0], number(how[1])) for name, how in (body.get("said") or {}).items()}
    return body


class Day:
    def __init__(self, rows):
        self.looks, self.lines, self.to_it, self.reads, self.bad = [], {}, {}, {}, 0
        self.was_then, self.older = {}, {}
        self.moved, offset = {}, []
        self.said, self.calls, self.turns, self.heads, spoke, self.sounded = {}, {}, [], [], None, []
        for at, topic, body in rows:
            if topic is None:
                self.bad += 1
            elif topic == FACES:
                near = [one for one in body.get("faces") or [] if one["ymax"] - one["ymin"] >= NEAR]
                near.sort(key=lambda one: one["ymin"] - one["ymax"])
                if near and near[0].get("yaw") is not None:
                    self.heads.append((abs(near[0]["yaw"]), near[0].get("pitch"), near[0]["ymax"] - near[0]["ymin"], near[0].get("looking")))
                self.looks.append((at, [(one["id"], turned(one), one.get("looking"), one.get("facing")) for one in near]))
                for one in near:
                    lips = (one.get("speaking") or {}).get("lips")
                    if lips:
                        self.reads.setdefault((one["id"], lips["end_us"]), (lips["fit"], at))
            elif topic == LINE:
                if body.get("final") and body.get("words") and body.get("sound"):
                    self.lines.setdefault(body["line"], {"from": body["start_us"], "ms": body["sound"]["for_ms"], "voice": body["sound"].get("voice")})
                for one in body.get("voices") or []:
                    if one["of"] in self.lines:
                        self.lines[one["of"]]["voice"], self.moved[one["of"]] = one.get("voice"), True
            elif topic == VERDICT:
                if body.get("settled", True):
                    said_to = body.get("said_to")
                    if body.get("kind") == "start" and (body.get("called") or {}).get("open"):
                        self.calls.setdefault(body["line"], at)
                    self.to_it[body["line"]] = True if (body.get("called") or {}).get("open") else False if said_to in ("person", "phone") else None
                offset.append(at * 1000 - body["at_us"])
            elif topic == FOCUS:
                if body.get("why") == "called":
                    self.turns.append((at, body.get("track")))
            elif topic == VOICE:
                if body.get("state") == "speaking":
                    spoke = at if spoke is None else spoke
                elif spoke is not None:
                    self.sounded.append((spoke, at))
                    spoke = None
            elif topic == ACT:
                offset.append(at * 1000 - body["at_us"])
            else:
                for name, how in (body.get("said") or {}).items():
                    if how != (self.said.get(name) or (None,))[0]:
                        self.said[name] = (how, at)
                for one in body.get("people") or []:
                    # Whose very face it is, where the world says so: whoever sits down where another has just been goes on under that one's `track` and `ids`, and two people would be one here (Learn, 29 Dec,
                    # #13080). One that was here before has its older numbers beside it.
                    face = one.get("face") or {}
                    who = one["track"] if face.get("n") is None else f"face {face['n']}"
                    if face.get("was"):
                        self.older[who] = f"face {face['was'][0]}"
                    for name in {*(face.get("ids") or []), *(one.get("ids") or [])} if face.get("n") is None else face.get("ids") or []:
                        self.is_now(name, who, at)
                    self.is_now(("place", one["track"]), who, at)
        # Unix less the lamp's own clock, by what came soonest after its stamp.
        self.offset = min(offset) if offset else None
        self.lines = {name: line for name, line in self.lines.items() if line["ms"] >= 1000}
        # From here on everybody goes by who they were as they were seen, and not by a passing id.
        known = [{self.who(name, at) for name, *_ in near if name in self.was_then} for at, near in self.looks]
        self.looks = [(at, [(self.who(name, at), *how) for name, *how in near]) for at, near in self.looks]
        # A read is of whoever had that id as its second ended, not as it was told (Learn, 29 Dec); told twice, also under two ids of one face, it is one.
        then = lambda end_us, at: at if self.offset is None else (end_us + self.offset) // 1000
        self.reads = {(self.who(name, then(end_us, at)), end_us): (fit, at) for (name, end_us), (fit, at) in self.reads.items()}
        self.said = {name: ((how[0], how[1] and self.who(how[1], at)), at) for name, (how, at) in self.said.items()}
        self.together = set()
        for seen in map(sorted, known):
            self.together.update((a, b) for n, a in enumerate(seen) for b in seen[n + 1:])
        for line in self.lines.values():
            self.of_line(line)

    def is_now(self, name, who, at):
        then = self.was_then.setdefault(name, [])
        if not then or then[-1][1] != who:
            then.append((at, who))

    def who(self, name, at):
        """Who `name` was at `at`: the last that the world had said by then, else the first it said after."""
        then = self.was_then.get(name)
        who = then[max(0, bisect.bisect_right(then, (at, "\uffff")) - 1)][1] if then else name
        return self.older.get(who, who)

    def over_own(self, line, ends):
        """Whether the lamp's voice sounded while the line was said."""
        if self.offset is None:
            return False
        begin, end = ((us + self.offset) / 1000 for us in (line["from"], line["end"]))
        at = bisect.bisect_left(ends, begin)
        return at < len(ends) and self.sounded[at][0] <= end

    def of_line(self, line):
        begin, end = line["from"], line["from"] + line["ms"] * 1000
        line["end"], fits, first = end, collections.defaultdict(list), None
        # A second counts for the line it lies in for more than half, as the world has it.
        for (name, end_us), (fit, at) in self.near_reads(begin, end):
            fits[name].append(fit)
            came = at * 1000 - self.offset if self.offset is not None else None
            first = came if first is None or came is not None and came < first else first
        middle = {who: sorted(all_)[len(all_) // 2] for who, all_ in fits.items()}
        fit = [who for who, how in middle.items() if how > 0]
        line.update(read=len(middle), fit=len(fit), first=first, by=fit[0] if len(fit) == 1 else None)
        near = turned_to = 0
        looking = collections.Counter()
        for _, faces in self.looks_in(begin, end):
            near, turned_to = max(near, len(faces)), turned_to + any(to for _, to, _, _ in faces)
            for name, _, looks, _ in faces:
                if looks is not None:
                    looking[name, looks] += 1
        line.update(near=near, turned=turned_to > 0, looking=looking)

    def near_reads(self, begin, end):
        if not hasattr(self, "sorted"):
            self.sorted = sorted(self.reads.items(), key=lambda one: one[0][1])
            self.ends = [name[1] for name, _ in self.sorted]
        return self.sorted[bisect.bisect_right(self.ends, begin + S // 2):bisect.bisect_left(self.ends, end + S // 2)]

    def looks_in(self, begin, end):
        if self.offset is None:
            return []
        if not hasattr(self, "times"):
            self.times = [at for at, _ in self.looks]
        a, b = ((us + self.offset) / 1000 for us in (begin, end))
        return self.looks[bisect.bisect_left(self.times, a):bisect.bisect_right(self.times, b)]


def turned(face):
    return face.get("yaw") is not None and abs(face["yaw"]) <= TURNED


def share(name, n, of, bar="", over=True):
    limit = "" if not bar else f" · bar {'at least' if over else 'at most'} {bar:.0%}: " + ("too few" if of < 20 else "held" if (n / of >= bar) == over or n / of == bar else "**missed**")
    print(f"{name[:len(name) - len(name.lstrip())]}- {name.strip()}: {n} of {of}" + (f" ({n / of:.0%})" if of else "") + limit)


def show(day):
    lines = list(day.lines.values())
    print(f"{len(day.looks)} looks, {len(lines)} lines of a second or more, {day.bad} not read." + ("" if day.offset is not None else " **No clock in common: what is in time isn't known, nor who was in view.**"))

    print("\n## Whose lips fit (Light-ASD)\n")
    seen = [line for line in lines if line["near"] and line["turned"]]
    print("- lines by how many near faces there were at most: " + ", ".join(f"{name} {sum(line['near'] in n for line in lines)}" for name, n in (("none", (0,)), ("one", (1,)), ("two", (2,)), ("more", range(3, 99)))))
    share("a second was read, of lines with a near face turned to it", sum(line["read"] > 0 for line in seen), len(seen), 0.8)
    share("the same, with a near face and none of them turned", sum(line["read"] > 0 for line in lines if line["near"] and not line["turned"]), sum(bool(line["near"]) and not line["turned"] for line in lines))
    late = sorted((line["first"] - line["end"]) / S for line in seen if line["first"] is not None)
    share("the first of them by half a second after the line's end", sum(one <= 0.5 for one in late), len(late), 0.8)
    if late:
        print(f"  - the first came, against the line's end: middle {late[len(late) // 2]:+.1f} s, nine in ten by {late[int(len(late) * 0.9)]:+.1f} s")
    one, many = [line for line in lines if line["read"] == 1], [line for line in lines if line["read"] > 1]
    share("one face read, and its lips fit", sum(line["fit"] == 1 for line in one), len(one))
    share("two or more read, and just one fits", sum(line["fit"] == 1 for line in many), len(many))
    share("two or more read, and more than one fits", sum(line["fit"] > 1 for line in many), len(many), 0.1, False)

    world = collections.Counter((day.said[name][0][0] or "can't be told") if name in day.said else "not in the record" for name in day.lines)
    print("- the world's own last word on these lines: " + ", ".join(f"{what} {n}" for what, n in world.most_common()))
    both = [(day.said[name][0][1], line["by"]) for name, line in day.lines.items() if name in day.said and day.said[name][0][0] == "face" and line["by"]]
    share("where the world names a face and just one fits here, it is the same one", sum(a == b for a, b in both), len(both))

    print("\n## Where they look (XGaze)\n")
    near = [faces for _, faces in day.looks if faces]
    ahead, aside = [faces[0] for faces in near if faces[0][1]], [faces[0] for faces in near if not faces[0][1]]
    share("said of the largest face, turned to it", sum(face[2] is not None for face in ahead), len(ahead), 0.7)
    share("the same, turned aside or not known how", sum(face[2] is not None for face in aside), len(aside))
    print("- of the looks where it is said, the eyes are on the lamp, by how the head is turned and how tall the face is:\n\n  | head turned aside | tipped | a tenth to a sixth of the picture | to a quarter | taller |\n  |---|---|---:|---:|---:|")
    for lo, hi in ((0, 5), (5, 10), (10, 20), (20, 30), (30, 90)):
        for tip in ("under 10°", "10° and more", "not known"):
            cells = []
            for small, tall in ((0.1, 0.167), (0.167, 0.25), (0.25, 9)):
                those = [looks for yaw, pitch, how, looks in day.heads if looks is not None and lo <= yaw * 57.3 < hi and small <= how < tall
                         and tip == ("not known" if pitch is None else "under 10°" if abs(pitch) * 57.3 < 10 else "10° and more")]
                cells.append(f"{sum(those)} of {len(those)}" if those else "–")
            if any(cell != "–" for cell in cells):
                print(f"  | {lo} to {hi}° | {tip} | " + " | ".join(cells) + " |")
    print()
    said = [face for face in ahead + aside if face[2] is not None and face[3] is not None]
    share("eyes and head say the same", sum(face[2] == face[3] for face in said), len(said))
    print(f"  - the head is turned to it and the eyes aren't: {sum(face[3] and not face[2] for face in said)}; the eyes are and the head isn't: {sum(face[2] and not face[3] for face in said)}")
    flips, held, last = 0, 0.0, None
    for at, faces in day.looks:
        now = (faces[0][0], faces[0][2]) if faces and faces[0][2] is not None else None
        if now and last and now[0] == last[0] and at - last[3] < 2000:
            held += (at - last[3]) / 60_000
            if now[1] != last[1]:
                flips += last[2] is not None and at - last[2] < 1000
                last = (*now, at, at)
            else:
                last = (*last[:3], at)
        else:
            last = now and (*now, None, at)
    print(f"- it changed back within a second: {flips} times in {held:.1f} minutes with one face" + (f", {flips / held:.1f} a minute · bar at most 2: {'held' if flips / held <= 2 else '**missed**'}" if held >= 2 else ""))
    rate = {}
    for to, name in ((True, "for the lamp"), (False, "for others")):
        them = [line for key, line in day.lines.items() if day.to_it.get(key) is to and line["by"]]
        known = [line for line in them if line["looking"][line["by"], True] + line["looking"][line["by"], False]]
        looked = sum(line["looking"][line["by"], True] >= line["looking"][line["by"], False] for line in known)
        share(f"the speaker looked at it for half of the line or more, of lines {name} (by the judge)", looked, len(known), 0.7 if to else "")
        rate[to] = looked / len(known) if len(known) >= 20 else None
    if None not in rate.values():
        print(f"  - more for the lamp than for others by {rate[True] - rate[False]:+.0%} · bar 30 points: {'held' if rate[True] - rate[False] >= 0.3 else '**missed**'}")

    print("\n## The same voice again (CAM++)\n")
    long = [line for line in lines if line["ms"] >= 1200]
    share("has a number, of lines with 1.2 s or more", sum(line["voice"] is not None for line in long), len(long), 0.8)
    ends = [end for _, end in day.sounded]
    for name, low, high in (("1.2 to 2 s", 1200, 2000), ("2 to 3 s", 2000, 3000), ("3 to 5 s", 3000, 5000), ("longer", 5000, 10**9)):
        for own in (False, True):
            those = [line for line in long if low <= line["ms"] < high and day.over_own(line, ends) is own]
            share(f"  {name}, {'the lamp sounded in it' if own else 'the lamp silent'}", sum(line["voice"] is not None for line in those), len(those))
    share("the number was told otherwise later", sum(name in day.moved for name in day.lines), len(lines))
    numbers = collections.Counter(line["voice"] for line in lines if line["voice"] is not None)
    print(f"- {len(numbers)} numbers in all, {sum(n == 1 for n in numbers.values())} of them for one line only; the most lines of one: {max(numbers.values(), default=0)}")
    told = sorted((line for line in lines if line["voice"] is not None and line["by"]), key=lambda line: line["from"])
    same, other = [0, 0], [0, 0]
    last = {}
    for line in told:
        if line["by"] in last:
            same[0] += last[line["by"]]["voice"] == line["voice"]
            same[1] += 1
        for who, before in last.items():
            if who != line["by"] and tuple(sorted((who, line["by"]))) in day.together:
                other[0] += before["voice"] == line["voice"]
                other[1] += 1
        last[line["by"]] = line
    share("two lines after each other of one face by the lips, one number", *same, 0.8)
    share("two faces that were in view together, one number", *other, 0.1, False)
    print("  - *one face*: by the eyes' own number of it, and by its older ones if it was here before. Where that broke, a person is two here.")

    print("\n## Called by name: to whom it turned, and who had said it (for Light)\n")
    rows, after = collections.Counter(), collections.defaultdict(list)
    for name, at in day.calls.items():
        turn = next((day.who(("place", track), when) if ("place", track) in day.was_then else track for when, track in day.turns if at - 200 <= when <= at + 3000), None)
        how = day.said.get(name)
        (seen_by, face), known = how if how else ((None, None), at)
        what = ("can't be told" if seen_by not in ("face", "nobody_in_view") else "nobody in view said it, and it had turned to nobody" if seen_by == "nobody_in_view" and turn is None
                else "**nobody in view said it, and it had turned to somebody**" if seen_by == "nobody_in_view" else "somebody in view said it, and it turned to nobody" if turn is None
                else "the same person" if turn == face else "**somebody else in view said it**")
        rows[what] += 1
        after[what].append((known - at) / 1000)
    print("| | calls | known after, middle |\n|---|---:|---:|")
    for what, n in rows.most_common():
        print(f"| {what} | {n} | " + (f"{max(0, sorted(after[what])[n // 2]):.1f} s" if "told" not in what else "–") + " |")


def test():
    host = 5_000_000
    rows = [(1_000_000, ACT, {"at_us": (1_000_000 - host // 1000) * 1000})]
    zero = 1_010_000

    def us(ms):
        return (zero + ms) * 1000 - host

    def look(ms, *faces):
        rows.append((zero + ms, FACES, {"faces": [{"id": name, "ymin": 0.1, "ymax": 0.1 + tall, "yaw": yaw, "facing": abs(yaw) < 0.3, **({} if looks is None else {"looking": looks}),
                                                   "speaking": {"state": "yes", "score": 1, **({"lips": {"fit": fit, "end_us": us(end)}} if fit is not None else {})}} for name, tall, yaw, looks, fit, end in faces]}))
    for at in (0, 10_000):      # f1 speaks to the lamp, then f2 to f1
        first = at == 0
        for ms in range(0, 3000, 250):
            end = max(1000, ms // 1000 * 1000)
            look(at + ms + 300, ("f1", 0.3, 0.1, first, 1.0 if first else -1.0, at + end), ("f2", 0.2, 0.9, None, -1.0 if first else 2.0, at + end))
        name = "l-1" if first else "l-2"
        rows.append((zero + at + 3000, LINE, {"line": name, "final": True, "words": "x", "start_us": us(at), "sound": {"for_ms": 2500, "voice": 7}}))
        rows.append((zero + at + 3100, VERDICT, {"line": name, "at_us": us(at + 3100), "called": {"open": first}, "kind": "start", "said_to": None if first else "person"}))
    rows.append((zero + 13_000, LINE, {"line": "l-3", "final": False, "start_us": us(12_900), "voices": [{"of": "l-2", "voice": 9}]}))
    rows.append((zero + 13_100, WORLD, {"people": [{"track": "f1", "ids": ["f1"]}, {"track": "f2", "ids": ["f2"]}], "said": {"l-1": ("face", "f1"), "l-2": ("nobody_in_view", None)}}))
    rows += [(zero + 3200, FOCUS, {"track": "f2", "why": "called"}), (zero + 11_000, VOICE, {"state": "speaking"}), (zero + 11_500, VOICE, {"state": "resting"})]
    day = Day(sorted(rows + [(0, None, None)], key=lambda row: row[0]))
    one, two = day.lines["l-1"], day.lines["l-2"]
    assert day.offset == host and day.bad == 1
    assert (one["by"], one["read"], one["fit"], one["near"]) == ("f1", 2, 1, 2) and two["by"] == "f2"
    assert (one["voice"], two["voice"], list(day.moved)) == (7, 9, ["l-2"])
    assert (day.to_it, day.together) == ({"l-1": True, "l-2": False}, {("f1", "f2")})
    assert one["looking"]["f1", True] and not one["looking"]["f1", False]
    assert abs((one["first"] - one["end"]) / S + 2.2) < 0.01, "300 ms after the look that had it"
    ends = [end for _, end in day.sounded]
    assert (day.over_own(one, ends), day.over_own(two, ends)) == (False, True)
    assert list(day.calls) == ["l-1"] and day.turns == [(zero + 3200, "f2")] and day.said["l-1"][0] == ("face", "f1")
    show(day)
    entries = '{"happened": {"entries": [{"ref": "l-1", "heard": {"seen_by": "face", "face": "f3"}}, {"ref": "l-2", "said": {}}, {"ref": "l-3", "heard": {}}]}}'
    assert said_of(entries) == {"l-1": ("face", "f3"), "l-3": (None, None)} and said_of("{}") == {}
    behind = '{"t": "world/state", "at": 5, "b": {"happened": {"task_faces": {"l-9": 3}, "asks": [{"a": [1]}], "entries": [{"ref": "l-1", "heard": {"seen_by": "face", "face": "f3"}}]}}}'
    assert not HAPPENED.search(behind) and said_of(behind) == {"l-1": ("face", "f3")}
    long = json.dumps({"t": WORLD, "at": 5, "b": {"people_in_view": 1, "people": [{"track": "f1", "ids": ["f1", "f4"]}], "here": {"people": 1}}})
    assert people_of(long) == [{"track": "f1", "ids": ["f1", "f4"]}] and people_of('{"b":{"people":["a"]}}') is None
    # A verdict that names no line is passed over, in either packing, and the one behind it isn't lost.
    import os
    import tempfile
    verdicts = [{"kind": "end", "ended_us": 5, "settled": True}, {"line": None}, {"line": "l-1", "settled": True}]
    pack = lambda body: {"header": {"topic": VERDICT, "at_unix_ms": 7}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}
    for texts in ([{"t": VERDICT, "at": 7, "b": body} for body in verdicts], [pack(body) for body in verdicts]):
        with tempfile.NamedTemporaryFile("w", delete=False) as made:
            made.write("\n".join(json.dumps(one) for one in texts))
        assert list(messages(made.name)) == [(7, VERDICT, verdicts[2])], texts
        plain = open(made.name, "rb").read()
        for packed in (gzip.compress(plain), lzma.compress(plain)):
            open(made.name, "wb").write(packed)
            assert list(messages(made.name)) == [(7, VERDICT, verdicts[2])], packed[:6]
        # One that is still being written gives what is there; one packed another way is said, and is no empty hour.
        open(made.name, "wb").write(lzma.compress(plain)[:-20])
        assert list(messages(made.name)) in ([], [(7, VERDICT, verdicts[2])])
        for unread in (__import__("bz2").compress(plain), b"\x28\xb5\x2f\xfd" + plain, plain[:9] + b"\0" + plain):
            open(made.name, "wb").write(unread)
            try:
                list(messages(made.name))
            except SystemExit:
                continue
            raise AssertionError(unread[:6])
        os.unlink(made.name)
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
    show(Day(sorted(rows, key=lambda row: row[0])))


if __name__ == "__main__":
    sys.exit(main())
