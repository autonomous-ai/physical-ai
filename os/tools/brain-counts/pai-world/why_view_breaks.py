#!/usr/bin/env python3
"""Why does a face go out of view and come back within 5 s? Each such gap in a lamp's recording, split by what the lamp itself can tell of that moment. Counts only: no name, no word, no id, no picture, no time of day.

    why_view_breaks.py RECORDING        a file of `pai-bus record-all`, packed (.gz) or not
    why_view_breaks.py --test

A *gap* is somebody, nobody, somebody in the eyes' own looks (humans/faces/tracked), a *flash* nobody, somebody, nobody, each 5 s or less. Hold them apart: after a gap somebody is still there, in a flash perhaps nobody ever was, or somebody the eyes mostly can't see.

What is asked of each, and a moment may have more than one:
- *head*: a joint of the lamp was elsewhere by 3 degrees or more, from half a second before the last look with a face to the next look
- *edge*: the face's box lay within 2 % of the picture's side, before or after
- *small*: the face was lower than the eyes' own bar for somebody near (0.1 of the picture)
- *turned*: the head was turned 35 degrees or more to the side, or 30 down, before or after
- *unsure*: the finder was hardly sure of it (under 0.7; it begins at 0.6), before or after
- *elsewhere*: it came back more than its own width away: another face, or the lamp or they moved
- *others*: two faces or more in the look before or after
- *none*: none of these. The light and a hand before the face are in here; no topic tells of them
- *body*: the eyes' body finder saw somebody for sure meanwhile: most likely they never left, though somebody passing counts too

Beside each stands how often a look with a face is followed by a gap, where the mark holds and where it doesn't. Only where the first is clearly more is it a cause; what always holds, as of a face that is small all the time, has nothing beside it to say so by. These two go by the look BEFORE alone: the face that comes back is seen later and was just found again, so a mark of it may be what the gap did and not what made it. So *elsewhere* has none.
"""
import base64, contextlib, gzip, io, json, math, sys  # noqa: E401

FACES, JOINTS, BODIES, LINE = "humans/faces/tracked", "body/joint_states", "humans/bodies/tracked", "hearing/line"
S = 1_000_000
NEAR, BEFORE, FIRST, FEW = 5 * S, S // 2, 60 * S, 20
MOVED, EDGE, SMALL, YAW, PITCH, SURE = math.radians(3), 0.02, 0.1, math.radians(35), math.radians(30), 0.7
MARKS = ("head", "edge", "small", "turned", "unsure", "elsewhere", "others")
broken = []


def whole_lines(lines):
    try:
        yield from lines
    except EOFError:
        broken.append("end")


def words(path):
    """(topic, when, what) of each message on the four topics."""
    with contextlib.nullcontext(sys.stdin) if path == "-" else (gzip.open if path.endswith(".gz") else open)(path, "rt") as lines:
        for line in whole_lines(lines):
            if not any(topic in line for topic in (FACES, JOINTS, BODIES, LINE)):
                continue
            try:
                one = json.loads(line)
                head = one.get("header") or {}
                topic, at = head.get("topic"), head.get("at_us")
                if topic not in (FACES, JOINTS, BODIES, LINE) or not one.get("payload_b64"):
                    continue
                said = json.loads(base64.b64decode(one["payload_b64"]))
                if topic == FACES:
                    what = said["faces"]
                elif topic == JOINTS:
                    what = said["position"]
                elif topic == BODIES:
                    what = any(sure(body["keypoints"]) for body in said["bodies"])
                else:
                    if said.get("final") is not True:
                        continue
                    what = said.get("start_us") or at
            except (ValueError, KeyError, TypeError, IndexError):
                broken.append("line")
                continue
            yield topic, at, what


def sure(points):
    """As pai_msgs::Body::shows_somebody has it."""
    left, right = points[5], points[6]
    return min(left["score"], right["score"]) >= 0.3 and abs(left["x"] - right["x"]) >= 0.15


