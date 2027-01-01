#!/usr/bin/env python3
"""Somebody without a name whose face the eyes lose and find again has a new number, and then the lamp lets its older picture go, as it may be somebody else (the promise to customers; Reviewer 6, 8282976397 on #13392).
How often was their body there all the while, which `pai-world` knows already (contract 0.541, `same_body.rs`)? And is that ever wrong? From a recording of the bus; no model, no picture, no name and no word is printed.

    python3 -B same_one.py BUS...        recordings of `humans/faces/tracked`, `humans/bodies/tracked`, `body/now`, `body/posture`, `world/state` (`pai-bus record`, or {"t", "at", "b"} a line; .gz too)
    python3 -B same_one.py --test

**A picture goes** where a number that was in view has left and another has come (`Who::gave_way_to`): the face's number, or the person's name where the eyes know it. It's counted once for each such change.
**Same body:** the new face lies on the very body that the old one was last seen on, found in every look between, with no gap over 1 s and no jump of its middle out of its own shoulders; after a move of the lamp's own
head only where it was before, with the head pointing where it did. Two who were ever in one look are two.
**Right or wrong** is known where the eyes know both by name at some time: one name, or two. Without names the eyes' own later word stands beside it: plainly another (`unlike`), or here before (`again`). `unlike`
on one body is often a head turned aside, so it's a hint to look at and no proof. *The bar: no two names on one body.*

**Three ways, as the body alone isn't enough** (Stage's test, 8283144510: who steps in close before them or sits down on their chair within a second goes on as them): the body alone · the body, and the eyes haven't said
"plainly another" of the two · the body, and the eyes' print says "here before" of just those two, so that two facts agree. How long behind the change that word came is told: a picture can't wait for ever."""
import base64
import collections
import gzip
import json
import pathlib
import sys
import tempfile

LASTS_US, AIM_STEP, SURE, APART, NOW_US = 1_000_000, 0.05, 0.30, 0.15, 3_000_000
TOPICS = ("humans/faces/tracked", "humans/bodies/tracked", "body/now", "body/posture", "world/state")


def rows(path):
    """(microseconds, topic, what it says) of a recording"""
    with (gzip.open if str(path).endswith(".gz") else open)(path, "rt", encoding="utf-8") as file:
        for line in file:
            if not any(topic in line[:600] for topic in TOPICS):
                continue
            try:
                one = json.loads(line)
            except ValueError:
                continue
            head = one.get("header") or {}
            topic = head.get("topic") or one.get("t")
            if topic not in TOPICS:
                continue
            at = head.get("at_us") or (head.get("at_unix_ms") or one.get("at") or 0) * 1000
            body = one.get("b") if "payload_b64" not in one else base64.b64decode(one["payload_b64"]).decode()
            yield at, topic, json.loads(body) if isinstance(body, str) else body


def stands(body):
    """((left, right) of the shoulders, the middle of the head)"""
    points = body.get("keypoints") or []
    if len(points) < 7:
        return None
    head, (left, right) = points[:5], points[5:7]
    sure = sum(point["score"] for point in head)
    if sure <= 0:
        return None
    return (min(left["x"], right["x"]), max(left["x"], right["x"])), tuple(sum(point[of] * point["score"] for point in head) / sure for of in "xy")


def shows(body):
    """`Body::shows_somebody`: both shoulders, and far enough apart"""
    points = body.get("keypoints") or []
    return len(points) >= 7 and min(points[5]["score"], points[6]["score"]) >= SURE and abs(points[5]["x"] - points[6]["x"]) >= APART


def is_where(one, other):
    between = lambda a, b: b[0][0] <= (a[0][0] + a[0][1]) / 2 <= b[0][1]  # noqa: E731
    return between(one, other) and between(other, one)


class SameBody:
    """`same_body.rs`, line for line: `now` is [since, last seen, where it stands, where the lamp's head pointed]"""

    def __init__(self):
        self.now = None

    def looked(self, at, moved):
        if self.now and at - max(self.now[1], min(moved, at)) > LASTS_US:
            self.now = None

    def seen(self, body, at, moved, aim):
        self.looked(at, moved)
        where = stands(body)
        if where is None:
            return
        if self.now:
            still = moved <= self.now[1]
            if not still:
                if aim is None:
                    return
                still = self.now[3] is not None and all(abs(was - now) <= AIM_STEP for was, now in zip(self.now[3], aim))
            if still and is_where(where, self.now[2]):
                self.now = [self.now[0], at, where, aim or self.now[3]]
                return
        self.now = [at, at, where, aim]

    def of(self, face):
        if self.now and face["xmin"] <= self.now[2][1][0] <= face["xmax"] and face["ymin"] <= self.now[2][1][1] <= face["ymax"]:
            return self.now[0]


