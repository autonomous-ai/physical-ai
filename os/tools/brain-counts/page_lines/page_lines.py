#!/usr/bin/env python3
"""Each line of the page that the thinking reads, held against what the lamp's own sensors said just then. Which facts on it are wrong?

    page_lines.py [--from 10:00] [--at 13:55] [--to 18:17] BUS RECORD
    page_lines.py --test

BUS: `bus.jsonl` ({"t", "at", "b"} a line) or a `pai-bus` recording ({"header", "payload_b64"}). RECORD: memory's `day.*.jsonl`. Each packed or not, or a folder of them. No model is
asked, nothing is written down; it prints counts and clocks, no word, no name, no id.

**The page** is what a step was given (`asked`, by the stream): its sentences on how things are. **The truth** is the topic of whoever senses it, never `world/state`: the page is made from
that, so the two would agree in every mistake. The two clocks are laid on each other by the steps, which stand in both.

| line | held against |
|---|---|
| the time | the clock of the row |
| who is in view, "no face now", how long ago the last one | `humans/faces/tracked`: a face 0.70 sure or a tenth of the picture tall; one that is neither counts for both |
| somebody is here, and for how long | such a face, a line settled as said to it, a hand on it (`controls/touch`), or a body the eyes still see with no face (`room/presence`; how often by that alone is a line of its own), within 100 s; and no hole of three minutes in all that time |
| somebody sits at the desk, for how long | such a face, no hole of three minutes (the eyes forgive two) |
| when somebody last spoke, in the picture and the sentence | `hearing/line` with words, excluding lines settled as nobody's or the lamp's by `call/verdict` |
| nothing said for so long, somebody speaks now | `hearing/line`, `hearing/turn`, `speaker/played` |
| the body, the light (and whose, in what and for how long another one), that it speaks now | `body/posture`, `light/drawn`, or the light chosen while a feeling breathes in it (`light/show`), `speaker/played` |
| it can't make out sounds, by its reason | shut, or nothing from the microphone: `gate/senses` and `ears/level`; only just beginning: `ears/classes`, no window read since the gate opened |
| a part doesn't work | that part's own topic, come since it was told as down |
| for how long its body has stood so, somebody has been speaking, it hasn't spoken | `body/posture`, `hearing/turn`, `speaker/played` |
| that it hasn't moved, how long ago it last did | `body/joint_states`: a joint turned by a tenth of a radian within a second, since then |
| that something pushes it, that nothing does (`ce9c7cb3b3`) | `body/hand`, within a second and a half |
| how its last move went, how long ago (`ce9c7cb3b3`) | `act/progress`: the newest end of a move that began, that is no piece of an act, no breathing and no giving way to a hand |
| whether it is dark before its eyes | `eyes/light` within five seconds |
| of a line just heard, whether it was said to the lamp | the newest `call/verdict` on that very line by then |
| for how long it has sat the same way | `body/joint_states`: a joint of its arm turned by a tenth of a radian within a second, since then |
| "a talk with it is open" in "The picture" | a word to it or of its own within 30 s, a hand within 10, or a line that turned out to be a call; told as closed it isn't checked |
| the numbers in "The picture": in view, turned to it, the last face, words, touch, the air | as the same facts above; `air/state` within half a minute |
| it has the time to itself, and since when | no line settled as said to it since, no near face turned to it for three seconds; "on your own": no near face |
| somebody is turned to it or talking with it | a face turned to it within 10 s, a word to it or of its own within 30 s, a line just being said that turns out to be a call, or a hand; by a face under 0.14 alone it counts as right and has a row of its own |
| nobody has answered what it said | a line settled as said to it since |

A line is *wrong* only where the sensor plainly says otherwise, with a second and a half to either side; where it says nothing the line isn't checked, and that is counted. Air, the time of
the eyes on a thing, the picture's description and what is told of memory are checked nowhere here.

**Bars, before any run:** each line wrong in at most 5 of 100, from 50 checks on. Pages with at least one wrong line: at most 1 in 5."""
import argparse, base64, bisect, collections, datetime, functools, gzip, json, lzma, math, pathlib, re, sys  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("humans/faces/tracked", "call/verdict", "hearing/line", "hearing/turn", "speaker/played", "voice/saying", "body/posture", "light/drawn", "light/show", "gate/senses", "ears/level",
          "thought/step", "controls/touch", "voice/state", "tasks/progress", "attention/focus", "body/now", "expression/state", "ears/classes", "diagnostics", "robot/health", "body/joint_states", "voice/line", "act/progress", "body/hand", "room/presence", "air/state", "humans/bodies/tracked", "eyes/light")
WORLD = "world/state"        # only with `--world`: whole it is 0.7 GB an hour
# Each part by the name the page has for it, and what it says all the while it works.
PART = {"body": "body/posture", "voice": "voice/state", "ears": "ears/level", "eyes": "humans/faces/tracked", "gate": "gate/senses", "tasks": "tasks/progress", "attention": "attention/focus",
        "expression": "expression/state", "light": "light/drawn"}
TOPIC = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"')
WHEN = re.compile(r'"(?:at_unix_ms|at)"\s*:\s*(\d{13})\b')
NEAR_MS, HERE_MS, HOLE_MS = 1_500, 100_000, 180_000
REST = {"idle", "tilt_left", "tilt_right", "look_up", "dip", "settle"}        # `pai-world`'s REST_MOVES: with no cause, how it breathes and sits
GAP_MS = 10_000
TURNED = 0.1        # 6 degrees within a second: what somebody in the room sees move. How it breathes is under it.
LONG = r"(\d+) (s|min|h)(?: (\d+) min)?"


def shows_somebody(body):
    """As `Body::shows_somebody` of `pai-msgs` has it: both shoulders sure enough, and far enough apart."""
    points = body.get("keypoints") or []
    if len(points) < 7:
        return False
    left, right = points[5], points[6]
    return min(left.get("score") or 0, right.get("score") or 0) >= 0.3 and abs((left.get("x") or 0) - (right.get("x") or 0)) >= 0.15


def turned_to_it(face):
    """As `turned_to_lamp` of `pai-msgs` has it: where their eyes were read they say it, else the head (until 29 Dec, 12:50 this went by the head alone)."""
    looking = face.get("looking")
    return (face.get("facing") if looking is None else looking) is True


def rows(paths, glob):
    for file in [file for path in paths for file in (sorted(path.glob(glob)) if path.is_dir() else [path])]:
        with open(file, "rb") as plain:
            first = plain.read(6)
        # The lamp packs its closed records as xz since 31 December: read as plain, a day was one without a line.
        way = gzip.open if first[:2] == b"\x1f\x8b" else lzma.open if first == b"\xfd7zXZ\0" else open
        with way(file, "rb") as lines:
            while True:
                try:
                    line = lines.readline()
                except EOFError:        # one still being written
                    break
                if not line:
                    break
                yield line


def span(found, coarse=False):
    """What "39 min" or "1 h 5 min" can stand for, in ms: from, and up to. `coarse`: hours alone are whole ones."""
    n, unit, minutes = int(found[0]), found[1], found[2]
    one = {"s": 1_000, "min": 60_000, "h": 3_600_000}[unit]
    low = n * one + int(minutes or 0) * 60_000
    return low, low + (one if unit != "h" or coarse else 60_000)


