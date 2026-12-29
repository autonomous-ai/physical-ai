#!/usr/bin/env python3
"""Which of the lines in named_to_the_end had lip evidence in the recording?

    python3 -B -I without_a_face.py PAI_WORLD --day YYYY-MM-DD [--compare HH:MM HH:MM] FILE...
    python3 -B -I without_a_face.py --test PAI_WORLD

Use the same files, clock and replay as named_to_the_end.py. On 28 Dec check
all six totals against #13080, 8167356555 §3 before reading the breakdown.
No text, IDs, timestamps or images in the report. Only the replay decides
attribution. The replay inputs are pinned to World 5851caedd9. Read the source
once and spool just those topics while finding the same clock anchor. These are *raw* observations, before world filters detections,
joins face IDs, or compares fits. A visible face need not be the speaker.

A read is about the line only if more than half its second overlaps the line
(speaker.rs, Read::tells_of). Include late publications by the time of the
sound. Use the first final interval, never a later re-transcription. Report
settled calls separately so room talk is not mistaken for requests.
A sustained ID appears in at least half the samples in the line. Counts
use passing IDs, not people. As with the original first/last comparison,
a transient name between two empty endpoints does not change the bin.

--compare takes the same hours as Light's where_they_were.py (5651b0d2a7).
Keep the original whole-day replay. For the comparison window alone, take
the first final start, last settled verdict and clock offset within the
window. The rows show whether the replay named the speaker at either end
and whether any face was visible during speech. Columns show whether a
near face was visible within one second of the start, either side.

The last table selects speech by when it began in the same --compare
window (inclusive), using the whole replay clock and last settled verdict.
It keeps lines starting before the window out even if their verdict came
inside it. The denominator for final face coverage is the face row, including
lines outside the replay as unknown. Both means a face at both ends, without
a claim that it was the same person. Use files from one boot only.

For visible lines still unassigned, show the largest overlap with any
recorded lip second, even under another passing ID. This checks the timing
before asking whose lips they were or how well they fit. A missing sound
duration is separate because the end then relies on the replay clock.
"""
import argparse
import base64
import bisect
import collections
import contextlib
import datetime
import gzip
import io
import json
import pathlib
import subprocess
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import named_to_the_end as names  # noqa: E402

world = names.world
# Distinct read::Input::ALL topic_and_type().0 values at 5851caedd9, plus
# the legacy alias accepted by pai_bus::compat and the replay's view ticks.
INPUTS = frozenset("""
account/state act/progress act/request act/turns air/state attention/focus
body/gesture body/hand body/motors body/now body/posture call/open call/verdict
consent/state controls/gesture controls/pet controls/state controls/touch
controls/touch_state ears/classes ears/sudden expression/state eyes/light gate/hold
gate/muted gate/senses hearing/heard hearing/line hearing/turn humans/bodies/tracked
humans/doing humans/doing_more humans/doing_now humans/faces/tracked humans/familiar
humans/gestures humans/posture light/command light/drawn light/show light/sign
light/state memory/forgot memory/forgot_one mind/decision mind/state name/heard
robot/health room/activity room/presence room/stood_up schedule/due schedule/next
setup/meeting setup/zone speaker/played stop/heard talk/state tasks/progress
tasks/sign_in tasks/status update/status voice/line voice/now voice/playout voice/state
lamp/health world/state
""".split())
WANTED = ("humans/bodies/tracked", *(t for t in world.WANTED if t != "humans/bodies"), "call/verdict")
SECOND = 1_000_000
KINDS = (
    "no unique interval", "typed", "no camera sample", "samples without a face",
    "face only in the preceding second", "face, line at most half a second",
    "face, no qualifying read", "read on another ID only",
    "read on a visible ID, none present for half the looks",
    "at least one sustained ID lacks a read", "all sustained IDs have reads",
)


def for_lamp(body):
    return body["called"]["open"] or body.get("kind") in ("stop", "pause")


