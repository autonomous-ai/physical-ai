#!/usr/bin/env python3
"""Somebody looks or smiles at the lamp, and no thought comes in time: 10 of 12 by two readers (the PM, 31 December). The question that finds it is `face.rs`, asked only of somebody near, at once as the eyes say they have turned to it, else once in 10 s.
At which of these is each moment lost? From the lamp's own record and `world/state`; no model is asked, and no word of an answer is printed.

    where_a_smile_is_lost.py RECORD --day 2026-12-31 --moments FILE --bus FILE... [--within 10]
    where_a_smile_is_lost.py --test

FILE of the moments: a line each, `HH:MM:SS` and whatever the reader wrote behind it, which isn't read. **The first of these that didn't come within so many seconds** (and 2 s before, as a reader's second is rough):

1. a face: `people[]` had somebody
2. near: one of them was `near`, a face of 14 of 100 of the picture's height; whoever is further off is asked of by nobody
3. asked: a picture of that time was asked of (`-face`)
4. seen: an answer to one of these said smiles, laughs or looks at you
5. thought: a whole thought was asked behind that answer

Beside it, whether the eyes had them turned to it for a second (`people[].turned`): that asks at once, and isn't needed.

**What it's for, written before any run (Quiet 2, 31 December, 12:55):** the row where most are lost says whose piece it is: 1 and 2 the eyes' and the distance's, 3 the pace of the question, 4 the question itself, 5 the thinking's. *A record from before 30 December, 11:00, has no such question: then all that are near are lost at 3, and it says NO RESULT.* Under ten moments: told, and no verdict."""
import collections, json, pathlib, re, sys, tempfile  # noqa: E401

import what_it_sees as sees
from what_it_sees import with_me

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "restless"))
import real_talk  # noqa: E402

STEPS = ("a face", "near", "asked", "seen", "thought")
LOST = {"a face": "no face at all by the eyes", "near": "a face, but nobody near", "asked": "near, but no picture of it was asked of", "seen": "asked, and the answer had no smile and no look at it", "thought": "seen, and no thought behind it"}
# `world/state` is said each second and holds for three: behind a longer gap nothing goes on.
BEFORE_MS, TURNED_MS, HOLDS_MS, FEW = 2_000, 1_000, 3_000, 10
# As `face.rs` goes by it: a word of the question at the beginning of a part.
SEEN = re.compile(r"(?i)(?:^|[,\n:])[\s\"*]*(?:smiles|laughs|looks at you)\b")


def questions(folder):
    """([[when its picture was taken, when it was answered, whether that says so]] of each face asked of, [when a thought was asked])"""
    asked, thoughts = {}, []
    for row in with_me.rows(folder):
        facts, words = row.get("facts") or {}, row.get("words") or {}
        if str(row.get("id")).endswith("-face"):
            if row.get("what") == "asked":
                asked[row["id"]] = [row["at_ms"], None, False]
            elif row.get("what") == "answered" and row["id"] in asked:
                asked[row["id"]][1:] = row["at_ms"], bool(SEEN.search(words.get("text") or ""))
        elif row.get("by") == "stream" and row.get("what") == "asked" and facts.get("round") == 1:
            thoughts.append(row["at_ms"])
    return sorted(asked.values()), sorted(thoughts)


def people(files):
    """[(when, somebody has a face, somebody is near, somebody is turned to it)]"""
    real_talk.WANTED = ("world/state",)
    out = []
    for name in files:
        for at, _, body in real_talk.rows(name):
            body = body.get("world") if isinstance(body.get("world"), dict) else body
            there = [one for one in body.get("people") or () if isinstance(one, dict)]
            out.append((at, bool(there), any(one.get("near") is True for one in there), any(one.get("turned") == "to" for one in there)))
    return sorted(out)


def turned_for_a_second(states, since, until):
    began = last = None
    for at, _, _, to in states:
        if not to or last is not None and at - last > HOLDS_MS:
            began = None
        last = at
        if not to:
            continue
        if began is None:
            began = at
        if since <= at <= until and at - began >= TURNED_MS:
            return True
    return False


def each(moments, asked, thoughts, states, within_ms):
    """[(the first step that didn't come or None, whether the eyes had them turned)]; a moment without a state of the world is None."""
    out = []
    for at in moments:
        since, until = at - BEFORE_MS, at + within_ms
        now = [state for state in states if since <= state[0] <= until]
        if not now:
            out.append(None)
            continue
        its = [one for one in asked if since <= one[0] <= until]
        seen = [one[1] for one in its if one[2] and one[1] <= until]
        came = {"a face": any(state[1] for state in now), "near": any(state[2] for state in now), "asked": bool(its), "seen": bool(seen), "thought": any(min(seen) <= thought <= until for thought in thoughts) if seen else False}
        out.append((next((step for step in STEPS if not came[step]), None), turned_for_a_second(states, since, until)))
    return out


