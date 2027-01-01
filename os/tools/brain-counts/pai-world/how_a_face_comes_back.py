#!/usr/bin/env python3
"""A face out of view and back within 5 s: under the same passing number or a new one? And where somebody is told a second visit: was that somebody taken for another and put right, or given their earlier visit back? Counted over a recording of the lamp's bus. Counts only: no name, no number of a face or a visit, no word, no time of day.

    how_a_face_comes_back.py RECORDING [--world WORLD]      a file of "pai-bus record-all", packed (.gz) or not
    pai-world replay RECORDING --whole | how_a_face_comes_back.py RECORDING --world -
    how_a_face_comes_back.py --test

**Gaps** (somebody, nobody, somebody within 5 s), as why_view_breaks.py has them, by what comes back:
- *the same number*: the eyes' face finder had no face in those looks (or none it was sure enough of). How sure it was isn't said on the bus
- *a new number, one empty look*: the eyes tell a new number only from its second look on (since 26 December 2026), so the finder had that face in the empty look too, and was sure enough of it. Nobody was lost but by that rule
- *a new number, more empty looks*: the finder lost it, and the rule made the gap one look longer
- *an earlier number*: one told before, but not in the last look
*Near*: the last face was a tenth of the picture tall or more. Where looks are missing in the recording itself, by the publisher's own count, the gap is left out and counted as such.

**Second visits**, as steady_by_record.py counts them: a visit that begins within a minute of another's end, which isn't in view by then, and has a number of a face in common with it.
- *put right as another*: the face had been told under the earlier visit, and got one of its own while in view. It had been taken for whoever was lost; the eyes' print or a second face said otherwise. *Wavers*: the same face is told under the earlier visit again later
- *back into the earlier*: the face began with a visit of its own and was told under the earlier one later: the same person, known again late
- *neither*
Which of the two was right, the lamp or its second thought, a recording can't say.

**The bar, set on 1 January 2027 before any run over a lamp's recording:** telling a new number at once, where a told face is missing in that very look, is worth building if *a new number, one empty look* is at least one in four of all gaps, in each hour that has 20 gaps or more. Below it, most of the to and fro stays whatever is done there.
"""
import base64, contextlib, gzip, io, itertools, json, sys  # noqa: E401

from why_view_breaks import FACES, FEW, FIRST, LINE, NEAR, S, SMALL, broken, nearest, whole_lines

STATE, MINUTE, PART = "world/state", 60 * S, 4
KINDS = ("the same number", "a new number, one empty look", "a new number, more empty looks", "an earlier number")
VISITS = ("put right as another", "back into the earlier", "neither")


def words(path, topics):
    """(topic, when, its publisher's count, what) of each message on these topics."""
    with contextlib.nullcontext(sys.stdin) if path == "-" else (gzip.open if path.endswith(".gz") else open)(path, "rt") as lines:
        for line in whole_lines(lines):
            if not any(topic in line for topic in topics):
                continue
            try:
                one = json.loads(line)
                head = one.get("header") or {}
                topic = head.get("topic")
                if topic not in topics or not one.get("payload_b64"):
                    continue
                said = json.loads(base64.b64decode(one["payload_b64"]))
                if topic == FACES:
                    what = said["faces"]
                elif topic == STATE:
                    what = None if "people" in (said.get("unknown") or []) else [(one["visit"]["id"], one["ids"][-1], (one.get("face") or {}).get("n")) for one in said.get("people") or [] if one.get("visit") and one.get("ids")]
                else:
                    if said.get("final") is not True:
                        continue
                    what = said.get("start_us") or head["at_us"]
                yield topic, head["at_us"], (head.get("boot"), head.get("seq")), what
            except (ValueError, KeyError, TypeError, IndexError):
                broken.append("line")