class Opening:
    """Light's selection from the same input, before replay drops or changes any line."""

    def __init__(self, bounds):
        self.start, self.stop = bounds
        self.ahead = None
        self.lines = {}
        self.addressed = {}
        self.samples = []
        self.near = []

    def observe(self, at, topic, text):
        if not self.start <= at <= self.stop:
            return
        body = json.loads(text) if isinstance(text, str) else text
        if topic == world.ws.WORLD:
            for entry in (body.get("happened") or {}).get("entries") or []:
                if isinstance(entry.get("at_us"), int):
                    offset = at * 1000 - entry["at_us"]
                    self.ahead = offset if self.ahead is None else min(offset, self.ahead)
        elif topic == world.ws.FACES:
            self.samples.append(at)
            if any(face["ymax"] - face["ymin"] >= .10 for face in body.get("faces") or []):
                self.near.append(at)
        elif topic == "hearing/line":
            if body.get("final") and body.get("start_us"):
                self.lines.setdefault(body["line"], body["start_us"])
        elif topic == "call/verdict":
            if body.get("settled"):
                self.addressed[body["line"]] = for_lamp(body)

    def table(self, data, lines):
        self.samples.sort()
        self.near.sort()
        counts = collections.defaultdict(collections.Counter)
        for key, start in self.lines.items():
            if not self.addressed.get(key):
                continue
            began = (start + (self.ahead or 0)) // 1000

            def around(times):
                i = bisect.bisect_left(times, began - 1000)
                return i < len(times) and times[i] <= began + 1000

            column = "near" if around(self.near) else "no near" if around(self.samples) else "no sample"
            if key not in lines.kept:
                row = "outside replay"
            elif not data.addressed.get(key) or (data.intervals.get(key) or (None,))[0] != start:
                row = "different interval or verdict"
            else:
                first, _, last, _ = lines.kept[key]
                attribution = "unnamed" if first is None and last is None else "named"
                row = attribution + ", " + data.during(key)
            counts[row][column] += 1
        return counts