def tell(found, asked):
    known = [one for one in found if one]
    print(f"{len(found)} moments, {len(found) - len(known)} of them with no state of the world there\n\n| lost at | moments | of these the eyes had them turned to it for a second |\n|---|---:|---:|")
    by, turned = collections.Counter(step for step, _ in known), collections.Counter(step for step, to in known if to)
    for step in STEPS:
        print(f"| {LOST[step]} | {by[step]} | {turned[step]} |")
    print(f"| **none: a thought in time** | {by[None]} | {turned[None]} |")
    if not asked:
        said = "NO RESULT: not one question of a face in this record"
    elif len(known) < FEW:
        said = "no verdict, too few"
    elif by[None] == len(known):
        said = "none is lost"
    else:
        most = max(STEPS, key=lambda step: by[step])
        said = f"most are lost at \"{most}\""
    print(f"\n**{said}**")
    return said


def test():
    day = 1_767_000_000_000
    rows, states = [], []

    def face(second, says, took=1):
        name = f"r-{second}-face"
        rows.extend([{"by": "stream", "id": name, "what": "asked", "at_ms": day + second * 1_000, "facts": {"cause": "face", "round": 1}}, {"by": "stream", "id": name, "what": "answered", "at_ms": day + (second + took) * 1_000, "facts": {"ended": "whole"}, "words": {"text": says}}])
    world = lambda second, near, to: states.append({"t": "world/state", "at": day + int(second * 1_000), "b": {"people": [] if near is None else [{"near": near, "turned": to}]}})  # noqa: E731
    thought = lambda second: rows.append({"by": "stream", "id": f"r-{second}", "what": "asked", "at_ms": day + second * 1_000, "facts": {"cause": "clock", "round": 1}})  # noqa: E731
    for at in range(100, 801, 100):
        for half in range(-2, 20):
            world(at + half / 2, {100: None, 200: False}.get(at, True), "to" if at in (200, 600) else "away" if half % 2 else "to")
    face(400, "looks at the screen"), face(401, "tired, looks at the desk")
    face(500, "them: \"smiles at you\" (at the left)"), thought(499), thought(520)
    face(600, "calm, looks at you"), thought(602)
    face(700, "smiles", took=30), thought(731)
    moments = [day + at * 1_000 for at in (100, 200, 300, 400, 500, 600, 700, 9_000)]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        file = pathlib.Path(folder, "bus.jsonl")
        file.write_text("\n".join(map(json.dumps, states)))
        asked, thoughts = questions(folder)
        assert len(thoughts) == 4, "a question of a face is no thought"
        found = each(moments, asked, thoughts, people([str(file)]), 10_000)
    assert found == [("a face", False), ("near", True), ("asked", False), ("seen", False), ("thought", False), (None, True), ("seen", False), None], found
    assert tell(found, asked) == "no verdict, too few" and tell(found * 2, asked) == 'most are lost at "seen"' and tell(found, []).startswith("NO RESULT") and tell([(None, True)] * 12, asked) == "none is lost"
    assert [bool(SEEN.search(text)) for text in ("smiles at you", 'them: "laughs"', "tired, looks at you", "looks at the screen", "no one smiles", "looks at your cup")] == [True, True, True, False, False, False]
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if any(name not in sys.argv for name in ("--day", "--moments", "--bus")) or sys.argv[1].startswith("-"):
        raise SystemExit(__doc__)
    after = lambda name: sys.argv[sys.argv.index(name) + 1]  # noqa: E731
    lines = pathlib.Path(after("--moments")).read_text(encoding="utf-8").splitlines()
    moments = [sees.moment_of(f"{after('--day')} {found[0]}") for found in (re.match(r"\d\d:\d\d:\d\d", line.strip()) for line in lines) if found]
    if not moments:
        raise SystemExit("NO RESULT: no line of --moments begins with HH:MM:SS")
    files = sys.argv[sys.argv.index("--bus") + 1:]
    files = files[:next((n for n, one in enumerate(files) if one.startswith("--")), len(files))]
    asked, thoughts = questions(sys.argv[1])
    within = float(after("--within")) if "--within" in sys.argv else 10
    tell(each(moments, asked, thoughts, people(files), within * 1_000), asked)


if __name__ == "__main__":
    main()