def gaps(looks):
    """(kind, near, from, to) of each gap; kind None: looks of it are missing in the recording."""
    out, told, last, empty, whole = [], set(), None, [], True
    for k, (at, count, faces) in enumerate(looks):
        if k and None not in (count[1], looks[k - 1][1][1]) and count[0] == looks[k - 1][1][0] and count[1] != looks[k - 1][1][1] + 1:
            whole = False
        if k and count[0] != looks[k - 1][1][0]:
            told, last = set(), None  # another start of the eyes counts its numbers from one again
        if not faces:
            empty.append(at)
            continue
        ids = {face["id"] for face in faces}
        if last and empty and at - empty[0] <= NEAR:
            if not whole:
                kind = None
            elif ids & {face["id"] for face in last}:
                kind = KINDS[0]
            elif nearest(faces)["id"] in told:
                kind = KINDS[3]
            else:
                kind = KINDS[1 if len(empty) == 1 else 2]
            one = nearest(last)
            out.append((kind, one["ymax"] - one["ymin"] >= SMALL, empty[0], at))
        told |= ids
        last, empty, whole = faces, [], True
    return out


def second_visits(people):
    """(kind, whether it wavers, how long the face had been told otherwise) of each second visit."""
    seen, numbers, begun, had = {}, {}, [], {}
    for k, (at, who) in enumerate(people):
        new = []
        for visit, face, n in who:
            its = had.setdefault(face, [])
            if not its or its[-1][1] != visit:
                its.append((at, visit))
            if visit not in seen and k:
                new.append((visit, face))
            numbers.setdefault(visit, set()).update(() if n is None else (n,))
        here = {visit for visit, _, _ in who}
        for visit, face in new:
            begun.append((at, visit, face, [other for other, when in seen.items() if other not in here and at - when <= MINUTE]))
        for visit in here:
            seen[visit] = at
    out = []
    for at, visit, face, gone in begun:
        before = {other for other in gone if numbers[other] & numbers[visit]}
        if not before:
            continue
        its = had[face]
        at_k = next(k for k, (_, one) in enumerate(its) if one == visit)
        later = [(when, one) for when, one in its[at_k + 1 :]]
        again = next((when for when, one in later if one in before), None)
        if at_k and its[at_k - 1][1] in before:
            out.append((VISITS[0], again is not None, at - its[at_k - 1][0]))
        elif again is not None:
            out.append((VISITS[1], False, again - at))
        else:
            out.append((VISITS[2], False, 0))
    return out


def counts(rows):
    rows = sorted(rows, key=lambda row: row[1])
    looks = [(at, count, what) for topic, at, count, what in rows if topic == FACES]
    if not looks or looks[-1][0] - looks[0][0] <= FIRST:
        return None
    begin = looks[0][0] + FIRST
    looks = [look for look in looks if look[0] >= begin]
    people = [(at, what) for topic, at, _, what in rows if topic == STATE and at >= begin and what is not None]
    lines = [what for topic, _, _, what in rows if topic == LINE and what >= begin]
    found = gaps(looks)
    return {
        "took": looks[-1][0] - looks[0][0],
        "gaps": found,
        "lines": len(lines),
        "in": {kind: sum(any(its == kind and a <= at < b for its, _, a, b in found) for at in lines) for kind in (*KINDS, None)},
        "visits": second_visits(people) if people else None,
    }


def verdict(found):
    told = [kind for kind, *_ in found if kind]
    if len(told) < FEW:
        return "TOO FEW gaps to say"
    return "WORTH IT by the bar" if PART * told.count(KINDS[1]) >= len(told) else "NOT WORTH IT by the bar"