class Evidence:
    def __init__(self):
        self.looks = []
        self.reads = collections.defaultdict(set)
        self.intervals = {}
        self.estimated_end = set()
        self.addressed = {}

    def look(self, at, faces):
        self.looks.append((at, {f["id"] for f in faces}))
        for face in faces:
            lips = (face.get("speaking") or {}).get("lips")
            if lips and "fit" in lips:
                self.reads[lips["end_us"]].add(face["id"])

    def hearing(self, topic, at, body):
        key = body.get("line")
        if topic == "call/verdict" and body.get("settled"):
            self.addressed[key] = for_lamp(body)
        if topic != "hearing/line" or not body.get("final"):
            return
        start = body.get("start_us")
        if start is None:
            return
        duration = (body.get("sound") or {}).get("for_ms")
        if key not in self.intervals and duration is None:
            self.estimated_end.add(key)
        end = at if duration is None else start + 1000 * duration
        first = self.intervals.setdefault(key, (start, end, body.get("opened") == "typed"))
        if first and first[0] != start:
            self.intervals[key] = None  # reused ID

    def index(self):
        self.looks.sort(key=lambda look: look[0])
        self.times = [at for at, _ in self.looks]
        self.ends = sorted(self.reads)

    def during(self, key):
        interval = self.intervals.get(key)
        if not interval or interval[2] or interval[0] > interval[1]:
            return "no spoken interval"
        start, end, _ = interval
        frames = self.looks[bisect.bisect_left(self.times, start):bisect.bisect_right(self.times, end)]
        if not frames:
            return "no sample"
        return "face" if any(ids for _, ids in frames) else "no face"

    def overlap(self, key):
        """Most of any one lip second covered by speech, in the two payloads' own time."""
        if key in self.estimated_end:
            return "no sound duration"
        start, end, _ = self.intervals[key]
        if (end - start) * 2 <= SECOND:
            return "speech at most half a second"
        lo = bisect.bisect_right(self.ends, start)
        hi = bisect.bisect_left(self.ends, end + SECOND)
        best = max((min(t, end) - max(t - SECOND, start) for t in self.ends[lo:hi]), default=0)
        if not best:
            return "no overlap"
        if best * 2 == SECOND:
            return "exactly half"
        return "under half" if best * 2 < SECOND else "over half"

    def kind(self, key):
        interval = self.intervals.get(key)
        if not interval:
            return 0
        start, end, typed = interval
        if typed:
            return 1
        if start > end:
            return 0
        left = bisect.bisect_left(self.times, start)
        looks = self.looks[left:bisect.bisect_right(self.times, end)]
        seen = collections.Counter(face for _, ids in looks for face in ids)
        if not seen:
            before = bisect.bisect_left(self.times, start - SECOND)
            if any(ids for _, ids in self.looks[before:left]):
                return 4
            return 3 if looks else 2
        if (end - start) * 2 <= SECOND:
            return 5
        # Strict at both ends. A read repeated across frames counts only once.
        lo = bisect.bisect_right(self.ends, start + SECOND // 2)
        hi = bisect.bisect_left(self.ends, end + SECOND // 2)
        read = set().union(*(self.reads[t] for t in self.ends[lo:hi]))
        if not read:
            return 6
        if read.isdisjoint(seen):
            return 7
        sustained = {face for face, count in seen.items() if count * 2 >= len(looks)}
        if not sustained:
            return 8
        return 9 if sustained - read else 10


def select(one):
    """Inspect every envelope, including escaped topics. Never decode unrelated payloads."""
    if not isinstance(one, dict):
        raise ValueError
    if "header" in one:
        header = one["header"]
        topic = header["topic"]
        if topic not in INPUTS:
            return None
        if "payload_skipped" in one and topic not in WANTED and topic != world.ws.WORLD:
            return None
        payload = one["payload_b64"]
        raw = base64.b64decode(payload, validate=True)
        body = json.loads(raw) if topic in WANTED or topic == world.ws.WORLD else None
        at = header["at_unix_ms"]
    elif "t" in one:
        topic = one["t"]
        if topic not in INPUTS:
            return None
        body, at, payload = one["b"], one["at"], None
    else:
        return world.message(one)  # metadata or malformed input
    if (topic in WANTED or topic == world.ws.WORLD) and not isinstance(body, dict):
        raise ValueError
    return at, topic, body, payload


def prepare(files, ends, recording, opening):
    """The offset is known only after the last state. Keep one compact copy on disk until then."""
    topics = collections.Counter()
    ahead = None
    data = Evidence()
    with tempfile.TemporaryFile(mode="w+t", encoding="ascii", dir=recording.parent) as spool:
        for path in files:
            for at, topic, body, payload in world.lines(path, select):
                if topic == world.ws.WORLD:
                    for entry in (body.get("happened") or {}).get("entries") or []:
                        if isinstance(entry, dict) and isinstance(entry.get("at_us"), int):
                            offset = at * 1000 - entry["at_us"]
                            ahead = offset if ahead is None else min(offset, ahead)
                if ends[0] is not None and at < ends[0] or ends[1] is not None and at > ends[1]:
                    continue
                if opening is not None:
                    opening.observe(at, topic, body)
                if topic == world.ws.WORLD:
                    body = {"people": [], "quiet_hours": body.get("quiet_hours", False)}
                    payload = None
                elif topic == world.ws.FACES:
                    data.look(at * 1000, body.get("faces") or [])
                if payload is None:
                    payload = base64.b64encode(json.dumps(body, ensure_ascii=False).encode()).decode()
                spool.write(f"{at} {topic} {payload}\n")
        if ahead is None and opening is not None:
            sys.exit("No World clock anchor for the speech window. No count.")
        ahead = ahead or 0
        spool.seek(0)
        with recording.open("w") as out:
            for n, line in enumerate(spool, 1):
                stamp, topic, payload = line.rstrip("\n").split(" ", 2)
                at = int(stamp)
                at_us = at * 1000 - ahead
                if n == 1:
                    out.write(json.dumps({"recording": {"format": 1, "boot": None, "recv_us": at_us, "recv_unix_ms": at}}) + "\n")
                topics[topic] += 1
                if topic in ("hearing/line", "call/verdict"):
                    data.hearing(topic, at_us, json.loads(base64.b64decode(payload)))
                header = {"topic": topic, "kind": "latest", "enc": "json", "source": world.SOURCES.get(topic, "record"),
                          "boot": "0123456789abcdef", "seq": topics[topic], "at_us": at_us, "at_unix_ms": at}
                out.write(json.dumps({"n": n, "recv_us": at_us, "header": header, "payload_b64": payload}) + "\n")
    data.looks = [(at - ahead, ids) for at, ids in data.looks]
    data.index()
    return ahead, data, topics


def report(data, lines):
    totals, _ = lines.told()
    print("Same six rows as named_to_the_end:", *(totals[k] for k in names.KINDS))
    print("| raw evidence | all | unnamed at both ends | of these, for lamp | settled no | unsettled or absent |")
    print("|---|---:|---:|---:|---:|---:|")
    buckets = collections.Counter()
    for key, (first, _, last, _) in lines.kept.items():
        why = data.kind(key)
        buckets[why, "all"] += 1
        if first is None and last is None:
            buckets[why, data.addressed.get(key)] += 1
    columns = []
    for i, kind in enumerate(KINDS):
        counts = [buckets[i, flag] for flag in (True, False, None)]
        columns.append([buckets[i, "all"], sum(counts), *counts])
        print("|", kind, "|", " | ".join(map(str, columns[-1])), "|")
    sums = list(map(sum, zip(*columns)))
    print("| total |", " | ".join(map(str, sums)), "|")
    assert sums[:2] == [sum(totals.values()), totals[names.KINDS[-1]]]
    return columns


def coverage(data, lines, bounds, ahead):
    """Count addressed speech by its start, independently of when World or the gate answered."""
    rows = {label: collections.Counter() for label in ("face", "no face", "no sample")}
    missed = collections.Counter()
    unplaced = 0
    for key, addressed in data.addressed.items():
        if not addressed:
            continue
        interval = data.intervals.get(key)
        if not interval or interval[0] > interval[1]:
            unplaced += 1
            continue
        start, _, typed = interval
        if typed or not bounds[0] * 1000 <= start + ahead <= bounds[1] * 1000:
            continue
        visibility = data.during(key)
        row = rows[visibility]
        if key not in lines.kept:
            row["outside replay"] += 1
            continue
        first, _, last, _ = lines.kept[key]
        if visibility == "face" and last is None:
            missed[data.overlap(key)] += 1
        if first is None:
            row["neither" if last is None else "last only"] += 1
        else:
            row["first only" if last is None else "both"] += 1
    assert sum(missed.values()) == rows["face"]["first only"] + rows["face"]["neither"]
    return rows, unplaced, missed


def compare(data, lines, opening, ahead):
    print("\n| addressed lines in whole-day replay | all | face during speech | no face | no sample | no spoken interval |")
    print("|---|---:|---:|---:|---:|---:|")
    whole = {"unnamed": collections.Counter(), "named at either end": collections.Counter()}
    for key, (first, _, last, _) in lines.kept.items():
        if data.addressed.get(key):
            group = "unnamed" if first is None and last is None else "named at either end"
            whole[group][data.during(key)] += 1
    print_counts(whole, ("face", "no face", "no sample", "no spoken interval"))
    outside = sum(key not in lines.kept and data.addressed.get(key) is True for key in data.intervals)
    print("Addressed final IDs outside the whole-day replay:", outside)
    if opening is not None:
        print("\n| addressed in selected hours, by whole-day speech interval | all | near at start ±1s | no near | no sample |")
        print("|---|---:|---:|---:|---:|")
        print_counts(opening.table(data, lines), ("near", "no near", "no sample"))
        rows, unplaced, missed = coverage(data, lines, (opening.start, opening.stop), ahead)
        print("\n| face visible, unassigned at end | lines |")
        print("|---|---:|")
        for reason, number in sorted(missed.items()):
            print("|", reason, "|", number, "|")
        print("| total |", sum(missed.values()), "|")
        print("\n| during addressed speech starting in window | all | both | last only | first only | neither | outside replay |")
        print("|---|---:|---:|---:|---:|---:|---:|")
        print_counts(rows, ("both", "last only", "first only", "neither", "outside replay"))
        print("Addressed IDs with no unique interval across the replay, excluded from window:", unplaced)


def print_counts(rows, columns):
    total = sum(rows.values(), collections.Counter())
    for label, values in [*rows.items(), ("total", total)]:
        print("|", label, "|", sum(values.values()), "|", " | ".join(str(values[k]) for k in columns), "|")


def count(program, files, ends, bounds=None):
    lines = names.Lines()
    with tempfile.TemporaryDirectory() as folder:
        recording = pathlib.Path(folder) / "rec.jsonl"
        opening = Opening(bounds) if bounds else None
        ahead, data, topics = prepare(files, ends, recording, opening)
        if not all(t in topics for t in (world.ws.FACES, world.ws.WORLD, "hearing/line")):
            sys.exit("Need tracked faces, world states and hearing lines for this count.")
        missing = [t for t in WANTED if t not in topics]
        if missing:
            print("Missing topics:", ", ".join(missing))
        with subprocess.Popen([program, "replay", str(recording)], stdout=subprocess.PIPE,
                              stderr=subprocess.DEVNULL, text=True) as run:
            for text in run.stdout:
                one = json.loads(text)
                lines.moment(one["at_us"], one["replayed"], one["said_by"])
        if run.returncode or not lines.kept:
            sys.exit("Replay failed or gave no heard lines. No count.")
    table = report(data, lines)
    compare(data, lines, opening, ahead)
    return table


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("program")
    parser.add_argument("--day", type=datetime.date.fromisoformat, required=True)
    parser.add_argument("--compare", nargs=2, metavar=("FROM", "TO"), type=datetime.time.fromisoformat)
    parser.add_argument("files", nargs="+")
    args = parser.parse_args()
    ends = [datetime.datetime.combine(args.day, t, world.ws.ZONE).timestamp() * 1000
            for t in (datetime.time(0), datetime.time(23, 59))]
    bounds = [datetime.datetime.combine(args.day, t, world.ws.ZONE).timestamp() * 1000 for t in args.compare or []]
    if bounds and not ends[0] <= bounds[0] < bounds[1] <= ends[1]:
        parser.error("--compare needs two increasing times in the replay day")
    files = sorted(args.files, key=lambda f: next(world.lines(f, select), (0,))[0]) if len(args.files) > 1 else args.files
    count(args.program, files, ends, bounds)


def test_input():
    """A broken look can change a category without changing any of the six totals."""
    topic = world.ws.FACES
    header = {"at_unix_ms": 1, "at_us": 1000, "topic": topic}
    flat = {"t": topic, "at": 1, "b": {"faces": []}}
    native = {"header": header, "payload_b64": base64.b64encode(b'{"faces":[]}').decode()}
    metadata = b'{"recording":{"format":1}}\n{"topic":"test","notice":"late"}\n'
    with tempfile.TemporaryDirectory() as folder:
        path = pathlib.Path(folder) / "input"
        for envelope in (flat, native):
            escaped = json.dumps(envelope).replace("/", r"\/").encode() + b"\n"
            source = metadata + escaped
            for pack in (bytes, gzip.compress):
                path.write_bytes(pack(source))
                row, = world.lines(path)
                assert row[2] == topic and json.loads(row[3]) == flat["b"]
                broken = [pack(source + b'{"t":"humans/fa'), pack(source + b'{"t":"test"}'),
                          pack(source + json.dumps(dict(native, payload_b64="!!!")).encode())]
                if pack is gzip.compress:
                    broken.append(pack(source)[:-4])
                for bad in broken:
                    path.write_bytes(bad)
                    try:
                        list(world.lines(path))
                    except SystemExit as error:
                        assert "No count" in str(error)
                    else:
                        raise AssertionError("a damaged recording was counted")


def test_selection():
    """Selected replay rows match the original writer, including clocks and topic order."""
    def kept(path):
        return [(at, us, topic, json.loads(text)) for at, us, topic, text in world.lines(path) if topic in INPUTS]

    assert len(INPUTS) == 68 and set(WANTED) <= INPUTS
    assert select({"header": {"topic": "unrelated"}, "payload_b64": "not decoded"}) is None
    with tempfile.TemporaryDirectory() as tmp:
        source, full, reduced = (pathlib.Path(tmp) / item for item in ("day", "all", "some"))
        rows = []
        for i, topic in enumerate(["unrelated", *sorted(INPUTS), world.ws.WORLD]):
            body = {"happened": {"entries": [{"at_us": 500 + 1001 * i}]}} if topic == world.ws.WORLD else {}
            rows.append({"at": 1000 + i, "t": topic, "b": body})
        for native in (False, True):
            def encode(r):
                if not native:
                    return r
                return {"header": {"topic": r["t"], "at_unix_ms": r["at"], "at_us": r["at"] * 1000},
                        "payload_b64": base64.b64encode(json.dumps(r["b"]).encode()).decode()}

            source.write_text("".join(json.dumps(encode(row)).replace("/", r"\/") + "\n" for row in rows))
            old, _, _ = world.record([source], (None, None), full)
            new, _, topics = prepare([source], (None, None), reduced, None)
            assert new == old and set(topics) == INPUTS and topics[world.ws.WORLD] == 2
            assert kept(full) == kept(reduced)


def test_windows():
    """Same start, different speech duration or camera evidence. Include the two exact boundaries."""
    origin = 100_000
    opening = Opening((origin, origin + 60_000))
    data, lines = Evidence(), names.Lines()
    cases = [
        ("before", -1000, .2, None),
        ("during", 1000, .2, "f"),
        ("late", 1001, .2, "f"),
        ("far", 100, .05, None),
        ("empty", 100, None, None),
        ("absent", None, None, None),
        ("outside", 200, .2, None),
    ]
    opening.observe(origin, world.ws.WORLD, json.dumps({"happened": {"entries": [{"at_us": SECOND}]}}))
    for i, (key, delta, height, attribution) in enumerate(cases):
        wall = origin + 5000 * (i + 1)
        start = SECOND + 5_000_000 * (i + 1)
        line = dict(line=key, start_us=start, final=True, sound={"for_ms": 2000})
        verdict = dict(line=key, settled=True, called={"open": True})
        for topic, msg in [("hearing/line", line), ("call/verdict", verdict)]:
            opening.observe(wall + 2200, topic, json.dumps(msg))
            data.hearing(topic, start + 2_200_000, msg)
        if delta is not None:
            faces = [] if height is None else [{"id": "f", "ymin": 0, "ymax": height}]
            opening.observe(wall + delta, world.ws.FACES, json.dumps({"faces": faces}))
            data.look(start + delta * 1000, faces)
        if key != "outside":
            lines.moment(start, {}, [(key, attribution)])
    data.index()
    counts = opening.table(data, lines)
    assert counts == {
        "unnamed, no sample": {"near": 1, "no sample": 1},
        "named, face": {"near": 1, "no sample": 1},
        "unnamed, face": {"no near": 1},
        "unnamed, no face": {"no near": 1},
        "outside replay": {"near": 1},
    }, counts


def test_coverage():
    """A late verdict must neither pull earlier speech in nor push an eligible line out."""
    data, lines = Evidence(), names.Lines()
    ahead = 10 * SECOND
    bounds = (11_000, 15_000)
    for i, (first, last) in enumerate((("f", "g"), (None, "g"), ("f", None), (None, None), (None, None))):
        start = (i + 1) * SECOND
        data.intervals[i] = (start, start + 100_000, False)
        data.hearing("call/verdict", 8 * SECOND, dict(line=i, settled=True, called={"open": True}))
        data.look(start, [{"id": "f"}])
        if i < 4:
            lines.moment(start, {}, [(i, first)])
            lines.moment(start + SECOND, {}, [(i, last)])
    for key, start in (("before", SECOND - 1), ("after", 5 * SECOND + 1),
                       ("typed", SECOND), ("empty", 1_500_000), ("gap", 2_500_000)):
        data.intervals[key] = (start, start + 100_000, key == "typed")
        data.addressed[key] = True
    data.look(1_500_000, [])
    data.addressed.update(missing=True, reused=True, room=False)
    data.intervals["reused"] = None
    data.index()
    rows, unplaced, missed = coverage(data, lines, bounds, ahead)
    assert missed == {"speech at most half a second": 2}
    assert unplaced == 2
    assert rows == {
        "face": {"both": 1, "first only": 1, "last only": 1, "neither": 1, "outside replay": 1},
        "no face": {"outside replay": 1},
        "no sample": {"outside replay": 1},
    }, rows


def test(program):
    test_input()
    test_selection()
    test_windows()
    test_coverage()

    def category(duration, faces, read_ids=(), end=SECOND):
        data = Evidence()
        data.intervals["l"] = (SECOND, SECOND + duration, False)
        for i, ids in enumerate(faces):
            data.look(SECOND + i, [{"id": face} for face in ids])
        # The result arrives well after the speech.
        for _ in range(2):
            data.look(4 * SECOND, [{"id": face, "speaking": {"lips": {"end_us": SECOND + end, "fit": 0}}}
                                   for face in read_ids])
        data.index()
        return data.kind("l")

    assert category(SECOND, []) == 2
    assert category(SECOND, [""]) == 3
    assert category(500_000, ["a"], "a") == 5
    assert category(500_001, ["a"], "a") == 10
    assert category(SECOND, ["a"], "b") == 7
    assert category(SECOND, ["a", "b", "c"], "a") == 8
    assert category(SECOND, ["a", "b"], "a") == 9
    assert category(SECOND, ["ab", "b", "b"], "b") == 10
    for end in (499_999, 500_000, 500_001, 1_499_999, 1_500_000, 1_500_001):
        assert category(SECOND, ["a"], "a", end) == (10 if 500_000 < end < 1_500_000 else 6)
    for delta, expected in ((0, "no overlap"), (499_999, "under half"), (500_000, "exactly half"),
                            (500_001, "over half"), (1_500_000, "exactly half"), (2 * SECOND, "no overlap")):
        data = Evidence()
        final = dict(line="q", final=True, start_us=SECOND, sound={"for_ms": 1000})
        data.hearing("hearing/line", 3 * SECOND, final)
        data.hearing("hearing/line", 4 * SECOND, dict(final, sound=None))
        data.hearing("hearing/line", 3 * SECOND, dict(final, line="estimated", sound=None))
        data.look(5 * SECOND, [{"id": "f", "speaking": {"lips": {"end_us": SECOND + delta, "fit": -3}}}])
        data.index()
        assert data.overlap("q") == expected and data.overlap("estimated") == "no sound duration"
    data = Evidence()
    data.hearing("hearing/line", 0, {"line": "t", "start_us": 0, "final": True, "opened": "typed"})
    assert data.kind("t") == 1
    for kind, opened, expected in (("start", True, True), ("start", False, False),
                                    ("pause", False, True), ("stop", False, True)):
        data.hearing("call/verdict", 0, dict(line="l", kind=kind, called={"open": opened}, settled=True))
        assert data.addressed["l"] == expected
    line = {"line": "l", "final": True, "start_us": SECOND}
    data.hearing("hearing/line", 2 * SECOND, line)
    data.hearing("hearing/line", 3 * SECOND, line)
    assert data.intervals["l"][1] == 2 * SECOND
    data.hearing("hearing/line", 4 * SECOND, dict(line, start_us=3 * SECOND))
    assert data.kind("l") == 0

    # Eight lines through the actual replay. A low fit is still a reading.
    origin = 1_800_000_000_000
    rows = []
    for i, case in enumerate(("absent", "empty", "before", "short", "unread", "partial", "poor", "named")):
        start = origin + i * 40_000
        duration = 500 if case == "short" else 1000
        rows.append((start + duration + 100, "call/verdict", {
            "line": "l-" + str(i), "settled": True, "called": {"open": True}, "at_us": (start + duration + 100) * 1000,
            "waited_ms": 100}))
        rows.append((start + duration + 50, "hearing/line", {
            "line": "l-" + str(i), "final": True, "called": {"open": False}, "start_us": start * 1000,
            "opened": "person", "words": "x", "sound": {"for_ms": duration}}))
        for ms in range(-200, 4000, 200):
            faces = []
            if case != "empty" and (case != "before" or ms < 0):
                for n in range(2 if case == "partial" else 1):
                    speaking = {"state": "unknown", "score": 0.0}
                    if not n and ms >= 2000 and case in ("partial", "poor", "named"):
                        speaking["lips"] = {"end_us": (start + 1000) * 1000,
                                            "fit": -3.0 if case == "poor" else 1.0}
                    faces.append({"id": f"f{n}", "xmin": .3, "ymin": .1, "xmax": .5, "ymax": .4,
                                  "confidence": .9, "facing": True, "speaking": speaking})
            if case != "absent":
                rows.append((start + ms, world.ws.FACES, {"faces": faces}))
            rows.append((start + ms + 150, world.ws.WORLD, {
                "people": [], "quiet_hours": False, "happened": {"entries": [{"at_us": (start + ms + 150) * 1000}]}}))
    with tempfile.TemporaryDirectory() as folder:
        bus = pathlib.Path(folder) / "day.jsonl"
        # Wall time leads the lamp clock. A lookup using the wrong clock would omit all eight.
        shift = 1_000_000
        bus.write_text("".join(json.dumps(dict(at=at + shift, t=t, b=b)) + "\n" for at, t, b in sorted(rows)))
        with contextlib.redirect_stdout(io.StringIO()) as output:
            table = count(program, [bus], [None, None], [origin + shift, rows[-1][0] + shift])
        print(output.getvalue(), end="")
        assert "| speech at most half a second | 1 |" in output.getvalue()
        assert "| no overlap | 1 |" in output.getvalue()
        assert "| over half | 2 |" in output.getvalue()
        assert "| face | 5 | 0 | 1 | 0 | 4 | 0 |" in output.getvalue()
        assert "| no face | 2 | 0 | 0 | 0 | 2 | 0 |" in output.getvalue()
        assert "| no sample | 1 | 0 | 0 | 0 | 1 | 0 |" in output.getvalue()
    assert [row[0] for row in table] == [0, 0, 1, 1, 1, 1, 1, 0, 0, 1, 2]
    assert [row[1] for row in table] == [0, 0, 1, 1, 1, 1, 1, 0, 0, 1, 1]
    assert sum(row[2] for row in table) == 7
    print("Evidence checks and eight replay lines passed.")


if __name__ == "__main__":
    if sys.argv[1:2] == ["--test"]:
        test(sys.argv[2])
    else:
        main()