def read(messages):
    """Each change by which a picture goes: {"same body", "names", "unlike", "again", "gap_s", "many"}"""
    body, moved_at, moves, said, aim = SameBody(), 0, False, 0, None
    on, number, names, last, first, looks = {}, {}, collections.defaultdict(collections.Counter), {}, {}, {}
    unlike, again, together, had, changes = {}, {}, set(), {}, []
    for at, topic, says in messages:
        # How the lamp's own head is (`signals.rs`, `moved_us`): while it moves, now; else as it was told to be still.
        moved = at if moves and at - said <= NOW_US else moved_at
        if topic == "body/now":
            was, moves, said = moves, bool(says.get("ask") or says.get("reflex") or says.get("other")), at
            if moves or was:
                moved_at, aim = at, None
        elif topic == "body/posture":
            aim = None if says.get("moving") or not says.get("aim") else (says["aim"]["yaw_rad"], says["aim"]["pitch_rad"])
        elif topic == "humans/bodies/tracked":
            sure = [one for one in says.get("bodies") or [] if shows(one)]
            if sure:
                body.seen(max(sure, key=lambda one: one.get("score", 0)), at, moved, aim)
        elif topic == "humans/faces/tracked":
            body.looked(at, moved)
            ids = [face["id"] for face in says.get("faces") or []]
            together.update((a, b) for a in ids for b in ids if a != b)
            for face in says.get("faces") or []:
                on[face["id"]] = body.of(face) or on.get(face["id"])
                last[face["id"]] = at
                first.setdefault(face["id"], at)
            # Each word of the eyes with when it was first said.
            for new, others in (says.get("unlike") or {}).items():
                for other in others:
                    unlike.setdefault((new, other), at)
            for new, other in (says.get("again") or {}).items():
                again.setdefault((new, other), at)
        else:
            now = {}
            for one in says.get("people") or []:
                n = (one.get("face") or {}).get("n")
                if n is None:
                    continue
                now[n] = one.get("person")
                number[n] = list((one.get("face") or {}).get("ids") or [])
                if one.get("person"):
                    names[n][one["person"]] += 1
            # Nobody in view is no change: the pictures stay, and whoever comes then is held against who was there.
            if not now:
                continue
            same = lambda a, b: a[0] == b[0] or a[1] is not None and a[1] == b[1]  # noqa: E731
            gone = [one for one in had.items() if not any(same(one, other) for other in now.items())]
            come = [one for one in now.items() if not any(same(one, other) for other in had.items())]
            if gone and come:
                changes.append({"at": at, "gone": [n for n, _ in gone], "come": [n for n, _ in come], "many": max(len(had), len(now))})
            had = now
    out = []
    for change in changes:
        pairs = []
        for new in change["come"]:
            for old in change["gone"]:
                ours, theirs = number.get(new) or [], number.get(old) or []
                two = any((a, b) in together for a in ours for b in theirs)
                runs = [(a, b) for a in ours for b in theirs if on.get(a) and on.get(a) == on.get(b) and last[b] < first[a]]
                one_body = bool(runs) and not two
                who = [names[n].most_common(1)[0][0] if names[n] else None for n in (new, old)]
                pairs.append({"same body": one_body, "names": None if None in who else "one" if who[0] == who[1] else "two", "unlike": min((unlike[a, b] for a in ours for b in theirs if (a, b) in unlike), default=None),
                              "again": min((again[a, b] for a in ours for b in theirs if (a, b) in again), default=None), "gap_s": round(min((first[a] - last[b]) / 1e6 for a, b in runs), 1) if runs else None})
        # The picture could stay only if each who has left is there again, by that way.
        stays = {way: all(any(holds(pair) for pair in pairs[k::len(change["gone"])]) for k in range(len(change["gone"]))) for way, holds in WAYS.items()}
        out.append({**change, "pairs": pairs, "stays": stays})
    return out


WAYS = {"the body": lambda pair: pair["same body"], "the body, not plainly another": lambda pair: pair["same body"] and pair["unlike"] is None,
        "the body, and here before by the print": lambda pair: pair["same body"] and pair["unlike"] is None and pair["again"] is not None}


def show(path):
    found = read(rows(path))
    alone = [one for one in found if one["many"] == 1]
    print(f"{pathlib.Path(path).name}: a picture goes {len(found)} times, {len(alone)} of them with one person in view")
    for way, holds in WAYS.items():
        its = [(one, pair) for one in found for pair in one["pairs"] if holds(pair)]
        count = collections.Counter(pair["names"] for _, pair in its)
        print(f"  {way:40} it could stay {sum(one['stays'][way] for one in found)} of {len(found)}, one in view {sum(one['stays'][way] for one in alone)} of {len(alone)} | pairs {len(its)}: one name {count['one']}, "
              f"**TWO names {count['two']}**, not both known {count[None]}")
        late = sorted((pair["again"] - one["at"]) / 1e6 for one, pair in its if pair["again"] is not None)
        if late:
            print(f"  {'':40} the print's word came, s behind the change: middle {late[len(late) // 2]:.1f}, longest {late[-1]:.1f}")
    for one in found:
        for pair in one["pairs"]:
            if pair["same body"] and (pair["names"] == "two" or pair["unlike"] is not None):
                print(f"  to look at: {one['at'] / 1e6:.1f} s, {'TWO names' if pair['names'] == 'two' else 'plainly another by the print'}, {one['many']} in view, the face away {pair['gap_s']} s")
    return found