def show(did):
    if did is None:
        print("STOPPED: humans/faces/tracked isn't in it, or for less than a minute")
        return
    found = did["gaps"]
    told = [one for one in found if one[0]]
    print(f"- {did['took'] / 60 / S:.0f} minutes counted, {len(found)} gaps, {len(found) - len(told)} of them left out as looks are missing in the recording")
    print("| what comes back | gaps | near | far | half a second or less | lines said into it |\n|---|---|---|---|---|---|")
    for kind in KINDS:
        its = [one for one in told if one[0] == kind]
        near = sum(one[1] for one in its)
        print(f"| {kind} | {len(its)} | {near} | {len(its) - near} | {sum(b - a <= S // 2 for _, _, a, b in its)} | {did['in'][kind]} |")
    print(f"- lines in all: {did['lines']}; said into a gap left out: {did['in'][None]}")
    if did["visits"] is None:
        print("- world/state isn't in it: nothing of the visits")
    else:
        its = did["visits"]
        print(f"- second visits within a minute for the same number of a face: {len(its)}")
        for kind in VISITS:
            those = sorted(long for one, _, long in its if one == kind)
            more = "" if kind == VISITS[2] or not those else f"; told otherwise before for 2 s or less {sum(long <= 2 * S for long in those)}, to 10 s {sum(2 * S < long <= 10 * S for long in those)}, longer {sum(long > 10 * S for long in those)}"
            print(f"  - {kind}: {len(those)}{more}" + (f"; wavers {sum(wavers for _, wavers, _ in its)}" if kind == VISITS[0] else ""))
    if broken:
        print(f"- lines left out as they could not be read: {len(broken)}")
    print(f"a new number told at once: {verdict(found)}")