def nearest(faces):
    return max(faces, key=lambda face: (face["xmax"] - face["xmin"]) * (face["ymax"] - face["ymin"]))


def marks(before, after, joints):
    """Which of MARKS hold between a look with a face and the next one with a face. None: not told."""
    one, other = nearest(before), nearest(after)
    both = (one, other)
    wide = max(one["xmax"] - one["xmin"], other["xmax"] - other["xmin"])
    away = math.hypot(*((one[a] + one[b] - other[a] - other[b]) / 2 for a, b in (("xmin", "xmax"), ("ymin", "ymax"))))
    turns = [abs(face["yaw"]) >= YAW or (face.get("pitch") or 0) >= PITCH for face in both if face.get("yaw") is not None]
    certain = [face["confidence"] < SURE for face in both if face.get("confidence") is not None]
    return {
        "head": any(max(joint) - min(joint) >= MOVED for joint in zip(*joints)) if len(joints) > 1 else None,
        "edge": any(min(face["xmin"], face["ymin"], 1 - face["xmax"], 1 - face["ymax"]) <= EDGE for face in both),
        "small": all(face["ymax"] - face["ymin"] < SMALL for face in both),
        "turned": any(turns) if turns else None,
        "unsure": any(certain) if certain else None,
        "elsewhere": away > wide,
        "others": max(len(before), len(after)) > 1,
    }


class Within:
    """What was said from one moment to another, asked in order of time."""

    def __init__(self, rows):
        self.rows, self.at = sorted(rows, key=lambda row: row[0]), 0

    def __call__(self, a, b):
        while self.at < len(self.rows) and self.rows[self.at][0] < a:
            self.at += 1
        out = []
        for at, what in self.rows[self.at :]:
            if at > b:
                break
            out.append(what)
        self.last = out
        return out


def runs(looks):
    """[somebody, the first look, the last look] one behind the other."""
    out = []
    for look in looks:
        if out and out[-1][0] == bool(look[1]):
            out[-1][2] = look
        else:
            out.append([bool(look[1]), look, look])
    return out


def counts(rows):
    rows = list(rows)
    looks = sorted(((at, what) for topic, at, what in rows if topic == FACES), key=lambda one: one[0])
    if not looks:
        return None
    looks = [look for look in looks if look[0] >= looks[0][0] + FIRST]
    if len(looks) < 2:
        return None
    moved, bodies = ([(at, what) for topic, at, what in rows if topic == its] for its in (JOINTS, BODIES))
    run = runs(looks)
    did = {"took": looks[-1][0] - looks[0][0], "face": sum(bool(what) for _, what in looks), "looks": len(looks), "gaps": [], "flashes": [], "pairs": [], "joints": bool(moved), "bodies": bool(bodies)}
    asked, seen, spans = Within(moved), Within(bodies), []
    for (_, _, last), (_, begin, _), (_, back, _) in zip(run, run[1:], run[2:]):
        if last[1] and back[0] - begin[0] <= NEAR:
            one = marks(last[1], back[1], asked(last[0] - BEFORE, begin[0]))
            one["was"] = marks(last[1], last[1], asked.last)
            one["long"], one["body"] = back[0] - begin[0], any(seen(begin[0], back[0])) if bodies else None
            did["gaps"].append(one)
            spans.append((begin[0], back[0]))
        elif not last[1] and back[0] - begin[0] <= NEAR:
            face = nearest(begin[1])
            did["flashes"].append({"long": back[0] - begin[0], "small": face["ymax"] - face["ymin"] < SMALL, "unsure": None if face.get("confidence") is None else face["confidence"] < SURE})
    asked = Within(moved)
    for one, other in zip(looks, looks[1:]):
        if one[1] and other[1]:
            did["pairs"].append(marks(one[1], one[1], asked(one[0] - BEFORE, other[0])))
    lines = sorted(what for topic, _, what in rows if topic == LINE and what >= looks[0][0])
    did["lines"] = len(lines)
    did["in_gap"] = sum(any(a <= at < b for a, b in spans) for at in lines)
    return did


