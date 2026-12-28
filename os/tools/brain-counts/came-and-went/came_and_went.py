#!/usr/bin/env python3
"""People came and went: did the lamp's picture of the room (`world/state`, `here`) say so, when, for how long after, did it know who, and what did it do with it?
From the bus and memory's record of one day; no model is asked, nothing is written down.

    python3 -B -I came_and_went.py --from 10:00 [--to 15:00] [--at 12:04 --at 13:55] [--day YYYY-MM-DD] FILE_OR_FOLDER...
    python3 -B -I came_and_went.py --test

FILE: `bus.jsonl` ({"t", "at", "b"} a line) or `pai-bus record`/`record-all` ({"header", "payload_b64"}), and memory's `day.*.jsonl`, each packed or not; or a folder of them.
The record only adds to what the lamp did: who was there is on the bus alone. `--at`, as often as builds changed. It prints counts, seconds and times of day: no word, name, id or place.

**One stay** is from `here.someone` turning true to its turning false, or to where nobody can say (a restart, eyes shut, a hole in the recording).
**The truth** is `humans/faces/tracked`: a face that shows somebody by the eyes' own bar (0.70 sure or a tenth of the picture tall). It is no more than that: who sits
with their head turned away has no face, and a poster has one. So a face's last look is the *earliest* they can have gone.

**Bars, before any run.** Fewer than 10 arrivals have no verdict.
- *so:* of those it said came by sight, at most 1 in 20 had a face for less than 2 s in all
- *soon:* from the first such face to its word for it, over 1 s at most 1 in 10, over 3 s never
- *none missed:* somebody's face in view for over 3 s while it says that nobody is there: never
- *gone:* it says "nobody" within 85 s of the last face, 9 in 10 (20 s are the eyes' hold, 60 s its own), and within 25 s that it sees nobody any more (`last_sign_us`), 9 in 10
- *who:* of the faces near it that it came to know, 8 in 10 within 5 s; and no face that was two people
- *nobody there:* nothing said by itself between the last face and its "nobody", 9 in 10 stays
What it did when somebody came has no bar: that is asked, not judged."""
import argparse, base64, bisect, collections, datetime, gzip, json, multiprocessing, os, re, sys, tempfile  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
STATE, FACES, PRESENCE = "world/state", "humans/faces/tracked", "room/presence"
BUS = (STATE, FACES, PRESENCE, "act/request", "voice/line", "attention/focus", "thought/step", "call/verdict")
STAY_S, HOLE_S, FIRST_S = 60, 10, 30
DOES = ("talk", "body", "act", "light", "skill")
TOPIC = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"')
HERE, PEOPLE, SEQ = re.compile(r'"here"\s*:\s*(?=\{)'), re.compile(r'"people"\s*:\s*(?=\[)'), re.compile(r'"seq"\s*:\s*(\d+)')
SEEN = re.compile(r'"people_in_view"\s*:\s*(\d+)')
# What a recording says of itself, and a long text of the record's: no messages.
OTHER = re.compile(r'"(?:notice|declaration|recording)"\s*:|"what"\s*:\s*"part"')
DECODE = json.JSONDecoder().raw_decode


def state(body):
    """What is wanted of a whole `world/state`: its number, `here`, and of each person (face number, near, whose)."""
    here = body.get("here")
    here = here and (bool(here["someone"]), here["since_us"], here.get("last_sign_us") is not None, bool(here.get("seen_empty")),
                     "a voice" if here.get("heard_us") is not None else "a hand" if here.get("felt_us") is not None else None)
    return body.get("seq", 0), here, tuple(((one.get("face") or {}).get("n"), bool(one.get("near")), one.get("person")) for one in body.get("people") or [])


def whole(text):
    message = json.loads(text)
    return state(message["b"] if "b" in message else message)


def state_of(text):
    """The same without reading the rest of a long message. `people` stands before `here`; one after it is another's."""
    here, people, seq = HERE.search(text), PEOPLE.search(text), SEQ.search(text)
    if not here:
        return whole(text)
    if people and people.start() > here.start():
        seen = SEEN.search(text)
        if not seen or seen[1] != "0":
            return whole(text)
        people = None
    return state({"seq": int(seq[1]) if seq else 0, "here": DECODE(text, here.end())[0], "people": DECODE(text, people.end())[0] if people else []})