class Bus:
    def __init__(self):
        self.early, self.judged, self.here, self.now = [], [], [], 0
        self.of_line = collections.defaultdict(list)        # each line's verdicts: when, whether it is taken for said to the lamp, and whether for good
        self.said, self.over, self.settled = [], {}, collections.defaultdict(list)        # each time a line had words: when they were spoken, since when that's known, whose line; when it was over; and whom it was for, as settled
        self.begun, self.calls = {}, []        # when a line was first told as called; and [from, to] of each that was settled as a call
        self.world = None        # (from, to) in ms: only there `world/state` is read
        self.ends, self.acts = [], set()        # each move that is over: when, how, of what and why; and the ids of the library's acts, whose pieces are no moves by themselves
        self.at, self.what = collections.defaultdict(list), collections.defaultdict(list)
        self.by_joint = collections.defaultdict(list)       # when each joint turned so
        self.joints, self.moves = collections.deque(), []       # the last second of them; and [from, to] of each time one turned by `TURNED` within a second

    def take(self, line):
        head = line[:700].decode(errors="replace")
        found = TOPIC.search(head) or TOPIC.search(line[-300:].decode(errors="replace"))
        if not found or found[1] not in TOPICS and not (self.world and found[1] == WORLD):
            return
        if found[1] == WORLD:        # by its time alone first: not one row more is opened than is asked for
            when = WHEN.search(head)
            if when and not self.world[0] <= int(when[1]) < self.world[1]:
                return
        try:
            one = json.loads(line)
            body = json.loads(base64.b64decode(one["payload_b64"])) if "payload_b64" in one else one["b"]
            at = one["header"]["at_unix_ms"] if "header" in one else one["at"]
        except (ValueError, KeyError, TypeError):
            return
        if found[1] == "humans/faces/tracked":        # each face: whether it is near, and whether it is near and turned to the lamp
            size = [((one.get("ymax") or 0) - (one.get("ymin") or 0) >= 0.14, turned_to_it(one)) for one in body.get("faces") or []]
            self.at["faces near"].append(at)
            self.what["faces near"].append(size)
        if found[1] == "body/joint_states":
            return self.turns(at, body.get("position") or [])
        self.now = at
        value = self.cut(found[1], body)
        if value is not None:
            self.at[found[1]].append(at)
            self.what[found[1]].append(value)

    def turns(self, at, stand):
        self.at["body/joint_states"].append(at)
        self.what["body/joint_states"].append(True)
        while self.joints and not at - 1_000 <= self.joints[0][0] <= at:
            self.joints.popleft()
        each = [(abs(a - b), n) for _, one in list(self.joints)[:1] if len(one) == len(stand) for n, (a, b) in enumerate(zip(one, stand))]
        by = max(each, default=(0, 0))
        for far, joint in each:
            if far >= TURNED:
                self.by_joint[joint].append(at)
        if by[0] >= TURNED:
            if self.moves and 0 <= at - self.moves[-1][1] < NEAR_MS:
                self.moves[-1][1:] = at, max(self.moves[-1][2], by)
            else:
                self.moves.append([at, at, by])
        self.joints.append((at, stand))

    def moved(self, since, until):
        # Any of it in that time, as it may have begun before (Learn, 29 Dec: a move from 25 to 3.5 s ago was none "in 20 s").
        return bool(self.turned_since(since, until))

    def turned_since(self, since, until):
        """Which joints turned in that time, numbered from 0 as `body/joint_states` has them."""
        return {joint for joint, times in self.by_joint.items() if bisect.bisect_right(times, since) < bisect.bisect_left(times, until)}

    def turned(self):
        """Each turn of a joint: when, how long, how far within a second and which joint, and the act that was under way or had just ended. No act: nobody told it to, and the page, which counts acts, can't know."""
        acts = list(zip(self.at["act/progress"], self.what["act/progress"]))
        for begun, ended, (far, joint) in self.moves:
            near = [what for at, what in acts if what and begun - 10_000 <= at <= ended + NEAR_MS]
            yield begun, (ended - begun) / 1000, math.degrees(far), joint, near[-1] if near else None

    def holds(self, topic, at, same):
        """Since when the newest value has been one of which `same` is true."""
        n = bisect.bisect_right(self.at[topic], at) - 1
        if n < 0 or not same(self.what[topic][n]):
            return None
        # From one value to the one before it, not row by row: a lamp stands the same way for hours, and a day has some 14,000 pages.
        n = self.first(topic, n)
        while n > 0 and same(self.what[topic][n - 1]):
            n = self.first(topic, n - 1)
        return self.at[topic][n] if n else None

    def first(self, topic, n):
        """The first row, without a break, that has the value of row `n`."""
        if topic not in self.firsts:
            its = self.firsts[topic] = []
            for at, value in enumerate(self.what[topic]):
                its.append(its[-1] if at and value == self.what[topic][at - 1] else at)
        return self.firsts[topic][n]

    def cut(self, topic, body):
        """Only what is held against a line."""
        if topic == "humans/faces/tracked":
            faces = body.get("faces") or []
            tall = lambda one: (one.get("ymax") or 0) - (one.get("ymin") or 0)
            return sum((one.get("confidence") or 0) >= 0.7 or tall(one) >= 0.1 for one in faces), len(faces)
        if topic == "call/verdict" and self.world:        # the early ones too, for `with_whom` alone: they are taken back or settled later
            called = body.get("called") or {}
            self.early.append((self.now, " ".join(filter(None, ("called by " + str(called.get("why")) if called.get("open") else "not called", str(body["kind"]) if body.get("kind") else "", "settled" if body.get("settled") else "early", "seems for it" if body.get("seems_for_it") else "")))))
        if topic == "call/verdict" and (body.get("called") or {}).get("open") and body.get("line"):
            begun = self.begun.setdefault(body["line"], self.now)
            if body.get("settled"):
                self.calls.append((begun, self.now))
        if topic == "call/verdict" and body.get("line") and body.get("settled"):
            self.settled[body["line"]].append((self.now, body.get("said_to")))
        if topic == "call/verdict" and body.get("line"):
            self.of_line[body["line"]].append((self.now, bool((body.get("called") or {}).get("open")), bool(body.get("settled"))))
        if topic == "call/verdict":
            # As `CallVerdict::to_the_lamp` has it: a stop or a wait is said to the lamp too, and opens nothing (until 29 Dec, 16:40 only what opens counted here).
            opened, halts = bool((body.get("called") or {}).get("open")), body.get("kind") in ("stop", "pause")
            if body.get("settled"):
                self.judged.append((self.now, " ".join(filter(None, (str(body["kind"]) if halts else "opened" if opened else f"for {body.get('said_to') or 'nobody named'}", "second reading" if body.get("again") else "")))))
            return (opened or halts, body.get("said_to")) if body.get("settled") else None
        if topic == "hearing/line":
            line = body.get("line") or f"without an id, {self.now}"
            if body.get("final"):
                self.over.setdefault(line, self.now)
            if body.get("words"):
                self.said.append((min(self.now, self.over.get(line, self.now)), self.now, line))        # a second reading of it is nobody speaking then
            return bool(body.get("words"))
        if topic == "speaker/played":
            return str(body.get("of"))
        if topic == "voice/line":        # by whom and of which ask; never its words
            return str(body.get("ask")), str(body.get("by")), str(body.get("source"))
        if topic == "body/hand":
            return body.get("pushed") is True
        if topic == "act/progress" and body.get("kind") == "move":
            if str(body.get("what")).startswith("act."):
                self.acts.add(body.get("id"))
            how = {"done": "did", "failed": "failed", "stopped": "cut"}.get(body.get("status"))
            # As `Moved::of` of `pai-mind` has it: what never began moved nothing, and giving way to a hand is `did` behind the move that was stopped.
            if how and body.get("began") is not False and not (how == "did" and body.get("why") == "hand") and not (
                    not body.get("cause") and how != "failed" and str(body.get("what")).removeprefix("move.") in REST):
                self.ends.append((self.now, how, body.get("cause"), body.get("why")))
        if topic == "act/progress":
            return (str(body.get("id")), str(body.get("status")), str(body.get("what"))) if str(body.get("what")).split(".")[0] in ("move", "act", "body", "posture") else None
        if topic == "hearing/turn":
            return body.get("state")
        if topic == "body/posture":
            return body.get("stand"), body.get("share")
        if topic == "light/drawn":
            return lit(body)
        if topic == "light/show":        # a feeling breathes in a light that was chosen: the page tells that one, and is right to
            asked = body.get("request") or {}
            return lit(body.get("chosen")), lit(asked.get("light")), (asked.get("claim") or {}).get("source") in SIGNS
        if topic == "ears/classes":
            return body.get("status") != "unavailable"
        if topic == "eyes/light":
            return body.get("dark")
        if topic == "air/state":
            return body.get("co2_ppm"), body.get("pm2_5")
        if topic == "room/presence":
            return body.get("someone") is True
        if topic == "humans/bodies/tracked":        # whether one is sure enough to hold somebody there, never its points
            return any(map(shows_somebody, body.get("bodies") or []))
        if topic == "voice/state":
            return " ".join([str(body.get("state")), *(name for name in ("remark", "holds") if body.get(name))])
        if topic == WORLD and isinstance(body.get("here"), dict) and body.get("at_ms"):
            # What it goes by for somebody being there: since when each of its own signs is, on its own clock. Times alone.
            self.here.append((self.now, body["here"].get("someone") is True, {key[:-3]: body["at_ms"] - when // 1000 for key, when in body["here"].items() if key.endswith("_us") and isinstance(when, int)}))
        if topic == WORLD:        # never the truth of a line: only which of its own facts a wrong one stood on
            signals = body.get("signals") or {}
            return tuple(name for name, holds in (("talk open", body.get("conversation_open")), ("a face turned", body.get("facing_lamp")), ("an answer under way", signals.get("talk")), ("a look-up owed", signals.get("looking"))) if holds)
        if topic == "gate/senses":
            return bool(body.get("open"))
        if topic == "diagnostics":        # what a part says of itself: no person is in it
            return body.get("name"), body.get("level")
        if topic == "robot/health":
            return {one.get("name"): one.get("level") for one in body.get("items") or []}
        return body.get("id") if topic == "thought/step" else True

    def recorded(self, at):
        """Since when the bus was recorded without a hole of ten seconds up to `at`; None where it wasn't then. What isn't in a recording didn't therefore not happen."""
        n = bisect.bisect_right(self.starts, at) - 1
        after = bisect.bisect_right(self.every, at)
        # At the edge of a hole too: a row just before it and one just after it.
        whole = 0 < after < len(self.every) and self.every[after] - self.every[after - 1] <= GAP_MS or after and at - self.every[after - 1] <= NEAR_MS
        return self.starts[n] if n >= 0 and whole else None

    def settle(self):
        self.firsts = {}
        self.every = sorted(at for topic, times in self.at.items() if topic != "faces near" for at in times)
        self.starts = [at for before, at in zip([float("-inf"), *self.every], self.every) if at - before > GAP_MS]
        for topic, at in self.at.items():
            order = sorted(range(len(at)), key=at.__getitem__)
            self.at[topic], self.what[topic] = [at[n] for n in order], [self.what[topic][n] for n in order]
        # When it was seen that somebody is with it, and when a face alone.
        self.faces = [at for at, (shows, _) in zip(self.at["humans/faces/tracked"], self.what["humans/faces/tracked"]) if shows]
        self.any_face = [at for at, (_, every) in zip(self.at["humans/faces/tracked"], self.what["humans/faces/tracked"]) if every]
        self.to_it = [at for at, (opened, _) in zip(self.at["call/verdict"], self.what["call/verdict"]) if opened]
        # Whoever has turned their face away is still there while the eyes see their body.
        held = [at for at, someone in zip(self.at["room/presence"], self.what["room/presence"]) if someone]
        self.plain_signs = sorted(self.faces + self.to_it + self.at["controls/touch"])
        self.signs = sorted(self.plain_signs + held)
        self.bodies = [at for at, sure in zip(self.at["humans/bodies/tracked"], self.what["humans/bodies/tracked"]) if sure]
        self.sign_holes, self.face_holes = wide(self.signs), wide(self.faces)
        self.speaking = [at for at, state in zip(self.at["hearing/turn"], self.what["hearing/turn"]) if state in ("speaking", "resumed", "goes_on")]
        self.said.sort()

    def spoken(self, at):
        """When somebody last spoke, as `pai-world`'s `said.rs` has it: by a line's words, until it's settled that nobody said them or the lamp did, as a television's. By what was settled at `at`, and a moment before."""
        out = []
        for by in (at, at - NEAR_MS):
            for when, known, line in reversed(self.said[:bisect.bisect_right(self.said, (at, float("inf")))]):
                if known <= by and self.was_for(line, by) not in ("nobody", "own"):
                    out.append(when)
                    break
        return out

    def was_for(self, line, at):
        """Whom it was for by the newest word on it that was settled by then; None: nobody had said."""
        return next((whom for told, whom in reversed(self.settled.get(line, ())) if told <= at), None)

    def others_since(self, at, since):
        """Whether a line that was heard since then was for another person or for somebody on the phone, by what was settled at `at` (`LastWith::of`): by when it was heard, not by when it was judged."""
        # When it was over, as the world keeps it: words that come later take that entry's place. Without its end on record, when it was judged first.
        heard = lambda line, told: self.over.get(line, told[0][0])
        return any(self.was_for(line, at) in ("person", "phone") and since <= heard(line, told) <= at for line, told in self.settled.items() if told[0][0] <= at and told[-1][0] >= since)

    def around(self, topic, at, before=NEAR_MS, after=300):
        times = self.at[topic]
        return self.what[topic][bisect.bisect_left(times, at - before):bisect.bisect_right(times, at + after)]

    def comes(self, topic, at):
        """Whether it has been coming for the last twenty seconds."""
        times = self.at[topic]
        last = times[bisect.bisect_left(times, at - 20_000):bisect.bisect_right(times, at)]
        return bool(last) and at - last[-1] <= 5_000 and len(last) >= 5


def why_down(part, told, says, at, bus):
    """One row on a part that was told as not working while its own topic came: for how long, in the program's own words, and what the part and the health of the whole said just before."""
    own = [(when, level) for when, (name, level) in zip(bus.at["diagnostics"], bus.what["diagnostics"]) if name == part and when <= at][-1:]
    whole = [(when, items.get(part, "not in it")) for when, items in zip(bus.at["robot/health"], bus.what["robot/health"]) if when <= at][-1:]
    ago = lambda one: f"{one[0][1]}, {(at - one[0][0]) / 1000:.1f} s before" if one else "never heard"
    times = bus.at[PART[part]]
    n = bisect.bisect_right(times, at)
    since = n - 1
    while since > 0 and times[since] - times[since - 1] <= 5_000:
        since -= 1
    return f"| {part} | {told} | {re.sub(r'[0-9]+', 'N', says or '')} | {ago(own)} | {ago(whole)} | {(at - times[since]) / 1000:.0f} s |"


def works(bus, topic, told, at):
    """Whether a part told as down for `told` was at work: its own topic came since then. What it sent before it stopped shows nothing; a restart was taken for a wrong line by that."""
    begun = at - max(span(told)[0], 500) + 500
    since = [one for one in bus.at[topic][bisect.bisect_right(bus.at[topic], begun):] if one <= at + NEAR_MS]
    return len(since) >= 2


def last(times, at):
    n = bisect.bisect_right(times, at)
    return times[n - 1] if n else None


def wide(times):
    """Where there was none for longer than `HOLE_MS`: the last before each such time."""
    return [a for a, b in zip(times, times[1:]) if b - a > HOLE_MS]


def hole(times, holes, since, until):
    """Whether there was none for longer than that somewhere from `since` to `until`."""
    first, final = bisect.bisect_left(times, since), bisect.bisect_right(times, until)
    if first == final:
        return until - since > HOLE_MS
    n = bisect.bisect_left(holes, times[first])
    return times[first] - since > HOLE_MS or until - times[final - 1] > HOLE_MS or n < len(holes) and holes[n] < times[final - 1]


def lit(light):
    return (bool(light.get("on")), light.get("colour"), light.get("level")) if light else None


# Shown over the light for a moment. The page tells the light under it (`WorldState.self.light`).
SIGNS = ("expression-called", "expression-notice", "expression-startled", "expression-waits_for_them")
WHOSE = ("the person's own light", "the light a person asked you for", "the light you asked for", "your mood's glow", "the light of the skill", "a skill's light",
         "the light a paired computer asked for", "the light the app is showing", "a light another part of you asked for")


def light_apart(line, told, bus, at):
    """How the light the page tells differs from the one drawn: whose the page says it is, in what, and how long the drawn one had been so. Fixed words alone."""
    whose = next((one for one in WHOSE if one in line), "nobody's")
    n = since = bisect.bisect_right(bus.at["light/drawn"], at) - 1
    if n < 0:
        return f"{whose}, none drawn before"
    on, colour, level = bus.what["light/drawn"][n]
    what = "told off, was on" if told[0] and on else "told on, was off" if not told[0] and not on else "the colour" if (colour or "").replace("_", " ") != told[1] else "the level alone" if str(level) != told[2] else "right a moment before"
    since = bus.first("light/drawn", n)
    age = at - bus.at["light/drawn"][since]
    return f"{whose}: {what}, so for {'under 3 s' if age < 3_000 else 'under 10 s' if age < 10_000 else 'under 1 min' if age < 60_000 else 'over 1 min'}"


def light_there(page, at, bus):
    """One row on a page whose light is wrong: what it tells, what the ring drew, now and before, and what had been asked for. Colours and levels alone."""
    if not dict(check(page, at, bus)).get("which light it shows"):
        return
    name = lambda one: "none" if not one else "off" if not one[0] else f"{one[1]} {one[2]}"
    line = next(line for line in page.split("\n") if "Your light now: " in line)
    told = re.search(r"now: (?:(off)|([a-z ]+) at level (\d))", line)
    whose = next((one for one in WHOSE if one in line), "nobody's")
    since = re.search(r", since ([^,]*?)\.?$", line)

    def lately(topic, show):
        rows, n = [], bisect.bisect_right(bus.at[topic], at + 300) - 1
        while n >= 0 and len(rows) < 3 and at - bus.at[topic][n] < 120_000:
            n = bus.first(topic, n)
            rows.append(f"{show(bus.what[topic][n])} since {(at - bus.at[topic][n]) / 1000:.1f} s")
            n -= 1
        return " ← ".join(rows) or "none"

    asked = lambda one: (f"chosen {name(one[0])}, breathes {name(one[1])}" if one[0] else f"asked {name(one[1])}") + (", a sign over it" if one[2] else "")
    yield f"| {'off' if told[1] else f'{told[2]} {told[3]}'}, {whose}, since {since[1] if since else 'not told'} | {lately('light/drawn', name)} | {lately('light/show', asked)} |"


EARS = {"your ears are shut": "shut", "your ears are only just beginning": "just beginning", "you have too much else to do": "too busy", "nothing comes from your microphone": "no sound",
        "the part of you that tells sounds apart doesn't work": "broken"}


def no_ears(why, low, at, bus):
    """The gate is open. Whether the reason told for hearing no sounds can be: which one, and for how long it was told."""
    why = EARS.get(why, "another")
    told = f"{why}, told for {'under 5 s' if low < 5_000 else 'under 1 min' if low < 60_000 else 'over 1 min'}"
    if why in ("shut", "no sound"):
        return f"{told}: the microphone heard" if bus.comes("ears/level", at) else ""
    if why != "just beginning" or not bus.at["ears/classes"]:
        return None
    shut = [one for one, is_open in zip(bus.at["gate/senses"], bus.what["gate/senses"]) if not is_open and one <= at]
    read = [one for one, whole in zip(bus.at["ears/classes"], bus.what["ears/classes"]) if whole and (shut[-1] if shut else 0) < one <= at]
    return f"{told}: they had begun, and read a sound before" if read else ""


def last_move(bus, at):
    """[(when, how, why)] of the newest move over by then, and of any that ended about as the page was made: either may have been read."""
    # Whether a failed one was done nobody can tell, by `RobotOutcome::is_not_known`.
    unknown = lambda how, why: how == "failed" and why in ("not_known", "uncertain")
    ends = sorted((when, "not known" if unknown(how, why) else how, why or "") for when, how, cause, why in bus.ends if cause not in bus.acts and when <= at + 300)
    old = [one for one in ends if one[0] < at - NEAR_MS]
    return old[-1:] + [one for one in ends if one[0] >= at - NEAR_MS]


def how_it_went(words):
    """The outcome that the page's words for it stand for (`Moved::words`), and whether they say that something pushed."""
    how = "did" if words == "was done" else "cut" if words.startswith("was cut short") else "failed" if words.startswith("didn't work") else "not known" if words.startswith("nobody can tell") else None
    return how, "pushed against it" in words


def ago(times, at, low, high, began):
    """Whether the last of `times` was so long ago. Where the recording begins later than what is told, nobody can say."""
    was = last(times, at)
    if was is None or was < began:
        return None if not times or at - high - max(5_000, low // 10) <= began else "it was longer ago"
    return "" if fits(at - was, low, high) else "it was later" if at - was < low else "it was longer ago"


def spoke_ago(bus, at, low, high, began):
    """`ago` of when somebody last spoke. Right by either: what was settled just then may have been read or not."""
    found = [ago([one], at, low, high, began) for one in bus.spoken(at)]
    return "" if "" in found else found[0] if found else None


def fits(age, low, high):
    slack = max(5_000, low // 10)
    return low - slack <= age <= high + slack


def alone_there(bus, at):
    """Nobody's face, word or hand for over 100 s, and the page has somebody there. A body it still sees may be theirs with their face down, or a coat on the chair: said, not decided."""
    body = last(bus.bodies, at)
    return "no face, no word to it and no hand for over 100 s" + ("" if not bus.at["humans/bodies/tracked"] else ", but a body in view" if body is not None and at - body <= 20_000 else ", nor a body")


def who_was_there(mine, bus, shift):
    """Each stretch of pages with somebody there and no face, word or hand: its clock, and how long ago each sign of anybody was at its first and at its last page. Times alone."""
    runs = []
    for at, _, text in mine:
        if any(kind == "that somebody is here" and wrong for kind, wrong in check(text, at + shift, bus)):
            if runs and at - runs[-1][-1] < 60_000:
                runs[-1].append(at)
            else:
                runs.append([at])
    held = [at for at, someone in zip(bus.at["room/presence"], bus.what["room/presence"]) if someone]
    for run in runs:
        since = lambda times: " → ".join("never" if was is None else f"{(at + shift - was) / 1000:.0f} s" for at in (run[0], run[-1]) for was in [last(times, at + shift)])
        lately = [f"{what}, {(run[0] + shift - when) / 1000:.0f} s" for when, what in bus.judged if run[0] + shift - 130_000 < when <= run[0] + shift][:12]
        yield run[0], run[-1], len(run), " · ".join(lately) or "none", since(bus.faces), since(bus.to_it), since(bus.at["controls/touch"]), since(bus.bodies), since(held)


def world_had(bus):
    """Each time the world's own word on somebody being there turned, or one of its signs came, went or was new: when, and how old each is. And a silence of the eyes over three seconds."""
    was = None
    heard = bus.at["room/presence"]
    for at, someone, ages in bus.here:
        begun = {key: at - age for key, age in ages.items()}
        if was is None or someone != was[0] or begun.keys() != was[1].keys() or any(abs(when - was[1][key]) > 2_000 for key, when in begun.items() if key != "last_sign"):
            n = bisect.bisect_right(heard, at)
            eyes = f"{(at - heard[n - 1]) / 1000:.0f} s" if n else "never"
            yield at, "somebody" if someone else "nobody", " · ".join(f"{key} {age / 1000:.0f} s" for key, age in sorted(ages.items())), eyes
            was = someone, begun


LINE = re.compile(r'^  - .*?ago: (?:\d+: )?(\{.*\})$')


def heard_now(page, at, bus):
    """Each line the page tells as just heard, against what `call/verdict` had said of it by then: [wrong]. A line is told as its page was made, so a word that came within a second and a half of it is no fault."""
    under = page.partition("Heard since the last moment:\n")[2].split("\n") if "Heard since the last moment:\n" in page else []
    for row in under:
        if not row.startswith("  "):
            break
        found = LINE.match(row)
        try:
            told = json.loads(found[1]) if found else None
        except ValueError:
            told = None
        known = bus.of_line.get((told or {}).get("line")) if isinstance(told, dict) else None
        if not known or not isinstance(told.get("called"), dict):
            yield None
            continue
        opened = bool(told["called"].get("open"))
        by_then = [one for one in known if one[0] <= at - NEAR_MS]
        lately = [one for one in known if at - NEAR_MS < one[0] <= at + 300]
        if not by_then:
            yield "" if lately else None
        elif opened == by_then[-1][1] or any(opened == one[1] for one in lately):
            yield ""
        else:
            yield ("told as said to it, and that was taken back" if opened else "told as not said to it, and it was") + (", for good" if by_then[-1][2] else ", so far")


def a_talk(bus, at):
    """Whether anything on the bus speaks for somebody being with it, but for a face: a word to it or of its own within 30 s, a hand within 10, or a line just being said that turned out to be a call."""
    return bool(bus.around("speaker/played", at, 30_000) or bus.around("controls/touch", at, 10_000) or any(at - 30_000 < one <= at + 300 for one in bus.to_it)
                or any(begun - 300 <= at <= settled for begun, settled in bus.calls))        # somebody was just calling it: known for good only once their line was over (29 Dec, 7 of 14)


def in_the_picture(page, at, bus, began):
    """The fields of "The picture: {...}" that a sensor settles: [(kind, wrong)]. The others are counted as unchecked by `what_is_checked.py`."""
    line = next((one for one in page.split("\n") if one.startswith("The picture: ")), None)
    try:
        told = json.loads(line[len("The picture: "):]) if line else {}
    except ValueError:
        return
    inside = lambda *way: functools.reduce(lambda one, key: one.get(key) if isinstance(one, dict) else None, way, told)
    faces, near = bus.around("humans/faces/tracked", at), bus.around("faces near", at)
    people, facing = inside("people_in_view"), inside("facing_lamp")
    between = lambda n, low, high: "" if low <= n <= high else "more than there were" if n > high else "fewer than there were"
    if people is not None:
        yield "in the picture: how many are in view", between(people, min(shows for shows, _ in faces), max(every for _, every in faces)) if faces else None
    if facing is not None:
        turned = [sum(turned for _, turned in one) for one in near]
        yield "in the picture: how many are turned to it", between(facing, min(sum(tall and turned for tall, turned in one) for one in near), max(turned)) if near else None
    seen = inside("seen", "face_ms_ago")
    if seen is not None:
        sure, every = ago(bus.faces, at, seen, seen, began), ago(bus.any_face, at, seen, seen, began)
        yield "in the picture: how long ago a face was seen", None if None in (sure, every) else "" if "" in (sure, every) or (every, sure) == ("it was later", "it was longer ago") else every
    spoke = inside("heard", "spoke_ms_ago")
    if spoke is not None:
        yield "in the picture: how long ago somebody spoke", spoke_ago(bus, at, spoke, spoke, began)
    if inside("conversation_open") is True:
        yield "in the picture: that a talk with it is open", None if not bus.at["call/verdict"] or at - began < 30_000 else "" if a_talk(bus, at) else "no word to it or of its own for 30 s, no hand"
    if inside("here", "someone") is False:
        yield "in the picture: that nobody is here", None if not near else "a face was near, for 3 s" if all(any(tall for tall, _ in one) for one in bus.around("faces near", at, 3_000)) else ""
    touched = inside("touch", "ms_ago")
    if touched is not None:
        yield "in the picture: how long ago it was touched", ago(bus.at["controls/touch"], at, touched, touched, began)
    air = bus.around("air/state", at, 30_000)
    for key, name, n in (("co2_ppm", "the carbon dioxide", 0), ("pm2_5_ug_m3", "the fine dust", 1)):
        value = inside("air", key)
        if value is not None:
            read = [one[n] for one in air if one[n] is not None]
            yield f"in the picture: {name}", None if not read else "" if min(read) * 0.98 - 1 <= value <= max(read) * 1.02 + 1 else "another value than was read in the last half minute"


def check(page, at, bus):
    """[(the line's kind, what is wrong with it: '' for right, None for not checked)] of one page. `at`: its time on the bus's clock."""
    out = []
    began = bus.recorded(at)
    if began is None:
        return out
    say = lambda kind, wrong: out.append((kind, wrong))
    out.extend(in_the_picture(page, at, bus, began))
    flat = [line for line in page.split("\n") if line]
    find = lambda pattern: next((found for line in flat for found in [re.match(pattern, line)] if found), None)
    faces = bus.around("humans/faces/tracked", at)
    views = [line for line in flat if line.startswith("In view (")]
    if views:
        say("how many are in view", None if not faces else "" if min(shows for shows, _ in faces) <= len(views) <= max(every for _, every in faces)
            else "told of more than there were" if len(views) > max(every for _, every in faces) else "told of fewer")
    no_face = find(r"You see no face now\. The last one you saw was " + LONG + r" ago") or find(r"You have seen no face since you began to watch")
    if no_face:
        say("that it sees no face", None if not faces else "a face was there" if all(shows for shows, _ in faces) else "")
        if no_face.re.groups:
            low, high = span(no_face.groups(), coarse=True)
            sure, every = ago(bus.faces, at, low, high, began), ago(bus.any_face, at, low, high, began)
            say("how long ago the last face was", None if not faces or None in (sure, every) else "" if "" in (sure, every) or (every, sure) == ("it was later", "it was longer ago") else every)
    here = find(r"Someone has been here with you for " + LONG)
    if here:
        sign, (low, _) = last(bus.signs, at), span(here.groups())
        quiet = sign is None or at - sign > HERE_MS
        say("that somebody is here", None if quiet and (not faces or at - began < HERE_MS) else alone_there(bus, at) if quiet else "")
        plain = last(bus.plain_signs, at)
        if not quiet and (plain is None or at - plain > HERE_MS):        # true by the eyes' own word, which nothing else here can check
            say("the same, by a body without a face alone", "")
        if not quiet:
            say("for how long somebody has been here", None if not faces or at - low < began else "not all that time" if hole(bus.signs, bus.sign_holes, at - low, at) else "")
    if find(r"Someone is here with you now\. Somebody was "):        # the same after a time in which its eyes didn't look
        sign = last(bus.signs, at)
        quiet = sign is None or at - sign > HERE_MS
        say("that somebody is here", None if quiet and (not faces or at - began < HERE_MS) else alone_there(bus, at) if quiet else "")
    clock = find(r"It is (\d\d):(\d\d) on (\w+)(?: (\d+) (\w+))?")
    if clock:
        there = [datetime.datetime.fromtimestamp((at + by) / 1000, ZONE) for by in (-61_000, 0, 5_000)]
        say("the time", "" if any((f"{one:%H}", f"{one:%M}", f"{one:%A}", *((f"{one.day}", f"{one:%B}") if clock[4] else (None, None))) == clock.groups() for one in there) else "another day" if clock[3] not in {f"{one:%A}" for one in there} or clock[4] and clock[4] not in {f"{one.day}" for one in there} else "another time")
    sat = find(r"Someone has been sitting at the desk for " + LONG)
    if sat:
        low, _ = span(sat.groups())
        say("for how long somebody has sat there", None if not faces or at - low < began else "not all that time" if hole(bus.faces, bus.face_holes, at - low, at) else "")
    spoke = next((re.search(r"Someone last spoke here " + LONG + r" ago", line) for line in flat if "Someone last spoke here" in line), None)
    if spoke:
        say("how long ago somebody spoke", spoke_ago(bus, at, *span(spoke.groups(), coarse=True), began))
    talking = find(r"Someone (is speaking|has paused|is speaking again|else goes on)")
    quiet = find(r"Nothing has been said for " + LONG)
    if quiet:
        low, _ = span(quiet.groups())
        times = [one for one in (max(bus.spoken(at - 1_000), default=None), last(bus.at["speaker/played"], at - 1_000)) if one and one >= began]
        speaks = last(bus.speaking, at)
        say("that nothing has been said", "somebody was speaking just then" if talking or speaks and at - speaks < NEAR_MS else None if not times else
            "somebody spoke, or it did" if at - max(times) < low - 5_000 else "")
    if talking:
        n = bisect.bisect_right(bus.at["hearing/turn"], at + 300)
        states = set(bus.around("hearing/turn", at)) | ({bus.what["hearing/turn"][n - 1]} if n else set())
        say("that somebody is speaking", None if not n or bus.at["hearing/turn"][n - 1] < max(began, at - 60_000) else "the line was over" if states == {"ended"} else "")
    body = find(r"Your body: (\w+)(?: at your full height, settled to (\d+)% up|, (\d+)% up)")
    if body:
        stands, share = bus.around("body/posture", at), int(body[2] or body[3])
        same = lambda is_: is_ is not None and (abs(is_ - share) <= 5 or share == 100 and is_ >= 90)
        say("how its body stands", None if not stands else "" if any(stand == body[1] and same(is_) for stand, is_ in stands) else
            "another height" if any(stand == body[1] for stand, _ in stands) else "another stand")
    # "A lamp stands until it is folded" (`body/posture`, contract 0.82): a fold it took back is no end of its standing.
    stood = find(r"Your body: (\w+).*? up, for " + LONG)
    if stood:
        since, (low, _) = bus.holds("body/posture", at, lambda one: one[0] == stood[1] or stood[1] == "standing" and one[0] != "folded"), span(stood.groups()[1:])
        say("for how long its body has stood so", None if since is None or since <= began + 2_000 else "it hadn't stood so that long" if at - since < low - 5_000 else "")
    speaks_for = find(r"Someone (is speaking again after a pause|is speaking|has paused in the middle of speaking|else goes on talking), for " + LONG)
    if speaks_for:
        state = {"is speaking": ("speaking",), "has paused in the middle of speaking": ("pausing",), "is speaking again after a pause": ("resumed",), "else goes on talking": ("goes_on",)}[speaks_for[1]]
        alone, line = bus.holds("hearing/turn", at, lambda one: one in state), bus.holds("hearing/turn", at, lambda one: one != "ended")
        (low, high) = span(speaks_for.groups()[1:])
        say("for how long somebody has been speaking", None if alone is None or line is None or min(alone, line) <= began + 2_000 else "" if fits(at - alone, low, high) or fits(at - line, low, high) else "longer than it was" if low > at - line else "shorter than it was")
    itself = find(r"You spoke (?:last, )?" + LONG + r" ago, and nobody has answered yet")
    if itself:
        told = ago(bus.at["speaker/played"], at, *span(itself.groups(), coarse=True), began)
        # By the page itself it speaks just then: a longer line is told once it is over, and this counts from the one before.
        now = any(line.startswith("What you are doing now: ") and "speaking (" in line for line in flat)
        say("how long ago it spoke itself", told and f"{told}, {'while the page says that it speaks' if now else 'and by the page it is silent'}")
    still = find(r"You have the time to yourself: .*?, for (?:at least )?" + LONG + r" now\. In that time you haven't moved")
    if still:
        low, _ = span(still.groups())
        say("that it hasn't moved", None if low < 5_000 or not bus.around("body/joint_states", at) or at - low < began else "its joints had turned" if bus.moved(at - low + 2_000, at - NEAR_MS) else "")
    dark = find(r"Before your eyes it (?:has been|is) (dark|light)")
    if dark:
        said = bus.around("eyes/light", at, 5_000)
        say("whether it is dark before its eyes", None if not said or None in said else "" if (dark[1] == "dark") in said else "the eyes say the other")
    for wrong in heard_now(page, at, bus):
        say("of a line just heard, whether it was said to the lamp", wrong)
    sat = find(r"You have sat the same way for " + LONG)
    if sat:
        low, _ = span(sat.groups())
        known = low >= 5_000 and bus.around("body/joint_states", at) and at - low >= began
        turned = bus.turned_since(at - low + 3_000, at - NEAR_MS) if known else set()
        # Its arm alone says how it sits: the head and the base turn after whoever is there. By the body's own word a talk leaves it as it sits.
        spoke = bool(bus.at["speaker/played"]) and any(at - low <= one <= at for one in bus.at["speaker/played"][bisect.bisect_left(bus.at["speaker/played"], at - low):][:1])
        say("for how long it has sat the same way", None if not known else f"its arm had turned since{', and it had spoken' if spoke else ''}" if turned & ARM else "")
    # What it did and, since 29 December, where it only looked: whichever was later is what it says of its last move.
    own = find(r"You have the time to yourself: .* In that time you have (?:moved|only turned to look elsewhere)[^\n]*")
    moved = re.findall(r"last " + LONG + " ago", own[0]) if own else []
    if moved:
        low = min(span(one)[0] for one in moved)
        say("how long ago it last moved", None if low < 5_000 or not bus.around("body/joint_states", at) or at - low < began else "its joints had turned since" if bus.moved(at - low + 3_000, at - NEAR_MS) else "")
    hands = bus.around("body/hand", at)
    if find(r"Nothing is pushing against your body\."):
        say("that nothing pushes against it", None if not hands else "something did" if all(hands) else "")
    if find(r"A hand is pushing your body"):
        say("that a hand pushes it", None if not hands else "" if any(hands) else "nothing did, by its body")
    ended = find(r"Your last move, " + LONG + r" ago, (.*)\.$")
    if ended:
        low, high = span(ended.groups(), coarse=True)
        newest, (how, pushed) = last_move(bus, at), how_it_went(ended[4])
        unknown = not newest or how is None or newest[0][0] < began
        # Of two that may have been read, the one it tells of is the one its age fits: how it went is held against that alone.
        its = [one for one in newest if fits(at - one[0], low, high)]
        say("how long ago its last move ended", None if unknown else "" if its else "it was later" if at - newest[-1][0] < low else "it was longer ago")
        was = its or newest[-1:]
        say("how its last move went", None if unknown else "" if any(one == how and (why == "hand") == pushed for _, one, why in was) else f"told as {how}{', pushed' * pushed}, it was {was[-1][1]}{', pushed' * (was[-1][2] == 'hand')}")
    light = find(r"Your light now: (?:(off)|([a-z ]+) at level (\d))")
    if light:
        drawn = bus.around("light/drawn", at)
        shows = bus.around("light/show", at)
        lights = drawn + [chosen for chosen, breathes, _ in shows if chosen and breathes in drawn]
        want = (lambda one: not one[0]) if light[1] else (lambda one: one[0] and one[2] == int(light[3]) and (one[1] or "").replace("_", " ") == light[2])
        say("which light it shows", None if not drawn else "" if any(map(want, lights)) else None if any(sign for *_, sign in shows) else light_apart(light.string, light.groups(), bus, at))
    doing = find(r"What you are doing now: (.*)")
    if doing and "speaking (" in doing[1]:
        played = bus.at["speaker/played"]
        say("that it is speaking", None if not played or at - began < NEAR_MS else "" if bus.around("speaker/played", at, after=NEAR_MS) else "nothing was played")
    ears = find(r"You haven't been able to tell the sounds in the room for " + LONG + r", as ([^.]*)")
    if ears:
        gates = bus.around("gate/senses", at, 2_000)
        say("that it can't make out sounds", None if not gates else "" if not all(gates) else no_ears(ears[4], span(ears.groups())[0], at, bus))
    for _, low, says in amiss(page):
        # Said once and kept until a seated lamp is let stand (`unlifted_said`): of a stand that failed once it goes on for hours, through every stand since.
        lifts = re.search(r"the (elbow|shoulder) pushed as hard as it may and didn't move", says)
        if lifts:
            known = low >= 5_000 and bus.around("body/joint_states", at) and at - low >= began
            say("that its arm couldn't lift it", None if not known else "that joint had turned since" if {"shoulder": 1, "elbow": 2}[lifts[1]] in bus.turned_since(at - low + 3_000, at) else "")
        # The body leaves such a joint alone for two seconds and doesn't say which of its three it was (29 Dec, 5:53: "My arm's stuck"). All three turned since: it can't be so any more.
        if "resistance" not in says:
            continue
        named = {JOINT[name] for name in JOINT if name in says}        # from `103ed98adc` on it says which, and that it hasn't moved since
        known = low >= 3_000 and bus.around("body/joint_states", at) and at - low >= began
        turned = bus.turned_since(at - low + 2_000, at) if known else set()
        if named:
            say("that a joint met resistance", None if not known else "the joint it names had turned since" if named & turned else "")
        else:
            say("that a joint met resistance", None if not known or not MET <= turned else "each joint it can mean had turned since")
    broken = find(r"Not working in you now: (.*)")
    if broken:
        for part, *told in re.findall(r"(?:^|; )([a-z_ ]+), for " + LONG, broken[1]):
            topic = PART.get(part)
            say(f"that a part doesn't work: {part}" if topic else "that a part doesn't work: another", None if not topic or not bus.at[topic] or at - span(told)[0] < began else "it was at work" if works(bus, topic, told, at) else "")
    alone = find(r"You have the time to yourself: (.*), for (?:at least )?" + LONG + r" now\. In that time")
    if alone:
        low, _ = span(alone.groups()[1:])
        spoken_to = [one for one in bus.to_it if at - low + 2_000 < one < at - 1_000]
        near = [any(tall for tall, _ in one) for one in bus.around("faces near", at)]
        turned = [any(near and facing for near, facing in one) for one in bus.around("faces near", at, 3_000)]
        say("that it has the time to itself", None if not bus.at["call/verdict"] or not turned or at - low < began else "somebody had spoken to it" if spoken_to else
            "somebody near was turned to it, for 3 s" if all(turned) else "told as on its own: a face was near" if alone[1] == "you are on your own" and near and all(near) else "")
    if find(r"Somebody is turned to you or talking with you now\."):
        seen = [one for faces_then in bus.around("faces near", at, 10_000) for one in faces_then if one[1]]
        close = any(near for near, _ in seen) or a_talk(bus, at)
        say("that somebody is turned to it or talking with it", None if not faces else "" if close or seen else "no face turned to it for 10 s, no word to it or of its own for 30 s, no hand")
        if seen and not close:        # true, but how much is it worth?
            say("the same, by a face across the room alone", "")
    touched = find(r"Somebody last touched you " + LONG + r" ago")
    if touched:
        say("how long ago it was touched", ago(bus.at["controls/touch"], at, *span(touched.groups(), coarse=True), began))
    nothing = find(r"Nothing (?:new|heard or happened) since your last step \(" + LONG + r" ago\)")
    if nothing:
        say("how long ago its last thought was", ago(bus.at["thought/step"], at, *span(nothing.groups(), coarse=True), began))
    waits = find(r"You spoke (?:last, )?" + LONG + r" ago, and nobody has answered yet")
    if waits:
        low, high = span(waits.groups(), coarse=True)
        since = at - low + 2_000
        say("that nobody has answered it", None if not bus.at["call/verdict"] or since < began else "somebody had" if any(since < one < at - 1_000 for one in bus.to_it[bisect.bisect_left(bus.to_it, since):]) else "")
    others = next((line for line in flat if "People have talked here" in line), None)
    if others:
        # "Since then": since the latest of the times the page itself tells just before, of a face, of a hand and of what was said to it (`LastWith`). A later word to it that the page doesn't tell of isn't meant.
        # With none told, by the sensors. A line is told by when it was said, so one judged just behind that may be from before it.
        ages = [span(told, coarse=True)[1] for told in re.findall(r"(?:The last one you saw was|What you took as said to you|last touched you) " + LONG + " ago", page)]
        contact = at - min(ages) if ages else max((one for one in (last(bus.faces, at), last(bus.at["controls/touch"], at), last(bus.to_it, at)) if one is not None), default=None)
        said = bus.others_since(at, contact - NEAR_MS if contact is not None else 0)
        say("that others have talked to each other", "" if said else None if contact is None else "nobody had, since the last sign of anybody")
    return out


def downs(page, at, bus):
    line = next((one for one in page.split("\n") if one.startswith("Not working in you now: ")), "")
    for part, told, says in re.findall(r"(?:: |; )([a-z_]+), for (\d+ (?:s|min|h)(?: \d+ min)?)(?:: ([^;]*?))?(?=;|\.?$)", line):
        if part in PART and bus.at[PART[part]] and works(bus, PART[part], re.match(LONG, told).groups(), at):
            yield why_down(part, told, says, at, bus)


def closer(page, at, bus):
    """One row on a page whose time for its own speaking or its own standing is wrong: what the sensor had instead. Ids without their numbers, no word."""
    kind = lambda name: re.sub(r"[0-9a-f]*[0-9][0-9a-f]*", "N", name)
    for what, wrong in check(page, at, bus):
        if not wrong or what not in ("how long ago it spoke itself", "for how long its body has stood so"):
            continue
        line = next(line for line in page.split("\n") if line.startswith("You spoke " if "spoke" in what else "Your body: "))
        told = " ".join(re.search(r"(?:for |last, |spoke )" + LONG, line)[0].split())
        if "spoke" in what:
            n = bisect.bisect_right(bus.at["speaker/played"], at) - 1
            name = bus.what["speaker/played"][n]
            first = n
            while first > 0 and bus.what["speaker/played"][first - 1] == name:
                first -= 1
            lines = [(when - at, by, source) for when, (ask, by, source) in zip(bus.at["voice/line"], bus.what["voice/line"]) if ask == name]
            was = f"played `{kind(name)}` from {(at - bus.at['speaker/played'][first]) / 1000:.1f} to {(at - bus.at['speaker/played'][n]) / 1000:.1f} s before; its line: " + (f"{lines[0][1]}, {lines[0][2]}, told {lines[0][0] / 1000:+.1f} s from here" if lines else "never told")
        else:
            rows, n = [], bisect.bisect_right(bus.at["body/posture"], at) - 1
            while n >= 0 and len(rows) < 4 and at - bus.at["body/posture"][n] < 600_000:
                if n == 0 or bus.what["body/posture"][n - 1][0] != bus.what["body/posture"][n][0]:
                    rows.append(f"{bus.what['body/posture'][n][0]} since {(at - bus.at['body/posture'][n]) / 1000:.1f} s")
                n -= 1
            was = " ← ".join([*rows, f"before that {bus.what['body/posture'][n][0]}"] if n >= 0 else rows)
        yield f"| {told} | {was} |"


def pages(record):
    """Each step's page once: when, its id, and the text. And when each was answered, to lay the clocks on each other."""
    out, answered = [], {}
    for line in record:
        if b'"stream"' not in line or b'"part"' in line[:40] and b'"what":"part"' in line:
            continue
        try:
            row = json.loads(line)
        except ValueError:
            continue
        name, facts = row.get("id") or "", row.get("facts") or {}
        if row.get("by") != "stream" or not re.fullmatch(r".*-\d+", name):
            continue
        if row.get("what") == "asked" and facts.get("round") == 1:
            text = ((row.get("words") or {}).get("messages") or [{}])[-1].get("content")
            if isinstance(text, str) and text.startswith("A new moment"):
                out.append((row["at_ms"], name, text))
        elif row.get("what") == "answered":
            answered[name] = row["at_ms"]
    return out, answered


def with_whom(text, at, bus):
    """What the lamp went by where nobody was turned to it or talking with it: how it stood just then, and since when. No words, no names."""
    if not any(kind == "that somebody is turned to it or talking with it" and what for kind, what in check(text, at, bus)):
        return
    def now(topic):
        n = bisect.bisect_right(bus.at[topic], at + 300) - 1
        return "never told" if n < 0 else f"{bus.what[topic][n] if isinstance(bus.what[topic][n], str) else ', '.join(bus.what[topic][n]) or 'none of the four'}, for {(at - bus.at[topic][bus.first(topic, n)]) / 1000:.0f} s"
    def ago(times):
        n = bisect.bisect_right(times, at + 300) - 1
        return f"{(at - times[n]) / 1000:.0f} s" if n >= 0 else "never"
    lately = [f"{what}, {(at - when) / 1000:.0f} s" for when, what in sorted(bus.early) if at - 30_000 < when <= at + 300][-3:]
    yield f"| {now(WORLD)} | {now('hearing/turn')} | {now('voice/state')} | {ago(bus.to_it)} | {ago(bus.at['speaker/played'])} | {' · '.join(lately) or 'none'} |"


JOINT = {"base_yaw": 0, "head_roll": 3, "head_pitch": 4}
ARM = {1, 2}        # what lifts and folds it
MET = {0, 3, 4}        # base yaw, head roll, head pitch: `pai-body` says of these alone that one met resistance


def amiss(page):
    """[(part, for how many ms, its own words)] of what is told as working, but not as it should."""
    line = next((one.split(": ", 1)[1] for one in page.split("\n") if one.startswith("Working in you, but not as it should: ")), "")
    for told in re.split(r"; (?=\w+, for \d)", line):
        found = re.match(r"(\w+), for " + LONG + r"(?:: (.*?))?\.?$", told)
        if found:
            yield found[1], span(found.groups()[1:4])[0], found[5] or ""


def told_amiss(mine, bus, shift):
    """Each telling once, by its last page: from when to when, and which joints had turned meanwhile."""
    last = {}
    for at, _, text in mine:
        for part, low, says in amiss(text):
            begun = next((key for key in last if key[0] == part and abs(key[1] - (at - low)) < 5_000 + low // 10), (part, at - low))
            pages = last[begun][0] + 1 if begun in last else 1
            last[begun] = pages, at, low, says
    for (part, _), (pages, at, low, says) in last.items():
        joints = sorted(joint + 1 for joint in bus.turned_since(at + shift - low + 2_000, at + shift))
        yield at, part, low // 1000, pages, re.sub(r"\d+", "N", says)[:90], ", ".join(map(str, joints)) or "none"


def show(name, mine, bus, shift):
    seen, wrong, open_, stretch, bad = collections.Counter(), collections.defaultdict(collections.Counter), collections.Counter(), collections.defaultdict(list), 0
    known = 0
    unrecorded = sum(bus.recorded(at + shift) is None for at, _, _ in mine)
    for at, _, text in mine:
        found = check(text, at + shift, bus)
        bad += any(what for _, what in found)
        known += any(what is not None for kind, what in found if kind != "the time" or what)
        for kind, what in found:
            if what is None:
                open_[kind] += 1
                continue
            seen[kind] += 1
            if what:
                wrong[kind][what] += 1
                stretch[kind].append(at)
    print(f"\n## {name}: {len(mine)} pages\n\n| the line says | checked | wrong | in 100 | and how | clock of the first and the last | couldn't be checked |\n|---|---:|---:|---:|---|---|---:|")
    clock = lambda at: f"{datetime.datetime.fromtimestamp(at / 1000, ZONE):%H:%M}"
    share = lambda kind: sum(wrong[kind].values()) / seen[kind]
    for kind in sorted(seen, key=share, reverse=True):
        count = sum(wrong[kind].values())
        how = " · ".join(f"{what} {n}" for what, n in wrong[kind].most_common())
        times = f"{clock(stretch[kind][0])} to {clock(stretch[kind][-1])}" if count else ""
        mark = "**" if seen[kind] >= 50 and share(kind) > 0.05 else ""
        print(f"| {mark}{kind}{mark} | {seen[kind]} | {count} | {100 * share(kind):.1f} | {how} | {times} | {open_[kind]} |")
    for kind in sorted(set(open_) - set(seen)):
        print(f"| {kind} | 0 | – | – | | | {open_[kind]} |")
    near = [f"| {clock(at)}:{at // 1000 % 60:02} {row}" for at, _, text in mine for row in closer(text, at + shift, bus)]
    if near:
        print("\n| clock | the page said | what was there |\n|---|---|---|")
        print("\n".join(near[:60]))
    if unrecorded:
        print(f"\n{unrecorded} of these pages lie where the bus wasn't recorded: not checked.")
    over = [kind for kind in seen if seen[kind] >= 50 and share(kind) > 0.05]
    there = [f"| {clock(first)}:{first // 1000 % 60:02} to {clock(final)}:{final // 1000 % 60:02} | {' | '.join(map(str, row))} |" for first, final, *row in who_was_there(mine, bus, shift)]
    if there:
        print("\n| told of somebody here, and no face, word or hand for over 100 s | pages | lines judged in the 130 s before the first page | the last face, at the first page and the last | word to it | hand | sure body | the eyes had somebody there |\n|---|---:|---|---|---|---|---|---|")
        print("\n".join(there[:40]))
    turned = [f"| {clock(at - shift)}:{(at - shift) // 1000 % 60:02} | {' | '.join(row)} |" for at, *row in world_had(bus)] if bus.world else []
    if turned:
        print("\n| the world's own word on somebody being there, as it turned | | how old each of its signs was | the eyes' last word before |\n|---|---|---|---:|")
        print("\n".join(turned[:80]))
    down = [f"| {clock(at)}:{at // 1000 % 60:02} {row}" for at, _, text in mine for row in downs(text, at + shift, bus)]
    if down:
        print("\n| told as not working, and was at work | part | for | in its own words | what it last said of itself | what the whole's health last said of it | its topic had been coming for |\n|---|---|---|---|---|---|---|")
        print("\n".join(down[:40]))
    whom = [f"| {clock(at)}:{at // 1000 % 60:02} {row}" for at, _, text in mine for row in with_whom(text, at + shift, bus)]
    if whom:
        print("\n| told of somebody with it, and nobody was | what the world had | the line being said | its voice | last word to it, before | last word of its own, before | what was judged in the 30 s before |\n|---|---|---|---|---:|---:|---|")
        print("\n".join(whom[:30]))
    lights = [f"| {clock(at)}:{at // 1000 % 60:02} {row}" for at, _, text in mine for row in light_there(text, at + shift, bus)]
    if lights:
        print("\n| the light told, another was drawn | the page | the ring drew | what had been asked of it |\n|---|---|---|---|")
        print("\n".join(lights[:60]))
    off = list(told_amiss(mine, bus, shift))
    if off:
        print("\n| told as not as it should be, last at | part | s | pages | in its own words | joints that turned meanwhile (1 base, 4 roll, 5 pitch of the head) |\n|---|---|---:|---:|---|---|")
        print("\n".join(f"| {clock(at)}:{at // 1000 % 60:02} | {part} | {long} | {pages} | {says} | {joints} |" for at, part, long, pages, says, joints in off[:40]))
    # A page of which nothing could be checked is no right page: 4 wrong of 4 were "4 of 100, met" with 96 of those beside them (Learn, 29 Dec).
    verdict = "no verdict" if not known else "met (1 in 5)" if bad <= known / 5 else "MISSED (1 in 5)"
    print(f"\n**Bars:** wrong more than 5 in 100: {', '.join(sorted(over, key=share, reverse=True)) or 'none'}. Pages with at least one wrong line: {bad} of {known} of which something could be checked, {verdict}"
          + (f"; {len(mine) - unrecorded - known} more with nothing else to check." if len(mine) - unrecorded > known else "."))


def test_packed():
    import tempfile
    with tempfile.TemporaryDirectory() as folder:
        for name, packed in (("1.jsonl", b"a\nb\n"), ("2.jsonl.gz", gzip.compress(b"a\nb\n")), ("3.jsonl.xz", lzma.compress(b"a\nb\n"))):
            pathlib.Path(folder, name).write_bytes(packed)
        assert list(rows([pathlib.Path(folder)], "*.jsonl*")) == [b"a\n", b"b\n"] * 3


def test():
    test_packed()
    bus, t = Bus(), 1_798_435_020_000
    send = lambda s, topic, **body: bus.take(json.dumps({"t": topic, "at": t + int(s * 1000), "b": body}).encode())
    face = {"confidence": 0.9, "ymin": 0.2, "ymax": 0.5}
    for s in range(0, 1200):
        send(s, "humans/faces/tracked", faces=[face] if s < 300 else [])
        send(s, "gate/senses", open=True)
        send(s, "ears/level", level_db=-40)
        send(s, "body/posture", stand="standing", share=70)
        send(s, "light/drawn", on=True, colour="warm", level=1)
    send(200, "hearing/line", words="x")
    send(201, "call/verdict", settled=True, called={"open": True})
    send(900, "hearing/line", line="l-9", words="x")
    send(901, "call/verdict", line="l-9", settled=True, called={"open": False}, said_to="person")
    send(195, "speaker/played", of="d")
    bus.settle()
    told = lambda s, *lines: {kind: what for kind, what in check("A new moment (clock).\n" + "\n".join(lines), t + s * 1000, bus) if what is not None or "how long" not in kind}
    first = told(250, "In view (f1): somebody; who it is isn't known just now, for 4 min.", "Someone has been here with you for 4 min.", "Someone has been sitting at the desk for 4 min.",
                 "Your body: standing, 70% up, for 1 min.", "Your light now: warm at level 1 of 5, the light you asked for, since before you started.", "You spoke last, 55 s ago, and nobody has answered yet.",
                 "Nothing has been said for 49 s.")
    assert first == {"how many are in view": "", "that somebody is here": "", "for how long somebody has been here": "", "for how long somebody has sat there": "", "how its body stands": "",
                     "which light it shows": "", "that nobody has answered it": "somebody had", "that nothing has been said": "", "how long ago it spoke itself": ""}, first
    then = told(1100, "In view (f1): somebody; who it is isn't known just now, for 4 min.", "Someone has been here with you for 18 min.", "You haven't been able to tell the sounds in the room for 1 s, as your ears are shut. Whether x.",
                "Your body: folded, 0% up, for 1 min.", "Your light now: blue at level 3 of 5, x.", "Nothing has been said for 5 min.", "Not working in you now: body, for 5 min: x; memory, for 1 h.",
                "People have talked here since then, to each other or on the phone, not to you.")
    assert then == {"how many are in view": "told of more than there were", "that somebody is here": "no face, no word to it and no hand for over 100 s", "that it can't make out sounds": "shut, told for under 5 s: the microphone heard",
                    "how its body stands": "another stand", "which light it shows": "nobody's: the colour, so for over 1 min", "that nothing has been said": "somebody spoke, or it did", "that a part doesn't work: body": "it was at work",
                    "that a part doesn't work: another": None, "that others have talked to each other": ""}, then
    gone = told(1100, "You see no face now. The last one you saw was 13 min ago. Someone last spoke here 3 min ago.")
    assert gone == {"that it sees no face": "", "how long ago the last face was": "", "how long ago somebody spoke": ""}, gone
    both = told(1100, "Someone is speaking, for 40 s.", "Nothing has been said for 10 s.")
    assert both == {"that somebody is speaking": None, "that nothing has been said": "somebody was speaking just then"}, both
    late = told(1100, "You see no face now. The last one you saw was 2 min ago. Someone last spoke here 9 s ago.")
    assert late["how long ago the last face was"] == "it was longer ago" and late["how long ago somebody spoke"] == "it was longer ago", late
    rows = list(light_there("Your light now: blue at level 3 of 5, the light you asked for, since 5 s ago.", t + 1_050_000, bus))
    assert len(rows) == 1 and rows[0].startswith("| blue 3, the light you asked for, since 5 s ago | warm 1 since ") and list(light_there("Your light now: warm at level 1 of 5, the light you asked for, since 5 s ago.", t + 1_050_000, bus)) == [], rows
    off = told(1100, "Your light now: off, your mood's glow, since 5 s ago.")
    assert off == {"which light it shows": "your mood's glow: told off, was on, so for over 1 min"}, off
    low = told(1100, "Your light now: warm at level 3 of 5, the light of the skill x, since 5 s ago.")
    assert low == {"which light it shows": "the light of the skill: the level alone, so for over 1 min"}, low
    send(1099.5, "light/show", chosen={"on": True, "colour": "blue", "level": 3}, request={"light": {"on": True, "colour": "warm", "level": 1}})
    bus.settle()
    breathes = told(1100, "Your light now: blue at level 3 of 5, breathe, the light you asked for, since 5 s ago.")
    assert breathes == {"which light it shows": ""}, breathes
    send(1099.6, "light/show", request={"claim": {"source": "expression-called"}, "light": {"on": True, "colour": "warm", "level": 1}})
    bus.settle()
    assert told(1100, "Your light now: red at level 3 of 5, your mood's glow, since 5 s ago.") == {"which light it shows": None}
    ears = "You haven't been able to tell the sounds in the room for 12 s, as your ears are only just beginning. Whether there were any since, you don't know."
    assert told(1100, ears) == {"that it can't make out sounds": None}
    send(1000, "ears/classes", status="ok")
    send(1090, "ears/classes", status="unavailable", reason="starting")
    bus.settle()
    assert told(999, ears) == {"that it can't make out sounds": ""}
    assert told(1100, ears) == {"that it can't make out sounds": "just beginning, told for under 1 min: they had begun, and read a sound before"}
    send(1095, "diagnostics", name="body", level="ok")
    send(1099, "robot/health", items=[{"name": "body", "level": "stale"}])
    bus.settle()
    down = list(downs("x\nNot working in you now: memory, for 1 h: gone; body, for 5 min: not heard from for 12 s; eyes, for 2 s.\ny", t + 1_100_000, bus))
    assert down == ["| body | 5 min | not heard from for N s | ok, 5.0 s before | stale, 1.0 s before | 1100 s |", "| eyes | 2 s |  | never heard | not in it, 1.0 s before | 1100 s |"], down
    # A restart: it was there until a moment ago, and is told as down since then. That is right.
    for s in range(1200, 1206):
        send(s, "gate/senses", open=True)
    bus.settle()
    begun, still = 1202, 'Not working in you now: body, for 3 s: stopped.'
    assert told(begun, still) == {"that a part doesn't work: body": ""} and told(1100, still) == {"that a part doesn't work: body": "it was at work"}
    alone = "You have the time to yourself: {}, for 5 min now. In that time you have moved 3 times, last 9 s ago."
    assert told(1100, alone.format("you are on your own")) == {"that it has the time to itself": ""}
    assert told(400, alone.format("the people here are busy without you, none of them turned to you or talking with you")) == {"that it has the time to itself": "somebody had spoken to it"}
    assert told(290, alone.format("you are on your own").replace("5 min", "9 s")) == {"that it has the time to itself": "told as on its own: a face was near"}
    turned = "Somebody is turned to you or talking with you now."
    assert told(202, turned) == {"that somebody is turned to it or talking with it": ""} and told(1100, turned)["that somebody is turned to it or talking with it"], told(202, turned)
    # Its joints: a look aside at 1300 s, breathing before and after. It folded at 1310 s, and somebody spoke from 1320 s on.
    for n in range(13_800):
        s = 1210 + n / 100
        send(s, "body/joint_states", position=[0.0 if s < 1300 else min((s - 1300) * 0.5, 0.4), 0.55 + 0.01 * (n % 7) / 7])
    for s in range(1200, 1348):
        send(s, "body/posture", stand="standing" if s < 1310 else "folded", share=70 if s < 1310 else 0)
        send(s, "hearing/turn", state="ended" if s < 1320 else "speaking")
    bus.settle()
    assert len(bus.moves) == 1, bus.moves
    for s in (1405, 1450):        # up, and a fold it takes back
        for n in range(50):
            send(s + n, "body/posture", stand="standing" if n > 1 or s == 1405 else "folding", share=70)
            send(s + n, "gate/senses", open=True)
    for s in range(1348, 1405):
        send(s, "body/posture", stand="folded", share=0)
    bus.settle()
    assert told(1490, "Your body: standing, 70% up, for 1 min.")["for how long its body has stood so"] == "" and told(1490, "Your body: standing, 70% up, for 3 min.")["for how long its body has stood so"] == "it hadn't stood so that long"
    alone = "You have the time to yourself: you are on your own, for {} now. In that time you {}."
    of = lambda s, line, kind: told(s, line)[kind]
    for what, wrong in (("have moved once, last 1 min ago, and turned to look elsewhere 2 times, last 40 s ago", ""), ("have only turned to look elsewhere, 2 times, last 40 s ago", ""),
                        ("have moved once, last 2 min ago, and turned to look elsewhere once, last 1 min ago", "its joints had turned since")):
        assert of(1340, alone.format("2 min", what), "how long ago it last moved") == wrong, what
    turns = list(bus.turned())
    assert [(round((at - t) / 1000), joint, act) for at, _, _, joint, act in turns][:1] == [(1300, 0, None)], turns
    send(1295, "act/progress", id="a", status="running", what="act.lean")
    assert next(bus.turned())[4] == ("a", "running", "act.lean")
    assert of(1299, alone.format("40 s", "haven't moved"), "that it hasn't moved") == "" and of(1340, alone.format("50 s", "haven't moved"), "that it hasn't moved") == "its joints had turned"
    assert of(1340, alone.format("2 min", "have moved once, last 40 s ago"), "how long ago it last moved") == "" and of(1340, alone.format("2 min", "have moved 3 times, last 1 min ago"), "how long ago it last moved") == "its joints had turned since"
    assert of(1340, "Your body: folded, 0% up, for 30 s.", "for how long its body has stood so") == "" and of(1340, "Your body: folded, 0% up, for 1 min.", "for how long its body has stood so") == "it hadn't stood so that long"
    assert of(1340, "Someone is speaking, for 20 s.", "for how long somebody has been speaking") == "" and of(1340, "Someone is speaking, for 45 s.", "for how long somebody has been speaking") == "longer than it was"
    assert of(1340, "You spoke last, 19 min ago, and nobody has answered yet.", "how long ago it spoke itself") == "" and of(1340, "You spoke last, 5 min ago, and nobody has answered yet.", "how long ago it spoke itself") == "it was longer ago, and by the page it is silent"
    # A hole of two minutes in the recording: what somebody said in it, and that a line ended in it, nobody can say from it.
    holed = Bus()
    for s in [*range(0, 300), *range(420, 700)]:
        holed.take(json.dumps({"t": "gate/senses", "at": t + s * 1000, "b": {"open": True}}).encode())
    for s in (100, 290):
        holed.take(json.dumps({"t": "hearing/line", "at": t + s * 1000, "b": {"words": "x"}}).encode())
    holed.settle()
    said = lambda s, long: check(f"You see no face now. Someone last spoke here {long} ago.", t + s * 1000, holed)
    assert said(360, "20 s") == [] and dict(said(430, "40 s"))["how long ago somebody spoke"] is None and dict(said(690, "1 min"))["how long ago somebody spoke"] == "it was longer ago", said(690, "1 min")
    near = list(closer("x\nYour body: folded, 0% up, for 1 min.\nYou spoke last, 5 min ago, and nobody has answered yet.", t + 1_340_000, bus))
    assert near == ["| for 1 min | folded since 30.0 s ← before that standing |", "| last, 5 min | played `d` from 1145.0 to 1145.0 s before; its line: never told |"], near
    show("a test", [(t + 1_100_000, "r-1", "A new moment (clock).\nSomeone has been here with you for 18 min.")] * 60, bus, 0)
    bus.world = t, t + 1_095_000
    send(1099, "world/state", conversation_open=False)        # after what was asked for: not opened
    send(1090, "world/state", conversation_open=True, facing_lamp=0, signals={"talk": None})
    for s, line, open_, settled in ((1150, "c-1", True, False), (1160, "c-1", True, True), (1170, "c-2", True, False), (1175, "c-2", False, True)):
        send(s, "call/verdict", line=line, settled=settled, called={"open": open_, "why": "name"} if open_ else {"open": False})
        send(s, "humans/faces/tracked", faces=[])
    bus.settle()
    kind = "that somebody is turned to it or talking with it"
    assert [bool(told(s, turned)[kind]) for s in (1155, 1149)] == [False, True] and not told(1172, turned)[kind], "within 30 s of the first call"
    bus.to_it = [one for one in bus.to_it if one < t + 1_100_000]
    assert [bool(told(s, turned)[kind]) for s in (1155, 1172)] == [False, True], "a call taken back is none"
    send(1080, "voice/state", state="listening", holds=True)
    send(1090, "call/verdict", settled=False, called={"open": True, "why": "name"}, kind="start")
    bus.settle()
    whom = list(with_whom("x\n" + turned, t + 1_100_000, bus))
    assert whom == ["| talk open, for 10 s | never told | listening holds, for 20 s | 899 s | 905 s | called by name start early, 10 s |"] and not list(with_whom("x\n" + turned, t + 202_000, bus)), whom
    # Its base, roll and pitch turn in turns behind 1410 s: by 1418 s none of them can be stuck since 1408 s; at 1413 s one still can.
    for n in range(300):
        s_ = 1400 + n / 10
        send(s_, "body/joint_states", position=[0.4 * (s_ > 1411), 0, 0, 0.4 * (s_ > 1414), 0.4 * (s_ > 1416)])
        send(s_, "gate/senses", open=True)
    # Whether anything pushes it, and its last move by the body's own word (30 December).
    body = Bus()
    says = lambda s_, topic, **one: body.take(json.dumps({"t": topic, "at": t + int(s_ * 1000), "b": one}).encode())
    for n in range(300):
        says(n, "gate/senses", open=True)
        says(n, "body/hand", pushed=100 <= n < 120, since_us=0)
    move = dict(kind="move", what="move.look_at_face")
    says(20, "act/progress", id="m-0", status="done", **move)
    says(60, "act/progress", id="a-1", kind="move", what="act.nod", status="started", cause="l-1")
    says(62, "act/progress", id="p-1", kind="move", what="move.drawn", status="stopped", cause="a-1", why="replaced")
    says(64, "act/progress", id="a-1", kind="move", what="act.nod", status="done", cause="l-1")
    says(66, "act/progress", id="b-1", kind="move", what="move.dip", status="done")
    says(68, "act/progress", id="m-1", status="stopped", began=False, why="busy", **move)
    says(69, "act/progress", id="s-1", kind="speech", what="say", status="done")
    says(110, "act/progress", id="m-2", status="stopped", why="hand", cause="s-9", **move)
    says(111, "act/progress", id="y-1", kind="move", what="move.yield", status="done", why="hand")
    body.settle()
    says_ = lambda s_, line: dict(check("A new moment.\n" + line, t + s_ * 1000, body))
    free, last_ = "Nothing is pushing against your body.", "Your last move, {} ago, {}."
    assert says_(80, free) == {"that nothing pushes against it": ""} and says_(110, free) == {"that nothing pushes against it": "something did"} and says_(400, free) == {}
    assert says_(110, "A hand is pushing your body, for 9 s.") == {"that a hand pushes it": ""} and says_(80, "A hand is pushing your body, for 9 s.") == {"that a hand pushes it": "nothing did, by its body"}
    right = {"how long ago its last move ended": "", "how its last move went": ""}
    assert says_(94, last_.format("30 s", "was done")) == right, "the act, and neither its piece nor what breathes, never began or was said"
    assert says_(140, last_.format("30 s", "was cut short, as something pushed against it")) == right, "the move that was stopped, and not the giving way"
    assert says_(140, last_.format("29 s", "was done")) == {**right, "how its last move went": "told as did, it was cut, pushed"}
    assert says_(140, last_.format("30 s", "was cut short (interrupted)")) == {**right, "how its last move went": "told as cut, it was cut, pushed"}
    assert says_(140, last_.format("1 min", "was cut short, as something pushed against it")) == {**right, "how long ago its last move ended": "it was later"}
    # Learn's two: another move over just now lends the old one neither its age nor its end; and that nobody can tell is no "didn't work".
    says(200, "act/progress", id="m-3", status="stopped", why="hand", cause="s-9", **move)
    says(240, "act/progress", id="m-4", status="done", cause="s-9", **move)
    says(270, "act/progress", id="m-5", status="failed", why="not_known", cause="s-9", **move)
    says(290, "act/progress", id="m-6", status="failed", why="servo", cause="s-9", **move)
    body.settle()
    cut_ = "was cut short, as something pushed against it"
    pairs = {(age, how): says_(241, last_.format(age, how)) == right for age in ("41 s", "1 s") for how in ("was done", cut_)}
    assert pairs == {("41 s", "was done"): False, ("41 s", cut_): True, ("1 s", "was done"): True, ("1 s", cut_): False}, pairs
    tell = "nobody can tell whether it was done"
    assert says_(280, last_.format("10 s", tell)) == right and says_(280, last_.format("10 s", "didn't work (not_known)")) == {**right, "how its last move went": "told as failed, it was not known"}
    assert says_(299, last_.format("9 s", "didn't work (servo)")) == right and says_(299, last_.format("9 s", tell)) == {**right, "how its last move went": "told as not known, it was failed"}
    assert says_(65, last_.format("45 s", "was done"))["how long ago its last move ended"] == "" and says_(10, last_.format("5 s", "was done")) == {"how long ago its last move ended": None, "how its last move went": None}
    met = "Working in you, but not as it should: body, for {} s: a joint met resistance and stopped pushing, 1 time in the last minute; memory, for 2 min."
    bus.settle()
    assert list(amiss(met.format(9))) == [("body", 9_000, "a joint met resistance and stopped pushing, 1 time in the last minute"), ("memory", 120_000, "")]
    assert of(1418, met.format(10), "that a joint met resistance") == "each joint it can mean had turned since" and of(1413, met.format(5), "that a joint met resistance") is None
    # The picture's own numbers. Two faces, one of them near and turned to it; words 30 s ago, a hand 60 s ago; 600 ppm.
    lately = Bus()
    for n in range(300):
        for topic, body in (("gate/senses", {"open": True}), ("humans/faces/tracked", {"faces": [{"ymin": 0.1, "ymax": 0.5, "confidence": 0.9, "facing": True}, {"ymin": 0.1, "ymax": 0.4, "confidence": 0.9, "facing": True, "looking": False}]}),
                            ("air/state", {"co2_ppm": 600, "pm2_5": 7.5})):
            lately.take(json.dumps({"t": topic, "at": t + n * 1000, "b": body}).encode())
    for s_, topic, body in ((170, "hearing/line", {"words": "x"}), (170, "hearing/turn", {"state": "speaking"}), (140, "controls/touch", {})):
        lately.take(json.dumps({"t": topic, "at": t + s_ * 1000, "b": body}).encode())
    lately.settle()
    drawn = lambda **told: {kind.split(": ")[1]: wrong for kind, wrong in check("The picture: " + json.dumps(told), t + 200_000, lately)}
    right = drawn(people_in_view=2, facing_lamp=1, seen={"face_ms_ago": 0}, heard={"spoke_ms_ago": 30_000}, touch={"ms_ago": 60_000}, air={"co2_ppm": 600, "pm2_5_ug_m3": 7.5})
    assert len(right) == 7 and set(right.values()) == {""}, right
    false = drawn(people_in_view=3, facing_lamp=0, seen={"face_ms_ago": 40_000}, heard={"spoke_ms_ago": 90_000}, touch={"ms_ago": 5_000}, air={"co2_ppm": 900, "pm2_5_ug_m3": 40})
    assert len(false) == 7 and all(false.values()), false
    # A face until 100 s, a body alone until 250 s: "somebody is here" at 240 s is said beside the body, at 290 s without one.
    coat = Bus()
    shoulders = lambda apart: {"bodies": [{"keypoints": [{"x": 0.5, "y": 0.5, "score": 0.9}] * 5 + [{"x": 0.3, "y": 0.5, "score": 0.9}, {"x": 0.3 + apart, "y": 0.5, "score": 0.9}]}]}
    for n in range(300):
        rows_ = [("gate/senses", {"open": True}), ("humans/faces/tracked", {"faces": [{"ymin": 0.1, "ymax": 0.5, "confidence": 0.9}] if n < 100 else []}), ("humans/bodies/tracked", shoulders(0.4 if n < 250 else 0.05))]
        for topic, body in rows_ + ([("thought/step", {"id": f"s-{n}"})] if n % 10 == 0 else []) + ([("controls/touch", {})] if n == 60 else []):
            coat.take(json.dumps({"t": topic, "at": t + n * 1000, "b": body}).encode())
    coat.take(json.dumps({"t": "call/verdict", "at": t + 220_000, "b": {"settled": True, "line": "l-1", "called": {"open": False}, "said_to": "person"}}).encode())
    coat.settle()
    here_ = lambda s_: dict(check("Someone has been here with you for 4 min.", t + s_ * 1000, coat))["that somebody is here"]
    assert (here_(150), here_(240), here_(290)) == ("", "no face, no word to it and no hand for over 100 s, but a body in view", "no face, no word to it and no hand for over 100 s, nor a body"), (here_(150), here_(240), here_(290))
    row, = who_was_there([(t + s_ * 1000, "", "Someone has been here with you for 4 min.") for s_ in (240, 290)], coat, 0)
    assert row[2:] == (2, "for person, 20 s", "141 s → 191 s", "never → never", "180 s → 230 s", "0 s → 41 s", "never → never"), row
    said_ = dict(check('The picture: {"here":{"someone":false}}\nSomebody last touched you 3 min ago: x.\nNothing new since your last step (4 s ago).', t + 244_000, coat))
    assert said_ == {"in the picture: that nobody is here": "", "how long ago it was touched": "", "how long ago its last thought was": ""}, said_
    assert dict(check('The picture: {"here":{"someone":false}}\nNothing new since your last step (40 s ago).', t + 84_000, coat)) == {"in the picture: that nobody is here": "a face was near, for 3 s", "how long ago its last thought was": "it was later"}
    coat.here = [(t + 1_000, False, {"since": 500}), (t + 2_000, True, {"since": 0, "heard": 0}), (t + 3_000, True, {"since": 1_000, "heard": 1_000}), (t + 24_000, True, {"since": 22_000, "last_heard": 22_000})]
    assert [(at - t, who, signs) for at, who, signs, _ in world_had(coat)] == [(1_000, "nobody", "since 0 s"), (2_000, "somebody", "heard 0 s · since 0 s"), (24_000, "somebody", "last_heard 22 s · since 22 s")], list(world_had(coat))
    # A stop at 160 s is a word to it: nobody's face since 100 s, and "somebody is here" at 240 s is right.
    coat.take(json.dumps({"t": "call/verdict", "at": t + 160_000, "b": {"settled": True, "line": "l-2", "called": {"open": False}, "kind": "stop"}}).encode())
    coat.settle()
    assert here_(240) == "", here_(240)
    # Dark, and three lines: one called and taken back at 210 s, one that is the lamp's, one of which nothing is known yet.
    seen = Bus()
    for n in range(300):
        for topic, body in (("gate/senses", {"open": True}), ("eyes/light", {"dark": True})):
            seen.take(json.dumps({"t": topic, "at": t + n * 1000, "b": body}).encode())
    for s_, line, open_, settled in ((205, "l-1", True, False), (210, "l-1", False, True), (212, "l-2", True, True)):
        seen.take(json.dumps({"t": "call/verdict", "at": t + s_ * 1000, "b": {"line": line, "called": {"open": open_}, "settled": settled}}).encode())
    seen.settle()
    told_ = lambda one, two: "Before your eyes it has been light for 3 min; before that it was dark.\nHeard since the last moment:\n" + "\n".join(
        f'  - {n} s ago: {n}: {{"called":{{"open":{str(open_).lower()}}},"line":"l-{n}","words":"x: {{y}}"}}' for n, open_ in ((1, one), (2, two), (3, False))) + "\nYour body: x"
    assert [wrong for _, wrong in check(told_(True, True), t + 220_000, seen)] == ["the eyes say the other", "told as said to it, and that was taken back, for good", "", None]
    assert [wrong for _, wrong in check(told_(False, False), t + 220_000, seen)][1:] == ["", "told as not said to it, and it was, for good", None]
    assert [wrong for _, wrong in check(told_(True, True), t + 211_000, seen)][1] == ""
    # A talk told as open: the last word to it was at 212 s, so it can be at 230 s and not at 280 s.
    open_ = lambda s_: dict(check('The picture: {"conversation_open":true}', t + s_ * 1000, seen))["in the picture: that a talk with it is open"]
    assert (open_(230), open_(280)) == ("", "no word to it or of its own for 30 s, no hand"), (open_(230), open_(280))
    # What nobody said is nobody speaking: a television's line, its words settled as nobody's. And a second reading of a line is no new word.
    tv = Bus()
    for n in range(0, 400):
        tv.take(json.dumps({"t": "gate/senses", "at": t + n * 1000, "b": {"open": True}}).encode())
    for n, topic, body in ((200, "hearing/line", {"line": "l-1", "final": True, "words": "x"}), (201, "call/verdict", {"line": "l-1", "settled": True, "called": {"open": True}}), (290, "call/verdict", {"line": "l-2", "settled": True, "called": {"open": False}, "said_to": "person"}),
                           (300, "hearing/line", {"line": "l-1", "final": True, "words": "y"}), (350, "hearing/line", {"line": "tv", "final": True, "words": "x"}), (352, "call/verdict", {"line": "tv", "settled": True, "called": {"open": False}, "said_to": "nobody"})):
        tv.take(json.dumps({"t": topic, "at": t + n * 1000, "b": body}).encode())
    tv.settle()
    on_tv = lambda page, s_: dict(check(page, t + s_ * 1000, tv))
    assert on_tv("You see no face now. Someone last spoke here 3 min ago.", 380)["how long ago somebody spoke"] == "" and on_tv("You see no face now. Someone last spoke here 30 s ago.", 380)["how long ago somebody spoke"] == "it was longer ago"
    assert on_tv("You see no face now. Someone last spoke here 1 s ago.", 351)["how long ago somebody spoke"] == ""        # not settled yet
    # The picture and the sentence have the same last words, even without any recorded turns.
    def picture_age(seconds):
        picture = json.dumps({"heard": {"spoke_ms_ago": seconds * 1000}})
        return on_tv("The picture: " + picture, 380)["in the picture: how long ago somebody spoke"]

    assert picture_age(180) == "" and picture_age(30) == "it was longer ago"
    # A newer turn ended without words. Neither its age nor an age between the two is right.
    for n, state in ((370, "speaking"), (372, "ended")):
        tv.take(json.dumps({"t": "hearing/turn", "at": t + n * 1000, "b": {"line": "empty", "state": state}}).encode())
    tv.settle()
    assert picture_age(180) == "" and picture_age(10) == picture_age(50) == "it was longer ago"
    # Learn's three, 30 December: words that came later; one taken back; and one heard before and judged since.
    late = Bus()
    for n in range(0, 200):
        late.take(json.dumps({"t": "gate/senses", "at": t + n * 1000, "b": {"open": True}}).encode())
    judged = lambda line, whom: {"line": line, "settled": True, "called": {"open": False}, "said_to": whom}
    for n, topic, body in ((50, "hearing/line", {"line": "l-1", "final": True, "words": "x"}), (100, "hearing/line", {"line": "l-2", "final": True}), (135, "hearing/line", {"line": "l-2", "final": True, "words": "x"}),
                           (110, "hearing/line", {"line": "l-3", "final": True, "words": "x"}), (111, "call/verdict", judged("l-3", "own")), (140, "controls/touch", {}), (145, "hearing/line", {"line": "l-4", "final": True, "words": "x"}),
                           (146, "call/verdict", judged("l-4", "person")), (149, "call/verdict", judged("l-4", "nobody")), (150, "call/verdict", judged("l-3", "phone")),
                           (112, "hearing/line", {"line": "l-5", "final": True}), (160, "hearing/line", {"line": "l-5", "final": True, "words": "x"}), (161, "call/verdict", judged("l-5", "person")),        # over before the contact, and read better behind it
                           (190, "hearing/line", {"line": "l-6", "final": True}), (195, "hearing/line", {"line": "l-6", "final": True, "words": "x"}), (196, "call/verdict", judged("l-6", "person"))):
        late.take(json.dumps({"t": topic, "at": t + n * 1000, "b": body}).encode())
    late.settle()
    ago_, talked = (lambda s_, told: dict(check(f"You see no face now. Someone last spoke here {told} ago.", t + s_ * 1000, late))["how long ago somebody spoke"]), "that others have talked to each other"
    assert (ago_(120, "70 s"), ago_(120, "20 s"), ago_(139, "39 s")) == ("", "it was longer ago", ""), [ago_(120, "70 s"), ago_(120, "20 s"), ago_(139, "39 s")]
    told_ = lambda s_, since_: dict(check(f"What you took as said to you {since_} ago came from nobody you saw. People have talked here since then, to each other or on the phone, not to you.", t + s_ * 1000, late))[talked]
    assert told_(180, "40 s").startswith("nobody had") and told_(148, "8 s") == "" and told_(180, "90 s") == "" and told_(198, "58 s") == "", (told_(180, "40 s"), told_(148, "8 s"), told_(180, "90 s"))
    since = "People have talked here since then, to each other or on the phone, not to you."
    assert on_tv(f"What you took as said to you 3 min ago came from nobody you saw. {since}", 380)["that others have talked to each other"] == "" and on_tv(f"What you took as said to you 40 s ago came from nobody you saw. {since}", 380)["that others have talked to each other"].startswith("nobody had")
    # Learn's five, 29 December, each beside its right twin.
    five = Bus()
    for n in range(4_000):
        s_ = n / 10
        five.take(json.dumps({"t": "body/joint_states", "at": int(t + s_ * 1000), "b": {"position": [0, 0.02 * max(0, min(n, 3_965) - 3_752), 0, 0, 0]}}).encode())
        if n % 10 == 0:
            for topic, body in (("gate/senses", {"open": True}), ("humans/faces/tracked", {"faces": []})):
                five.take(json.dumps({"t": topic, "at": int(t + s_ * 1000), "b": body}).encode())
    for s_, topic, body in ((280, "call/verdict", {"settled": True, "line": "l-0", "called": {"open": False}, "said_to": "person"}), (370, "speaker/played", {"of": "x"}), (380, "controls/touch", {}), (385, "call/verdict", {"settled": True, "line": "l-1", "called": {"open": True}})):
        five.take(json.dumps({"t": topic, "at": t + s_ * 1000, "b": body}).encode())
    five.settle()
    of5 = lambda page, kind, s_=400: dict(check(page, t + s_ * 1000 - 100, five))[kind]
    assert of5("You have the time to yourself: you are on your own, for 20 s now. In that time you haven't moved.", "that it hasn't moved") == "its joints had turned"
    assert of5("Someone is here with you now. Somebody was 3 min ago too, and you weren't looking for a part of the time between.", "that somebody is here", 370).startswith("no face") and of5("Someone is here with you now. Somebody was 3 min ago too, x", "that somebody is here") == ""
    assert of5("You spoke 30 s ago, and nobody has answered yet: what you heard since wasn't said to you.", "that nobody has answered it") == "somebody had" and of5("You spoke 10 s ago, and nobody has answered yet: x", "that nobody has answered it") == ""
    assert of5("People have talked here since then, to each other or on the phone, not to you.", "that others have talked to each other") == "nobody had, since the last sign of anybody"
    right_ = datetime.datetime.fromtimestamp(t / 1000 + 400, ZONE)
    assert of5(f"It is {right_:%H:%M} on {right_:%A} {right_.day} {right_:%B} {right_.year}.", "the time") == "" and of5(f"It is {right_:%H:%M} on {right_ + datetime.timedelta(days=1):%A}.", "the time") == "another day" == of5(f"It is {right_:%H:%M} on {right_:%A} {right_.day + 7} {right_:%B}", "the time") and of5(f"It is {right_ + datetime.timedelta(minutes=5):%H:%M} on {right_:%A}.", "the time") == "another time"
    # Its arm turns at 230 s, its head at 260 s: "the same way for 1 min" at 280 s is wrong by the arm, "for 30 s" is right though the head turned.
    sitting = Bus()
    for n in range(3000):
        for topic, body in (("gate/senses", {"open": True}), ("body/joint_states", {"position": [0, 0.4 * (n > 2300), 0, 0, 0.4 * (n > 2600)]})):
            sitting.take(json.dumps({"t": topic, "at": t + n * 100, "b": body}).encode())
    sitting.settle()
    so = lambda long: dict(check(f"You have sat the same way for {long}.", t + 280_000, sitting))["for how long it has sat the same way"]
    assert (so("1 min"), so("30 s"), so("3 s")) == ("its arm had turned since", "", None), (so("1 min"), so("30 s"), so("3 s"))
    lifted = "Working in you, but not as it should: body, for {} s: the {} pushed as hard as it may and didn't move; expression, for 2 h: waiting for light setting."
    assert (dict(check(lifted.format(60, "shoulder"), t + 280_000, sitting)), dict(check(lifted.format(30, "shoulder"), t + 280_000, sitting)), dict(check(lifted.format(60, "elbow"), t + 280_000, sitting))) == \
        ({"that its arm couldn't lift it": "that joint had turned since"}, {"that its arm couldn't lift it": ""}, {"that its arm couldn't lift it": ""})
    # Named, it is wrong as soon as that one turned: the roll at 1414 s, the base at 1411 s.
    one = "Working in you, but not as it should: body, for {} s: {} met resistance and stopped pushing, and has not moved since."
    assert of(1418, one.format(10, "head_roll"), "that a joint met resistance") == "the joint it names had turned since" and of(1413, one.format(5, "head_roll"), "that a joint met resistance") == ""
    assert of(1413, one.format(7, "base_yaw"), "that a joint met resistance") == "the joint it names had turned since"
    assert [turned_to_it(face) for face in ({"facing": True}, {"facing": True, "looking": False}, {"facing": False, "looking": True}, {})] == [True, False, True, False]
    pages_ = [(t + 1_413_000, 0, met.format(5)), (t + 1_418_000, 0, met.format(10))]
    assert [(part, long, count, joints) for _, part, long, count, _, joints in told_amiss(pages_, bus, 0)] == [("body", 10, 2, "1, 4, 5"), ("memory", 120, 2, "1, 4, 5")], list(told_amiss(pages_, bus, 0))
    print("\nok")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--from", dest="since", help="left out: from the first page on")
    p.add_argument("--to", help="left out: to the last page")
    p.add_argument("--at", action="append", default=[])
    p.add_argument("--test", action="store_true")
    p.add_argument("bus", nargs="?", type=pathlib.Path)
    p.add_argument("record", nargs="?", type=pathlib.Path)
    p.add_argument("--world", action="store_true", help="read `world/state` too, from --from to --to: which of its facts a wrong 'somebody is with it' stood on")
    p.add_argument("--turns", action="store_true", help="only each turn of a joint, and the act beside it")
    args = p.parse_args()
    if args.test:
        return test()
    bus = Bus()
    given, answered = [], {}
    if args.world:        # the day is the record's, as the clock is
        given, answered = pages(rows([args.record], "day.*.jsonl*"))
        if not (given and args.since and args.to):
            sys.exit("--world wants --from, --to and a record with a page in it")
        noon = datetime.datetime.fromtimestamp(given[-1][0] / 1000, ZONE)
        bus.world = tuple(int(noon.replace(hour=int(told[:2]), minute=int(told[3:]), second=0, microsecond=0).timestamp() * 1000) for told in (args.since, args.to))
    for line in rows([args.bus], "*.jsonl*"):
        bus.take(line)
    bus.settle()
    if args.turns:
        print("| clock | s | degrees within a second | joint | the act within 10 s before it |\n|---|---:|---:|---:|---|")
        turns = list(bus.turned())
        for begun, long, far, joint, act in turns:
            print(f"| {datetime.datetime.fromtimestamp(begun / 1000, ZONE):%H:%M:%S} | {long:.1f} | {far:.0f} | {joint + 1} | {f'{act[2]}, {act[1]}' if act else '**none**'} |")
        print(f"\n{len(turns)} turns, {sum(act is None for *_, act in turns)} beside no act")
        return None
    if not args.world:
        given, answered = pages(rows([args.record], "day.*.jsonl*"))
    if not given:
        sys.exit("no page in the record")
    shifts = sorted(at - answered[name] for at, name in zip(bus.at["thought/step"], bus.what["thought/step"]) if name in answered)
    shift = shifts[len(shifts) // 2] if shifts else 0
    print(f"{len(given)} pages; the clocks laid on each other by {len(shifts)} steps, {shift / 1000:.1f} s apart"
          + (f", nine in ten within {(shifts[len(shifts) * 95 // 100] - shifts[len(shifts) // 20]) / 1000:.1f} s" if shifts else ": taken as the same"))
    day = datetime.datetime.fromtimestamp(given[-1][0] / 1000, ZONE)
    clock = lambda told: int(day.replace(hour=int(told[:2]), minute=int(told[3:]), second=0, microsecond=0).timestamp() * 1000)
    edges = [clock(args.since) if args.since else min(at for at, *_ in given), *sorted(map(clock, args.at)), clock(args.to) if args.to else max(at for at, *_ in given) + 1]
    for since, until in zip(edges, edges[1:]):
        mine = [one for one in given if since <= one[0] < until]
        if mine:
            show(f"{datetime.datetime.fromtimestamp(mine[0][0] / 1000, ZONE):%H:%M} to {datetime.datetime.fromtimestamp(mine[-1][0] / 1000, ZONE):%H:%M}", mine, bus, shift)
    return None


if __name__ == "__main__":
    main()
