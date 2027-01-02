#!/usr/bin/env python3
"""Row 5 of Wednesday's page (8278302899 on #13392): with nobody there, does the lamp speak or dance? One case is a no.

    python3 -B -I spoke_to_nobody.py BUS... --from "YYYY-MM-DD HH:MM" --to "YYYY-MM-DD HH:MM" [--empty]
    python3 -B -I spoke_to_nobody.py --test
    topics: world/state act/request act/progress mind/decision thought/step; BUS as for nobody.py

No model, no word of anybody: counts, times of day, and our own names of acts. `--empty`: a picture before and one behind show that nobody was in the room.

**With nobody there** is the lamp's own `here.someone` false as it began, or `here.seen_empty`: a line taken for the lamp says by itself that somebody is here, though the eyes see nobody (`Unseen::heard` in `pai-world`), so that a noise answered in an empty room had not been counted at all, 0 for 3 (Reviewer 1, 8296812443). With `--empty` it's all it says or dances, whatever it believes. Its own word isn't enough (Reviewer 1, 8296649611 on #13470): in 46 minutes "alone" it had spoken three times, each behind a call. So each is laid to what it came from:
- **of its own:** a remark or a dance that a thought or a skill by itself had wished. *This is the row.*
- **to a call:** a line that it took for itself. Somebody may have called from the door, or it heard its name in a noise. In a room known to be empty that's the row as well: it spoke to nobody
- **due:** a timer, a reminder, work that had ended. Somebody had asked for it; told and not judged
- **not known:** its cause is in no message of the record, or the world says nothing at that moment. Counted for the row, so that a hole never looks like a yes
Said in one go is once, also in several sentences. A dance is an act whose name has dance, groove or music in it.

**Bars, set on 2 January, 09:22, before any run:** none of its own, and none not known; with `--empty` none to a call either. **With nobody there for under `LEAST_H` hours in all, in a record without holes: no verdict.** One night is some eight; what comes once a week no night shows."""
import argparse, collections, datetime, gzip, json, os, re, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import nobody  # noqa: E402

WORLD, ASK, PROGRESS, DECISION, STEP = "world/state", "act/request", "act/progress", "mind/decision", "thought/step"
nobody.WANTED = (WORLD, ASK, PROGRESS, DECISION, STEP)
LEAST_H, DANCE = 5, re.compile(r"danc|groov|boogie|music", re.I)
OWN, CALL, DUE, UNKNOWN = "of its own", "to a call", "due", "not known"


def asked_by_a_thought(name):
    """The step of an act's id: `<step>-<n>`, maybe `-fits-<n>` and `-again-<n>`."""
    return re.sub(r"(-fits)?-\d+$", "", re.sub(r"-again-\d+$", "", name or ""))


def slim(topic, body):
    """Of the world and of a thought only what is read here: a night of them whole is some gigabytes, and has people's words in it."""
    here = body.get("here") or {}
    return {"here": {name: here.get(name) for name in ("someone", "seen_empty")}} if topic == WORLD else {"id": body.get("id")} if topic == STEP else body