def cut(topic, body):
    """Only what is counted, so that nothing else is kept."""
    if topic == FACES:
        shows = [one for one in body.get("faces") or [] if one["confidence"] >= 0.7 or one["ymax"] - one["ymin"] >= 0.1]
        return len(shows), len(body.get("faces") or []), max((one["ymax"] - one["ymin"] for one in shows), default=0), max((one["confidence"] for one in shows), default=0)
    if topic == PRESENCE:
        return bool(body.get("someone"))
    if topic == "act/request":
        action = body.get("action") or {}
        return body["id"], body.get("from"), action.get("kind"), bool(body.get("asked_by") or action.get("answers"))
    if topic == "voice/line":
        return (body.get("ask") or "", bool(body.get("answers")), body.get("own") or "") if body.get("by") == "lamp" and body.get("text") else None
    if topic == "attention/focus":
        return body.get("track") is not None
    if topic == "thought/step":
        return body.get("cause")
    return bool((body.get("called") or {}).get("open")) if body.get("settled", True) else None


def rows_of(file):
    """[(seconds, topic, what is wanted)] of one file, and how many lines couldn't be read."""
    with open(file, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    out, short, checked, bad = [], True, 0, 0
    with (gzip.open if packed else open)(file, "rt", errors="replace") as lines:
        while True:
            try:
                text = lines.readline()
            except EOFError:        # one still being written
                break
            if not text:
                break
            try:
                if '"at_ms":' in text and '"what":' in text and '"payload_b64"' not in text and '"world/state"' not in text[:200]:
                    out += of_record(json.loads(text))
                    continue
                found = TOPIC.search(text[:600]) or TOPIC.search(text[-300:])
                if found and found[1] not in BUS or OTHER.search(text[:300]) or OTHER.search(text[-40:]) or '"header"' in text and '"payload_b64"' not in text:
                    continue
                one = None
                if '"payload_b64"' in text:
                    one = json.loads(text)
                    topic, at, inner = one["header"]["topic"], one["header"]["at_unix_ms"], base64.b64decode(one["payload_b64"]).decode()
                elif found and found[1] == STATE and short:
                    at = re.search(r'"at"\s*:\s*(\d+)', text[:200]) or re.search(r'"at"\s*:\s*(\d+)', text[-200:])
                    topic, at, inner = STATE, int(at[1]), text
                else:
                    one = json.loads(text)
                    topic, at, inner = one["t"], one["at"], None
                if topic == STATE and short and inner:
                    value = state_of(inner)
                    checked += 1
                    if checked <= 20 or checked % 500 == 0:
                        if value != whole(inner):
                            short = False
                            raise RuntimeError
                else:
                    body = json.loads(inner) if inner else one["b"]
                    value = state(body) if topic == STATE else cut(topic, body)
                if value is not None and topic in BUS:
                    out.append((at / 1000, topic, value))
            except RuntimeError:
                return rows_whole(file)
            except (ValueError, KeyError, TypeError):
                bad += 1
    return out, bad


def rows_whole(file):
    """Another order of fields than the short reading counts on: every message whole, which takes longer."""
    global state_of
    kept, state_of = state_of, whole
    try:
        return rows_of(file)
    finally:
        state_of = kept


def of_record(row):
    facts, at = row.get("facts") or {}, (row.get("at_ms") or 0) / 1000
    if row.get("what") == "turn":
        return [(at, "act/request", (row["id"], facts.get("from"), facts.get("kind"), bool(facts.get("asked_by") or facts.get("answers"))))]
    if row.get("what") == "said":
        return [(at, "voice/line", (facts.get("ask") or row["id"], bool(facts.get("answers")), facts.get("own") or ""))]
    return []


class Day:
    def __init__(self, rows):
        self.by = collections.defaultdict(list)
        seen = set()
        # Of one millisecond the states go by their number: pieces of a recording may overlap.
        for at, topic, value in sorted(rows, key=lambda row: (row[0], row[2][0] if row[1] == STATE else 0)):
            # An ask and a line are on the bus and in the record: once, at the first.
            once = (topic, value[0]) if topic in ("act/request", "voice/line") else (topic, at, value[0]) if topic == STATE else None
            if once in seen:
                continue
            if once:
                seen.add(once)
            self.by[topic].append((at, value))
        self.looks = [at for at, _ in self.by[FACES]]
        self.shown = [(at, value) for at, value in self.by[FACES] if value[0]]
        self.at = [at for at, _ in self.shown]
        self.stays = self.find()

    def seconds(self, since, until):
        """For how long somebody's face was in view: looks no further apart than a second belong together."""
        mine = self.at[bisect.bisect_left(self.at, since):bisect.bisect_right(self.at, until)]
        return sum(b - a for a, b in zip(mine, mine[1:]) if b - a <= 1)

    def find(self):
        stays, now, before, last, number, told = [], None, None, None, None, None
        for at, (seq, here, people) in self.by[STATE]:
            restart, hole = number is not None and seq < number - 5, last is not None and at - last > HOLE_S
            if here:
                told = at
            blind = told is not None and at - told > HOLE_S
            if now and (restart or hole or blind or here and here[0] and here[1] != now["since"]):
                now.update(end=last, ended="a restart" if restart else "a hole in the recording" if hole else "it couldn't tell any more" if blind else "begun anew")
                now = None
            if restart or hole or blind:
                before = None
            if here and here[0] and not now:
                now = {"since": here[1], "at": at, "came": before is False, "end": None, "ended": "still there", "states": []}
                stays.append(now)
            elif here and not here[0] and now:
                now.update(end=at, ended="nobody", empty=here[3])
                now = None
            if now:
                now["states"].append((at, here, people))
                now["last"] = at
            before, last, number = here[0] if here else before, at, seq
        for n, stay in enumerate(stays):
            stay["end"] = stay["end"] or stay["last"]
            self.measure(stay, stays[n - 1]["end"] if n else self.by[STATE][0][0], stays[n + 1]["at"] if n + 1 < len(stays) else None)
        return stays

    def measure(self, stay, floor, after):
        at, end = stay["at"], stay["end"]
        # The first face of those that led to it, back to the last "nobody".
        n, first = bisect.bisect_right(self.at, at + 0.5) - 1, None
        while n >= 0 and self.at[n] > floor and (first or at + 0.5) - self.at[n] < (STAY_S if first else 5):
            first, n = self.at[n], n - 1
        stay["first"], stay["late"] = first, None if first is None else max(0, at - first)
        mine = self.shown[bisect.bisect_left(self.at, first or at):bisect.bisect_right(self.at, end)]
        stay["face_s"] = self.seconds(first or at, end)
        stay["most"] = max((value[0] for _, value in mine), default=0)
        stay["tall"], stay["sure"] = max((value[2] for _, value in mine), default=0), max((value[3] for _, value in mine), default=0)
        gone = stay["gone"] = mine[-1][0] if mine else None
        stay["held"] = max((b[0] - a[0] for a, b in zip(mine, mine[1:])), default=0)
        stay["tail"] = end - gone if gone and stay["ended"] == "nobody" else None
        if stay["tail"] is not None:
            nobody = lambda rows: next((then - gone for then, no in rows if gone < then <= end + 1 and no), None)
            stay["eyes"] = nobody((then, not value) for then, value in self.by[PRESENCE])
            stay["told"] = nobody((then, here is not None and here[2]) for then, here, _ in stay["states"])
            stay["sign"] = any(here and here[4] for then, here, _ in stay["states"] if then > gone)
            back = next((then for then in self.at[bisect.bisect_right(self.at, end):]), None)
            stay["back"] = back and back - end
        # Whose faces: from when each number was first in the picture near it, to when it had a person.
        near, whose, stay["near_s"], stay["known_s"] = {}, collections.defaultdict(dict), 0, 0
        for (then, _, people), following in zip(stay["states"], stay["states"][1:] + [(end, None, ())]):
            span = min(following[0] - then, 2)
            close = [one for one in people if one[1] and one[0]]
            stay["near_s"] += span if close else 0
            stay["known_s"] += span if any(one[2] for one in close) else 0
            for number, _, person in close:
                near.setdefault(number, then)
                if person:
                    whose[number].setdefault(person, then - near[number])
        stay["near"], stay["whose"] = len(near), whose
        # What it did: as they came, and once the last face had gone.
        stay["did"], stay["after"] = self.did(at - 0.5, min(at + FIRST_S, end)), self.did(gone + 1, end) if stay["tail"] is not None else None

    def did(self, since, until):
        inside = lambda topic: [(at - since, value) for at, value in self.by[topic] if since <= at <= until]
        out = {"looks at them": [at for at, focus in inside("attention/focus") if focus], "is told, and thinks": [at for at, why in inside("thought/step") if why == "change"],
               "is called first": [at for at, called in inside("call/verdict") if called]}
        for at, (_, answers, own) in inside("voice/line"):
            out.setdefault("answers" if answers else "says something it was asked to, or must" if own else "says something by itself", []).append(at)
        for at, (_, whose, kind, asked) in inside("act/request"):
            if kind in DOES and kind != "talk" and not asked and whose not in ("app", "computer", "gate"):
                out.setdefault({"body": "moves", "act": "plays an act", "light": "changes its light", "skill": "begins a skill"}[kind] + f" ({whose})", []).append(at)
        return {name: at for name, at in out.items() if at}

    def missed(self, since, until):
        """Somebody's face in view while it says that nobody is there: [seconds], one for each such time."""
        out, states = [], [(at, here) for at, (_, here, _) in self.by[STATE] if since <= at < until]
        spans, n = [], 0
        while n < len(states):
            start = n
            while n < len(states) and states[n][1] and not states[n][1][0] and (n == start or states[n][0] - states[n - 1][0] <= HOLE_S):
                n += 1
            if n > start:
                spans.append((states[start][0], states[n - 1][0]))
            n = max(n, start + 1)
        for begin, over in spans:
            seconds = self.seconds(begin, over)
            if seconds > 0:
                out.append(seconds)
        return out


def clock(at):
    return datetime.datetime.fromtimestamp(at, ZONE).strftime("%H:%M:%S")


def middle(values):
    values = sorted(value for value in values if value is not None)
    return f"middle {values[len(values) // 2]:.1f} s, nine in ten {values[min(len(values) - 1, int(len(values) * 0.9))]:.1f} s, longest {values[-1]:.1f} s, of {len(values)}" if values else "none"


def most(values, limit, share):
    """Whether at most `share` of them are over the limit; None with nothing to go by."""
    values = [value for value in values if value is not None]
    return None if not values else sum(value > limit for value in values) <= share * len(values) + 1e-9


def tally(items):
    return " · ".join(f"{name} {count}" for name, count in collections.Counter(items).most_common()) or "none"


def deeds(stays, key):
    names = collections.Counter(name for one in stays for name in one[key] or {})
    for name, count in names.most_common():
        first = [min(one[key][name]) for one in stays if name in (one[key] or {})]
        print(f"  - {name}: {count} of {len(stays)}, {sum(len(one[key].get(name, [])) for one in stays if one[key])} times; the first after {middle(first)}")
    print(f"  - nothing of all this: {sum(not one[key] for one in stays)}")


def show(name, day, since, until):
    mine = [one for one in day.stays if since <= one["at"] < until]
    came = [one for one in mine if one["came"]]
    sight, other = [one for one in came if one["first"]], [one for one in came if not one["first"]]
    went = [one for one in mine if one["tail"] is not None]
    looks = [at for at in day.looks if since <= at < until]
    print(f"\n## {name}: {len(mine)} stays, {len(came)} arrivals out of nobody, {len(went)} leavings with a last face\n")
    print(f"The eyes looked {len(looks)} times; the longest they said nothing: {max((b - a for a, b in zip(looks, looks[1:])), default=0):.0f} s. "
          f"Stays that didn't begin with an arrival (it had just begun, or couldn't tell): {len(mine) - len(came)}. How stays ended: {tally(one['ended'] for one in mine)}.\n")
    if mine:
        print("| it says somebody | first face to that | faces in view | at most | it says nobody | after the last face | the eyes' part | sees nobody after | near faces, of them known | first known after |\n"
              "|---|---:|---:|---:|---|---:|---:|---:|---:|---:|")
        cell = lambda value: "–" if value is None else f"{value:.1f} s"
        for one in mine:
            known = [min(when.values()) for when in one["whose"].values()]
            begin = clock(one["at"]) + ("" if one["came"] else " (was there)")
            print(f"| {begin} | {cell(one['late']) if one['first'] else 'no face'} | {one['face_s']:.0f} s | {one['most']} | {clock(one['end'])}{'' if one['ended'] == 'nobody' else ' (' + one['ended'] + ')'} | "
                  f"{cell(one['tail'])} | {cell(one.get('eyes'))} | {cell(one.get('told'))} | {one['near']}, {len(known)} | {cell(min(known, default=None))} |")
    flashes, missed = [one for one in sight if one["face_s"] < 2], day.missed(since, until)
    print(f"\n- **Was it so?** By sight {len(sight)}: a face for under 2 s in all {len(flashes)}, 2 to 10 s {sum(2 <= one['face_s'] < 10 for one in sight)}, longer {sum(one['face_s'] >= 10 for one in sight)}. "
          f"With no face: {len(other)}: {tally(one['states'][0][1][4] or 'neither a voice nor a hand' for one in other)}.")
    # What contract 0.539 goes by: near, by the eyes' own bar, at any time of the stay.
    print(f"  - of those by sight, somebody near (a tenth of the picture tall) in {sum(one['tall'] >= 0.1 for one in sight)}, never nearer than across the room in {sum(one['tall'] < 0.1 for one in sight)}; the tallest of each: "
          + ", ".join("%.3f" % one["tall"] for one in sight))
    if flashes:
        print("  - the short ones, how tall (share of the picture) and how sure: " + ", ".join(f"{one['tall']:.2f} {one['sure']:.2f}" for one in flashes))
    print(f"- **Until it said so:** {middle([one['late'] for one in sight])}")
    print(f"- **Missed:** a face in view while it said nobody, over 3 s: {sum(seconds > 3 for seconds in missed)} times, the longest {max(missed, default=0):.1f} s; for a moment only: {sum(seconds <= 3 for seconds in missed)}")
    tails = [one["tail"] for one in went]
    print(f"- **Still somebody after the last face:** {middle(tails)}\n  - of it until the eyes said nobody (`room/presence`): {middle([one['eyes'] for one in went])}\n  - until it said that it sees nobody: {middle([one['told'] for one in went])}")
    long = [one for one in went if one["tail"] > 85]
    print(f"  - over 85 s: {len(long)}: " + tally("a voice or a hand held them" if one["sign"] else "the eyes held them, a body" if (one["eyes"] or 0) > 21 else "neither" for one in long))
    print(f"  - the place seen empty as it said nobody: {sum(bool(one.get('empty')) for one in went)} of {len(went)}. A face again within 60 s of its \"nobody\": {sum(one['back'] is not None and one['back'] < 60 for one in went)}")
    print(f"  - out of view and back in one stay, the longest each: over 20 s in {sum(one['held'] > 20 for one in mine)} stays, over 60 s in {sum(one['held'] > 60 for one in mine)}")
    every = [when for one in mine for when in one["whose"].values()]
    known = [min(when.values()) for when in every]
    near_s, known_s = sum(one["near_s"] for one in mine), sum(one["known_s"] for one in mine)
    two = sum(len(when) > 1 for when in every)
    print(f"- **Did it know who?** Near faces {sum(one['near'] for one in mine)}, known {len(known)}; after {middle(known)}. Stays with a near face {sum(bool(one['near']) for one in mine)}, somebody known in {sum(bool(one['whose']) for one in mine)}. "
          f"Of {near_s:.0f} s with somebody near, somebody was known in {known_s:.0f} s ({100 * known_s / near_s if near_s else 0:.0f} %).")
    print(f"  - different people known: {len({person for one in mine for when in one['whose'].values() for person in when})}. One face that was two people: {two}. More faces in a stay than were ever in view together: {sum(one['near'] > one['most'] for one in mine)} stays")
    print(f"- **What it did in the {FIRST_S} s after it said that somebody came** ({len(came)} arrivals):")
    deeds(came, "did")
    print(f"- **What it did after the last face, while it still said somebody** ({len(went)} leavings; one begun a second after that face counts):")
    deeds(went, "after")
    if len(came) < 10:
        print("- **Bars:** fewer than 10 arrivals, so no verdict")
        return
    alone = [len((one["after"] or {}).get("says something by itself", [])) for one in went]
    bars = {"so": most([0 if one["face_s"] >= 2 else 1 for one in sight], 0, 0.05), "soon": most([one["late"] for one in sight], 1, 0.1) and most([one["late"] for one in sight], 3, 0),
            "none missed": not any(seconds > 3 for seconds in missed), "gone": most(tails, 85, 0.1), "sees nobody": most([one["told"] if one["told"] is not None else 999 for one in went], 25, 0.1),
            "who": None if not known else most(known, 5, 0.2) and not two, "nobody there": most(alone, 0, 0.1)}
    print("- **Bars:** " + " · ".join(f"{bar} {'nothing to go by' if met is None else 'met' if met else 'MISSED'}" for bar, met in bars.items()))


def test():
    """One afternoon made up: who comes and goes is known, so each number is."""
    t0, bus, number = datetime.datetime(2026, 12, 28, 10, 0, tzinfo=ZONE).timestamp(), [], [0]
    say = lambda s, topic, body: bus.append(json.dumps({"t": topic, "at": round((t0 + s) * 1000), "b": body}))
    face = {"id": "f", "xmin": 0.4, "ymin": 0.2, "xmax": 0.6, "ymax": 0.5, "confidence": 0.9}

    def world(s, someone, since, people=(), **more):
        number[0] += 1
        body = {"people_in_view": len(people), "seq": number[0]}
        if people:
            body["people"] = [{"track": "f", "face": {"n": n, "ids": []}, "near": True, **({"person": person} if person else {})} for n, person in people]
        body["here"] = {"someone": someone, "since_us": since, **more}
        # Beside it what must not be taken for it: another's `people`, and words that name a field.
        say(s, STATE, {**body, "happened": {"entries": [{"words": "\"here\": {\"someone\": true}"}]}, "signals": {"mind": {"people": [{"face": {"n": 99}, "near": True}]}}})
    # Somebody known comes at 100 s, is told 0.4 s later, known after 3 s, is last seen at 200 s; the eyes let go at 220, it at 280. Then a face for 0.5 s at 400.
    for s in range(0, 700):
        view = 100 <= s <= 200
        for part in range(4):
            seen = view and (s < 200 or part == 0) or s == 400 and part < 3
            say(s + part / 4, FACES, {"faces": [face] if seen else [{**face, "ymax": 0.22, "confidence": 0.5}]})
        say(s + 0.1, PRESENCE, {"someone": 100 <= s < 220 or 400 <= s < 404})
        if s < 100 or 280 <= s < 400 or s >= 464:
            world(s + 0.4, False, 5, last_sign_us=3, seen_empty=s >= 280)
        elif s < 280:
            world(s + 0.4, True, 7, [(1, "p-1" if s >= 103 else None)] if view else (), **({"last_sign_us": 3} if s >= 220 else {}))
        else:
            world(s + 0.4, True, 8, [(2, None)] if s == 400 else (), **({"last_sign_us": 3} if s >= 404 else {}))
    say(101, "act/request", {"id": "a-1", "from": "attention", "action": {"kind": "body", "what": "x"}})
    say(250, "voice/line", {"by": "lamp", "text": "a word nobody may print", "ask": "d-1-s1"})
    record = [{"what": "said", "by": "act", "id": "d-1-s1", "at_ms": round((t0 + 250.2) * 1000), "facts": {"ask": "d-1-s1"}},
              {"what": "turn", "by": "act", "id": "a-1", "at_ms": round((t0 + 101.1) * 1000), "facts": {"from": "attention", "kind": "body"}},
              {"what": "turn", "by": "act", "id": "s-1", "at_ms": round((t0 + 110) * 1000), "facts": {"from": "thought", "kind": "skill"}}]
    whole = lambda line: (lambda one: json.dumps({"header": {"topic": one["t"], "at_unix_ms": one["at"]}, "payload_b64": base64.b64encode(json.dumps(one["b"]).encode()).decode()}))(json.loads(line))
    # Its fields in another order: the short reading must notice, and read all of it.
    turned = lambda line: json.dumps(json.loads(line), sort_keys=True)
    with tempfile.TemporaryDirectory() as folder:
        for how in (str, whole, turned):
            file, kept = os.path.join(folder, "bus.jsonl"), os.path.join(folder, "day.1.jsonl")
            with open(file, "w") as out:
                out.write("\n".join(map(how, bus)) + "\n{\"t\": \"world/st")
            with open(kept, "wb") as out:
                out.write(gzip.compress("".join(json.dumps(row) + "\n" for row in record).encode())[:-9])
            open(os.path.join(folder, "cases.jsonl"), "w").write("[1]\n")
            rows, bad = read([folder])
            assert len(Day(rows + rows).stays) == 2, "one recording twice"
            day = Day(rows)
            assert bad == 1 and len(day.stays) == 2, (bad, day.stays)
            one, flash = day.stays
            close = lambda value, wanted: value is not None and abs(value - wanted) < 0.02
            assert one["came"] and close(one["late"], 0.4) and close(one["face_s"], 100) and one["ended"] == "nobody", one
            assert close(one["tail"], 80.4) and close(one["eyes"], 20.1) and close(one["told"], 20.4) and not one["sign"] and one["empty"], one
            assert one["near"] == 1 and close(one["whose"][1]["p-1"], 3) and one["most"] == 1 and close(one["back"], 119.6), (one["near"], one["whose"], one["most"], one["back"])
            assert {name: len(at) for name, at in one["did"].items()} == {"moves (attention)": 1, "begins a skill (thought)": 1}, one["did"]
            assert {name: len(at) for name, at in one["after"].items()} == {"says something by itself": 1}, one["after"]
            assert flash["came"] and close(flash["face_s"], 0.5) and close(flash["tail"], 63.9), flash
            assert day.missed(t0, t0 + 700) == [], day.missed(t0, t0 + 700)
    # Somebody in view whom it never told, and a restart in the middle of a stay.
    lone = [(float(s), STATE, (s + 1, (False, 5, True, False, None), ())) for s in range(20)] + [(s / 4, FACES, (1, 1, 0.3, 0.9)) for s in range(20, 61)]
    assert Day(lone).missed(0, 20) == [10.0]
    again = [(float(s), STATE, ((s if s < 10 else s - 9), (s != 0, 6, False, False, None), ())) for s in range(20)]
    assert [(one["came"], one["ended"]) for one in Day(again).stays] == [(True, "a restart"), (False, "still there")]
    show("a test", day, t0, t0 + 700)
    print("\nok")


def read(names):
    files = []
    for name in names:
        inside = sorted(one for one in os.listdir(name) if re.search(r"\.jsonl(\.gz)?$", one)) if os.path.isdir(name) else []
        # Beside a recording lie other lists, as the lines that were played.
        ours = [one for one in inside if re.match(r"(bus|rec|day)\b", one)] or inside
        files += [os.path.join(name, one) for one in ours] if os.path.isdir(name) else [name]
    if len(files) > 1:
        with multiprocessing.get_context("fork").Pool(min(4, len(files))) as pool:
            parts = pool.map(rows_of, files, chunksize=1)
    else:
        parts = [rows_of(file) for file in files]
    return [row for rows, _ in parts for row in rows], sum(bad for _, bad in parts)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--from", dest="since", default="00:00")
    p.add_argument("--to", default="23:59")
    p.add_argument("--at", action="append", default=[])
    p.add_argument("--day", default=None)
    p.add_argument("--test", action="store_true")
    p.add_argument("names", nargs="*")
    args = p.parse_args()
    if args.test:
        return test()
    if not args.names:
        sys.exit(__doc__)
    date = datetime.date.fromisoformat(args.day) if args.day else datetime.datetime.now(ZONE).date()
    edge = lambda told: datetime.datetime.combine(date, datetime.time.fromisoformat(told), ZONE).timestamp()
    since, until = edge(args.since), edge(args.to)
    rows, bad = read(args.names)
    rows = [row for row in rows if since <= row[0] < until]
    many = collections.Counter(topic for _, topic, _ in rows)
    print(f"{date}, messages: " + ", ".join(f"{topic} {many[topic]}" for topic in BUS) + f". Lines that couldn't be read: {bad}.")
    for topic in (STATE, FACES):
        if not many[topic]:
            sys.exit(f"no {topic} in there: without it nothing can be told. Which topics the recording has: `head -c 400` of a few lines")
    for topic in (PRESENCE, "attention/focus", "thought/step", "call/verdict"):
        if not many[topic]:
            print(f"**No {topic} in this recording:** what goes by it below is not known, and not nothing.")
    day = Day(rows)
    edges = [since, *sorted(map(edge, args.at)), until]
    for begin, over in zip(edges, edges[1:]):
        show(f"{clock(begin)[:5]} to {clock(min(over, rows and max(row[0] for row in rows)))[:5]}", day, begin, over)
    if len(edges) > 2:
        show("the whole time", day, since, until)
    return None


if __name__ == "__main__":
    main()