def after(gaps, pairs, mark, holds):
    """How many of 1,000 looks with a face, where the mark holds or doesn't, were followed by a gap."""
    if mark == "elsewhere":
        return "-"
    lost, kept = (sum(one[mark] is holds for one in those) for those in ([gap["was"] for gap in gaps], pairs))
    return f"{1000 * lost / (lost + kept):.1f} of {lost + kept}" if lost + kept >= 100 else f"too few ({lost + kept})"


def share(all_of, mark):
    told = [one[mark] for one in all_of if one[mark] is not None]
    return f"{sum(told)} of {len(told)}" if told else "not told"


def show(did):
    if did is None:
        print("STOPPED: humans/faces/tracked isn't in it, or for less than a minute")
        return
    gaps, flashes, hours = did["gaps"], did["flashes"], did["took"] / 3600 / S
    print(f"- {hours * 60:.0f} minutes counted, {did['looks']} looks, a face in {100 * did['face'] / did['looks']:.0f} of 100")
    for name, those in (("gaps (somebody, nobody, somebody)", gaps), ("flashes (nobody, somebody, nobody)", flashes)):
        steps = [sum(a < one["long"] <= b for one in those) for a, b in ((-1, S // 2), (S // 2, 2 * S), (2 * S, NEAR))]
        print(f"- {name}: {len(those)}, {len(those) / hours:.0f} an hour; half a second or less {steps[0]}, to 2 s {steps[1]}, to 5 s {steps[2]}")
    if not did["joints"]:
        print("- body/joint_states isn't in this recording: whether the head moved can't be told")
    if not did["bodies"]:
        print("- humans/bodies/tracked isn't in this recording: whether the body stayed can't be told")
    print("| | of the gaps | a gap follows, of 1,000 looks: with it | without it |\n|---|---|---|---|")
    for mark in MARKS:
        print(f"| {mark} | {share(gaps, mark)} | {after(gaps, did['pairs'], mark, True)} | {after(gaps, did['pairs'], mark, False)} |")
    print(f"- none of these: {sum(not any(one[mark] for mark in MARKS) for one in gaps)} of {len(gaps)}")
    alone = {mark: sum(bool(one[mark]) and not any(one[other] for other in MARKS if other != mark) for one in gaps) for mark in MARKS}
    print("- just one of them: " + ", ".join(f"{mark} {n}" for mark, n in alone.items()))
    print(f"- a sure body meanwhile: {share(gaps, 'body')}")
    print(f"- of the flashes: small {share(flashes, 'small')}, unsure {share(flashes, 'unsure')}")
    print(f"- lines said into a gap: {did['in_gap']} of {did['lines']}")
    if broken:
        print(f"- lines left out as they could not be read: {len(broken)}")
    print("TOO FEW gaps to split" if len(gaps) < FEW else "SPLIT")


def test():
    def say(topic, at, what):
        return json.dumps({"header": {"topic": topic, "at_us": round(at * S)}, "payload_b64": base64.b64encode(json.dumps(what).encode()).decode()})

    def face(x=0.4, size=0.2, **more):
        return {"id": "f1", "xmin": x, "ymin": 0.4, "xmax": x + size, "ymax": 0.4 + size, "confidence": 0.9, "yaw": 0.0} | more

    def recording(before=None, after=None, gone=1.0, turn=0.0, body=False, n=25, line=False):
        """n gaps, 14 s apart, each like the last, behind a first minute that isn't counted."""
        out, t = [], 0.0
        while t < 62 + n * 14:
            k = (t - 62) % 14 if t >= 62 else 9
            there = not 5 <= k < 5 + gone
            edge = before if 4.5 <= k < 5 else after if 5 + gone <= k < 5.3 + gone else None
            out.append(say(FACES, t, {"faces": [edge or face()] if there else []}))
            out.append(say(JOINTS, t, {"position": [turn if 5 <= k < 7 else 0.0, 0.0]}))
            if body and not there:
                out.append(say(BODIES, t, {"bodies": [{"keypoints": [{"x": 0.3 + 0.05 * i, "y": 0.5, "score": 0.9} if i != 6 else {"x": 0.9, "y": 0.5, "score": 0.9} for i in range(17)]}]}))
            t = round(t + 0.25, 2)
        if line:
            out.append(say(LINE, 67.5, {"final": True, "start_us": round(67.5 * S), "words": "SECRET"}))
            out.append(say(LINE, 70, {"final": True, "start_us": 70 * S, "words": "SECRET"}))
        return out

    def split(lines):
        broken.clear()
        keep, sys.stdin = sys.stdin, io.StringIO("\n".join(lines))
        try:
            return counts(words("-"))
        finally:
            sys.stdin = keep

    plain = split(recording())
    assert len(plain["gaps"]) == 25 and not any(one[mark] for one in plain["gaps"] for mark in MARKS), plain["gaps"][:1]
    assert not plain["flashes"]
    for mark, how in {
        "head": {"turn": 0.1}, "edge": {"before": face(x=0.0), "after": face(x=0.0)}, "turned": {"before": face(yaw=0.9)}, "unsure": {"after": face(confidence=0.62)},
        "elsewhere": {"after": face(x=0.75)}, "small": {"before": face(size=0.05), "after": face(size=0.05)},
    }.items():
        did = split(recording(**how))
        for one in did["gaps"]:
            assert [its for its in MARKS if one[its]] == [mark], (mark, one)
        assert sum(bool(one[mark]) for one in did["pairs"]) < len(did["pairs"]) / 5, mark
    late = split([*(line for line in recording() if JOINTS not in line), *(say(JOINTS, t / 4, {"position": [0.1 if t / 4 > 62 and 5.5 <= (t / 4 - 62) % 14 < 7 else 0.0]}) for t in range(1650))])
    assert not any(one["head"] for one in late["gaps"]), "a head that moves only once the face is gone is no cause of it"
    # The finder's score holds for a while, and the gaps come whatever it is: then it is no cause, and both rates are alike.
    import random

    chance, held, t, score = random.Random(1), [], 0.0, 0.9
    while t < 40_000:
        score = chance.choice((0.62, 0.9)) if chance.random() < 0.1 else score
        held.append(say(FACES, t, {"faces": [face(confidence=score)]}))
        t += 0.25
        if chance.random() < 0.02:
            held.append(say(FACES, t, {"faces": []}))
            for _ in range(12):  # the score goes on changing while nobody looks
                score = chance.choice((0.62, 0.9)) if chance.random() < 0.1 else score
            t += 3
    did = split(held)
    rate = [float(after(did["gaps"], did["pairs"], "unsure", holds).split()[0]) for holds in (True, False)]
    assert len(did["gaps"]) > 1000 and abs(rate[0] - rate[1]) < 3, rate
    assert all(one["body"] for one in split(recording(body=True))["gaps"]) and not any(one["body"] for one in plain["gaps"] if one["body"])
    assert split(recording(gone=6.0))["gaps"] == [], "six seconds are no gap"
    did = split(recording(gone=1.0, line=True))
    assert (did["lines"], did["in_gap"]) == (2, 1)
    flash = [say(FACES, t / 4, {"faces": [face()] if t % 40 == 0 else []}) for t in range(2000)]
    did = split(flash)
    assert not did["gaps"] and len(did["flashes"]) > 30, "a flash is no gap"
    bare = split([line for line in recording() if JOINTS not in line])
    assert all(one["head"] is None for one in bare["gaps"]), "not told is no no"
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        show(split([*recording(line=True), "{broken " + FACES]))
    assert "SECRET" not in out.getvalue() and "f1" not in out.getvalue() and "could not be read: 1" in out.getvalue()
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) != 2 or sys.argv[1].startswith("--"):
        sys.exit(__doc__)
    else:
        show(counts(words(sys.argv[1])))