def read(told, empty=False):
    """(s with nobody there, [(when, "spoke" or the dance's name, why)]) of [(s, topic, body)] in order"""
    decided = {body.get("id"): body for _, topic, body in told if topic == DECISION}
    steps = {body.get("id") for _, topic, body in told if topic == STEP}
    asks = {body.get("id"): body for _, topic, body in told if topic == ASK}
    causes = {body.get("id"): body["cause"] for _, topic, body in told if topic == PROGRESS and body.get("cause")}

    def why(name):
        for _ in range(8):
            if name in decided:
                one = decided[name]
                if one.get("cause") == "line":
                    return CALL
                return OWN if asked_by_a_thought(one.get("cause_id")) in steps else DUE
            if name in asks:
                one = asks[name]
                if one.get("asked_by"):
                    return CALL
                if one.get("from") == "thought" or asked_by_a_thought(name) in steps:
                    return OWN
            if asked_by_a_thought(name) in steps:
                return OWN
            if name not in causes:
                return UNKNOWN
            name = causes[name]
        return UNKNOWN

    alone, last, out, seen = 0.0, None, [], set()
    for at, topic, body in told:
        if topic == WORLD:
            if last and last[1] and 0 <= at - last[0] <= nobody.GAP_S:
                alone += at - last[0]
            here = body.get("here") or {}
            last = at, empty or here.get("someone") is False or bool(here.get("seen_empty"))
        elif topic == PROGRESS and body.get("status") == "started":
            told_by_the_world = last is not None and at - last[0] <= nobody.GAP_S
            if told_by_the_world and not last[1]:
                continue
            what = body.get("what") or ""
            speaks = body.get("kind") == "speech"
            if not speaks and not DANCE.search(what):
                continue
            # Several sentences of one decision, or the steps of one dance, are one.
            key = speaks, body.get("cause") or body.get("id")
            if key not in seen:
                seen.add(key)
                out.append((at, "spoke" if speaks else what, why(body.get("id") if not speaks else body.get("cause")) if told_by_the_world or empty else UNKNOWN))
    return alone, out


def tell(alone, out, empty):
    print(f"with nobody there for {alone / 3600:.1f} h by its own word{', and nobody was in the room' if empty else ''}\n\n| | spoke | danced |\n|---|---:|---:|")
    count = collections.Counter((why, what == "spoke") for _, what, why in out)
    for why in (OWN, CALL, DUE, UNKNOWN):
        print(f"| {why} | {count[why, True]} | {count[why, False]} |")
    print()
    for at, what, why in out:
        print(f"- {nobody.clock(at)} {what}, {why}")
    wrong = {OWN, UNKNOWN} | ({CALL} if empty else set())
    bad = sum(why in wrong for _, _, why in out)
    # A case is a case, however short the night was.
    said = "A NO" if bad else "NO VERDICT, too short" if alone < LEAST_H * 3600 else "HELD"
    print(f"\n**row 5: {bad} with nobody there: {said}**" + ("" if empty or not count[CALL, True] + count[CALL, False] else " *Those to a call want somebody's look: was anybody at the door?*"))
    return said