def test():
    def face(name, x):
        return {"id": name, "xmin": x - .05, "xmax": x + .05, "ymin": .2, "ymax": .4}

    def a_body(x):
        return {"bodies": [{"score": .8, "keypoints": [{"x": x, "y": .3, "score": .9}] * 5 + [{"x": x - .1, "y": .5, "score": .9}, {"x": x + .1, "y": .5, "score": .9}]}]}

    def world(n, name, person=None):
        return {"people": [{"face": {"n": n, "ids": [name]}, "person": person}]}

    def film(away, person=(None, None), jump=.5, hole=False, more=(), swings=False):
        """f1 sits there till 5 s, the face is away for `away` s, f2 comes; the body at .5 all the while, and at `jump` from 5 s on"""
        out = [(0, "body/posture", {"moving": False, "aim": {"yaw_rad": 0, "pitch_rad": 0}})]
        for tenth in range(0, int((5 + away + 3) * 5)):
            at, s = tenth * 200_000 + 1, tenth / 5
            here = s < 5 or s >= 5 + away
            name, n, who, x = ("f1", 1, person[0], .5) if s < 5 else ("f2", 2, person[1], jump)
            if swings and 5 <= s < 5.6:
                out.append((at, "body/now", {"ask": "look", "reflex": None, "other": False}))
            if swings and 5.6 <= s < 5.8:
                out += [(at, "body/now", {"ask": None, "reflex": None, "other": False}), (at, "body/posture", {"moving": False, "aim": {"yaw_rad": swings, "pitch_rad": 0}})]
            if not (hole and 5 <= s < 5 + away):
                out.append((at, "humans/bodies/tracked", a_body(x)))
            out.append((at + 1, "humans/faces/tracked", {"faces": [face(name, x)] if here else [], **(dict(more) if s >= 5 + away else {})}))
            out.append((at + 2, "world/state", world(n, name, who) if here else {"people": []}))
        return read(out)

    one = film(3)
    assert len(one) == 1 and one[0]["stays"]["the body"] and one[0]["pairs"][0]["names"] is None and one[0]["pairs"][0]["gap_s"] >= 2.8, one
    # The body gone for longer than a second, or found beside where it was: nobody can say.
    assert not film(3, hole=True)[0]["stays"]["the body"] and film(.8, hole=True)[0]["stays"]["the body"] and not film(3, jump=.75)[0]["stays"]["the body"]
    # The lamp's own head looked round: the same only if it points where it did.
    assert film(3, swings=.01)[0]["stays"]["the body"] and not film(3, swings=.4)[0]["stays"]["the body"]
    # By name: one person loses no picture at all; two are told as what they are.
    assert film(3, ("ana", "ana")) == []
    two = film(3, ("ana", "ben"))
    assert two[0]["stays"]["the body"] and two[0]["pairs"][0]["names"] == "two", two
    # Who steps in close before them: the body goes on, and the eyes' word is what parts the two; where they say nothing, only the third way holds back.
    ways = lambda found: list(found[0]["stays"].values())  # noqa: E731
    assert ways(film(3)) == [True, True, False] and ways(film(3, more={"unlike": {"f2": ["f1"]}}.items())) == [True, False, False] and ways(film(3, more={"again": {"f2": "f1"}}.items())) == [True, True, True]
    # Both forms of a recording are read, packed too.
    with tempfile.TemporaryDirectory() as folder:
        says = json.dumps({"moving": True})
        whole = json.dumps({"header": {"topic": "body/posture", "at_us": 7}, "payload_b64": base64.b64encode(says.encode()).decode()})
        short = json.dumps({"t": "body/posture", "at": 2, "b": says})
        for name, opens in (("a.jsonl", open), ("b.jsonl.gz", gzip.open)):
            with opens(pathlib.Path(folder) / name, "wt", encoding="utf-8") as file:
                file.write(whole + "\n" + short + "\n{broken\n")
            assert list(rows(pathlib.Path(folder) / name)) == [(7, "body/posture", {"moving": True}), (2000, "body/posture", {"moving": True})]
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        for path in sys.argv[1:] or sys.exit(__doc__):
            show(path)