def test():
    def say(topic, at, what, seq=None, boot="b"):
        return json.dumps({"header": {"topic": topic, "at_us": round(at * S), "boot": boot, "seq": seq}, "payload_b64": base64.b64encode(json.dumps(what).encode()).decode()})

    def face(name, tall=0.3):
        return {"id": name, "xmin": 0.4, "ymin": 0.3, "xmax": 0.6, "ymax": 0.3 + tall}

    def split(lines):
        broken.clear()
        keep, sys.stdin = sys.stdin, io.StringIO("\n".join(lines))
        try:
            return counts(words("-", (FACES, LINE, STATE)))
        finally:
            sys.stdin = keep

    def looks(empty, names, n=25, tall=0.3, skip=()):
        """n gaps of so many empty looks, 10 s apart, behind a first minute; names(k): who is there after the k-th."""
        out, seq, t, k = [], 0, 0.0, 0
        while k <= n:
            for look in range(250 if k == 0 else 40):
                seq += 1
                there = k == 0 or look >= empty
                if (k, look) not in skip:
                    out.append(say(FACES, t, {"faces": [face(names(k), tall)] if there else []}, seq))
                t += 0.25
            k += 1
        return out

    kinds = lambda did: {kind: sum(one[0] == kind for one in did["gaps"]) for kind in (*KINDS, None)}  # noqa: E731
    only = lambda kind, n=25: {one: n * (one == kind) for one in (*KINDS, None)}  # noqa: E731
    same = split(looks(1, lambda k: "f1"))
    assert kinds(same) == only(KINDS[0]) and verdict(same["gaps"]).startswith("NOT"), kinds(same)
    new = split(looks(1, lambda k: f"f{k}"))
    assert kinds(new) == only(KINDS[1]) and verdict(new["gaps"]).startswith("WORTH") and all(one[1] for one in new["gaps"])
    assert kinds(split(looks(3, lambda k: f"f{k}"))) == only(KINDS[2])
    back = kinds(split(looks(1, lambda k: f"f{k % 2}")))
    assert back[KINDS[3]] == 24 and back[KINDS[1]] == 1, back
    assert not any(one[1] for one in split(looks(1, lambda k: f"f{k}", tall=0.05))["gaps"]), "far"
    assert split(looks(24, lambda k: f"f{k}"))["gaps"] == [], "six seconds are no gap"
    assert verdict(split(looks(1, lambda k: f"f{k}", n=10))["gaps"]).startswith("TOO FEW")
    # The bar: one in four is enough, less isn't.
    for every, said in ((4, "WORTH"), (5, "NOT")):
        names = lambda k, every=every: f"f{k // every}"  # noqa: E731
        assert verdict(split(looks(1, names, n=40))["gaps"]).startswith(said), every
    # An empty look that the recording itself missed: one look more may have been empty.
    missed = split(looks(2, lambda k: f"f{k}", skip={(3, 0)}))
    assert kinds(missed) == only(KINDS[2], 24) | {None: 1}, kinds(missed)
    # Another start of the eyes: its f1 is nobody from before.
    again = [*looks(1, lambda k: "f1", n=1), *(say(FACES, 90 + t / 4, {"faces": [] if t == 9 else [face("f1" if t > 9 else "f2")]}, t + 1, "c") for t in range(30))]
    assert kinds(split(again)) == only(KINDS[0], 1) | {KINDS[1]: 1}, kinds(split(again))
    # Lines said into each kind.
    did = split([*looks(1, lambda k: f"f{k}"), say(LINE, 62.6, {"final": True, "start_us": round(62.6 * S), "words": "SECRET"}), say(LINE, 65, {"final": True, "start_us": 65 * S}), say(LINE, 62.6, {"final": False})])
    assert (did["lines"], did["in"][KINDS[1]], did["in"][KINDS[0]]) == (2, 1, 0), did["in"]

    # The visits, as the real pai-world tells them: f2 taken for f1, then told as itself.
    def visits(*spans):
        """(from, to, visit, face, number) in view."""
        out = looks(1, lambda k: "f1", n=10)
        for t in range(61 * 4, 150 * 4):
            who = [{"visit": {"id": visit}, "ids": ["old", name], "face": {"n": n}} for a, b, visit, name, n in spans if a <= t / 4 < b]
            out.append(say(STATE, t / 4 + 0.01, {"people": who}))
        return split(out)["visits"]

    first = (61, 80, "visit-1", "f1", 1)
    assert visits(first, (83, 85, "visit-1", "f2", 2), (85, 120, "visit-2", "f2", 2)) == [(VISITS[0], False, 2 * S)]
    assert visits(first, (83, 85, "visit-1", "f2", 2), (85, 90, "visit-2", "f2", 2), (90, 120, "visit-1", "f2", 2)) == [(VISITS[0], True, 2 * S)]
    assert visits(first, (83, 88, "visit-2", "f2", 2), (88, 120, "visit-1", "f2", 2)) == [(VISITS[1], False, 5 * S)]
    assert visits(first, (83, 120, "visit-2", "f2", 1)) == [(VISITS[2], False, 0)]
    assert visits(first, (83, 120, "visit-2", "f2", 2)) == [], "another face is no second visit"
    assert visits((61, 70, "visit-1", "f1", 1), (135, 150, "visit-2", "f2", 1)) == [], "more than a minute"
    assert visits((61, 120, "visit-1", "f1", 1), (83, 120, "visit-2", "f2", 1)) == [], "both in view"
    assert split(looks(1, lambda k: "f1"))["visits"] is None
    unknown = [say(STATE, 90, {"people": [{"visit": {"id": "visit-9"}, "ids": ["f9"]}], "unknown": ["people"]})]
    assert split([*looks(1, lambda k: "f1"), *unknown])["visits"] is None, "what isn't known is no visit"
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        show(split([*looks(1, lambda k: f"f777{k}"), say(LINE, 65, {"final": True, "words": "SECRET"}), say(STATE, 70, {"people": [{"visit": {"id": "visit-777"}, "ids": ["f777"], "face": {"n": 777}}]}), "{broken " + FACES]))
    assert "777" not in out.getvalue() and "SECRET" not in out.getvalue() and "could not be read: 1" in out.getvalue(), out.getvalue()
    print("ok")


def main():
    args = sys.argv[1:]
    if args == ["--test"]:
        return test()
    if len(args) not in (1, 3) or args[0].startswith("--") or (len(args) == 3 and args[1] != "--world"):
        sys.exit(__doc__)
    world = args[2] if len(args) == 3 else None
    own = (FACES, LINE) if world else (FACES, LINE, STATE)
    show(counts(itertools.chain(words(args[0], own), words(world, (STATE,)) if world else ())))


if __name__ == "__main__":
    main()