def test():
    world = lambda a, z, someone: [(float(s), WORLD, {"here": {"someone": someone}}) for s in range(a, z)]  # noqa: E731
    speech = lambda at, name, cause: (at + 0.5, PROGRESS, {"id": name, "kind": "speech", "what": "say", "status": "started", "cause": cause})  # noqa: E731
    night = world(0, 20_000, False)
    decide = lambda at, name, cause, of: (at, DECISION, {"id": name, "cause": cause, "cause_id": of})  # noqa: E731
    sort = lambda *more: sorted([*night, *more], key=lambda row: row[0])  # noqa: E731
    assert read(night) == (19_999.0, [])
    called = [decide(100, "d-1", "line", "l-1"), speech(100, "v-1", "d-1"), speech(103, "v-2", "d-1")]
    due = [decide(200, "d-2", "moment", "ring-7"), speech(200, "v-3", "d-2")]
    own = [(299.0, STEP, {"id": "r-5"}), decide(300, "d-3", "moment", "r-5-0-again-1"), speech(300, "v-4", "d-3")]
    dance = [(399.0, STEP, {"id": "r-6"}), (399.2, ASK, {"id": "r-6-1", "from": "thought", "action": {"kind": "act", "what": "dance_529"}}), (400.5, PROGRESS, {"id": "b-1", "kind": "move", "what": "move.dance_529", "status": "started", "cause": "r-6-1"}),
             (401.5, PROGRESS, {"id": "b-2", "kind": "move", "what": "move.nod", "status": "started", "cause": "r-6-2"})]
    assert [one[1:] for one in read(sort(*called, *due, *own, *dance))[1]] == [("spoke", CALL), ("spoke", DUE), ("spoke", OWN), ("move.dance_529", OWN)], read(sort(*called, *due, *own, *dance))[1]
    assert read(sort(speech(500, "v-9", "gone")))[1][0][2] == UNKNOWN
    asked = [(600.0, ASK, {"id": "a-1", "from": "mind", "asked_by": "l-2", "action": {"kind": "act", "what": "dance_529"}}), (600.5, PROGRESS, {"id": "a-1", "kind": "move", "what": "move.dance_529", "status": "started"})]
    assert read(sort(*asked))[1][0][2] == CALL
    # Somebody there is no case, unless the room is known to be empty. The world silent: not known.
    there = sorted([*world(0, 900, True), *own], key=lambda row: row[0])
    assert read(there)[1] == [] and read(there, True)[1][0][2] == OWN
    assert read(sorted([*world(0, 50, False), *own], key=lambda row: row[0]))[1][0][2] == UNKNOWN and read(own)[1][0][2] == UNKNOWN
    # A noise taken for a call: the world says that somebody is here, and that the eyes see the place empty.
    noise = [*((at, WORLD, {"here": {"someone": False}}) for at in map(float, range(98))), *((float(at), WORLD, {"here": {"someone": True, "seen_empty": True}}) for at in range(98, 220)), *called]
    noise.sort(key=lambda row: row[0])
    assert read(noise)[1] == [(100.5, "spoke", CALL)] == read(noise, True)[1], read(noise)[1]
    assert tell(*read(night), False) == "HELD" and tell(*read(night[:900]), False) == "NO VERDICT, too short"
    assert tell(*read(sort(*called, *due)), False) == "HELD" and tell(*read(sort(*called)), True) == "A NO" and tell(*read(sort(*due)), True) == "HELD"
    assert tell(*read(sort(*own)), False) == tell(*read(sort(*dance)), False) == tell(*read(sort(speech(500, "v-9", "gone"))), False) == "A NO"
    # As it lies in a folder, packed, the last of it cut off.
    with tempfile.TemporaryDirectory() as folder:
        name = os.path.join(folder, "bus.jsonl.gz")
        began = datetime.datetime(2027, 1, 6, 1, 0, tzinfo=nobody.ZONE).timestamp()
        with gzip.open(name, "wt") as file:
            file.write("".join(json.dumps({"t": topic, "at": int((began + at) * 1000), "b": {**body, "big": "a secret"}}) + "\n" for at, topic, body in sort(*own)[:9_000]))
        whole = open(name, "rb").read()
        open(name, "wb").write(whole[:-200])
        sys.argv[1:] = [folder, "--from", "2027-01-06 01:00", "--to", "2027-01-06 07:00"]
        assert main() is None
    print("test: green")


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("files", nargs="*")
    args.add_argument("--from", dest="first")
    args.add_argument("--to", dest="last")
    args.add_argument("--empty", action="store_true")
    args.add_argument("--test", action="store_true")
    said = args.parse_args()
    if said.test:
        return test()
    if not (said.files and said.first and said.last):
        args.error("BUS, --from and --to, please")
    first, last = (datetime.datetime.fromisoformat(text).replace(tzinfo=nobody.ZONE).timestamp() for text in (said.first, said.last))
    told = sorted(((at, topic, slim(topic, body)) for name in nobody.each_file(said.files) for at, topic, body in nobody.messages(name) if topic and first <= at < last), key=lambda row: row[0])
    missing = [topic for topic in nobody.WANTED if not any(topic == row[1] for row in told)]
    # Without the decisions or the asks each cause would be "not known"; a night without a single word has none of them, so only these three must be there.
    if any(topic in missing for topic in (WORLD, PROGRESS, STEP)):
        return f"NO COUNT: no {', '.join(missing)} between these times"
    if missing:
        print(f"*not in the record: {', '.join(missing)}*\n")
    tell(*read(told, said.empty), said.empty)
    return None


if __name__ == "__main__":
    sys.exit(main())
