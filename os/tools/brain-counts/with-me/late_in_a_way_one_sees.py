#!/usr/bin/env python3
"""G's head begins 60 thoughts in place of 236. Of what a friend would have done there: what comes too late in a way that somebody at the desk sees, and is the lamp still alive? "Read as somebody at the desk is the bar that counts" (the PM, 8261840456 on #13392). By a head's own replay of the hour, no longer by its list. No model is asked and no word is printed.

    python3 -B late_in_a_way_one_sees.py RECORD --from "2026-12-31 13:30" --to "2026-12-31 14:30" --sheet FOLDER --part desk --marks A.txt B.txt --bus FILE... --replay NEW        NEW: what the head's `pai-thought replay` printed
    python3 -B late_in_a_way_one_sees.py --test

**From when it's counted:** from the beginning of the very thought that did it in the real hour. *`what_is_later.py` has another "today" for these marks, 5.3 s in the middle: that is until the next thought behind the mark. What the lamp had done at the mark was done by a thought before it.*
**Did I see a cause?** Not where its own head had only come by a place: it looks round, and nobody at the desk knows of anything to be late for. Everything else counts as seen, also where the record can't say.

**Bars, set on 1 January, 02:44, before any run.** *They're the two of 8261516046, taken apart as said there, and not chosen by this print:*
1. **on time:** of what I had seen the cause of, 9 of 10 at most 10 s later than in the real hour
2. **alive:** with somebody there never more than 15 min without a thought of the new head, in which it could do something of its own; or no longer than in the real hour
All the rest is told beside them, with how late it comes."""
import collections, csv, json, pathlib, sys, tempfile, argparse, bisect  # noqa: E401

import what_is_later
import what_would_i_miss as miss
from what_would_i_miss import friend_, interested, lost, where, whose

SOON_S, ALIVE_MIN, MORE_MS = miss.SOON_S, miss.STILL_MIN, what_is_later.MORE
PLACE = "a place its head came by"


def causes(thoughts, looks, times, poses):
    """{the thought's id: (when, what had begun it)}"""
    out, since = {}, float("-inf")
    for one in thoughts:
        out[one["id"]] = one["at"], PLACE if one["new"] == "a place" else interested.why(one, since, looks, times, poses) if one["new"] == "looked" else one["new"] or "not said"
        since = one["at"]
    return out


def late(new, at):
    """s until the new head thinks, from a thought of the real hour on; one a moment before it is the same one"""
    n = bisect.bisect_left(new, at - MORE_MS)
    return max(0, new[n] - at) / 1000 if n < len(new) else float("inf")


def count(did, known, letter, new):
    """([(what had begun it, s)] of what both readers found fitting, how many of these have no thought in the record)"""
    out, unknown = [], 0
    for at, name, _ in did:
        if letter.get(at) != "fitting":
            continue
        its = miss.of_its_thought(name, known)
        if its is None:
            unknown += 1
            continue
        out.append((its[1], late(new, its[0])))
    return out, unknown


def tell(found, unknown, today, new):
    each = collections.defaultdict(list)
    for kind, s in found:
        each[kind].append(s)
    print("| what a friend would do, begun by | things | over 10 s later | how late, s |\n|---|---:|---:|---|")
    for kind, all_ in sorted(each.items(), key=lambda one: (one[0] == PLACE, -len(one[1]))):
        print(f"| {kind} | {len(all_)} | {sum(s > SOON_S for s in all_)} | " + " · ".join("never in this hour" if s == float("inf") else f"{s:.0f}" for s in sorted(all_)) + " |")
    seen = [s for kind, s in found if kind != PLACE]
    soon = sum(s <= SOON_S for s in seen)
    longest = [max(all_, default=0) / 60 for all_ in (today, new)]
    held = None if not seen else 10 * soon >= 9 * len(seen), longest[1] <= max(ALIVE_MIN, longest[0]) + 1e-9
    said = {None: "NO VERDICT, nothing with a cause", True: "HELD", False: "MISSED"}
    print(f"\n{unknown} fitting things whose thought isn't in the record are left out\n\n1. on time, of what I'd seen the cause of {soon} of {len(seen)}: **{said[held[0]]}**\n2. alive, longest without a thought with somebody there {longest[0]:.1f} → {longest[1]:.1f} min: **{said[held[1]]}**")
    print(f"*over five minutes without one: {sum(s > 300 for s in today)} → {sum(s > 300 for s in new)} times*")
    return held


def test():
    pose = dict.fromkeys(whose.NAMES, 0.0)
    looks = [{"taken": 1_000, "at": 1_000, "ended": 1_500, "new": "another", "text": "changed: yes\nthing: moved, a cup\nwho: no\nseen: a desk"}]
    thoughts = [{"id": f"r-{n}", "at": at, "new": new, "text": ""} for n, at, new in ((1, 2_000, "looked"), (2, 30_000, "a place"), (3, 60_000, "event"))]
    known = causes(thoughts, looks, [0], [pose])
    assert known == {"r-1": (2_000, "moved or changed"), "r-2": (30_000, PLACE), "r-3": (60_000, "event")}, known
    new = [16_000, 58_000]
    did = [(2_100, "r-1", []), (30_100, "r-2", []), (60_100, "r-3-fits", []), (70_000, "r-9", []), (80_000, "r-1", [])]
    found, unknown = count(did, known, {2_100: "fitting", 30_100: "fitting", 60_100: "fitting", 70_000: "fitting", 80_000: "needless"}, new)
    assert found == [("moved or changed", 14.0), (PLACE, 28.0), ("event", 0.0)] and unknown == 1, found
    assert late(new, 62_000) == float("inf") and late(new, 60_500) == 0
    assert tell(found, unknown, [60.0], [800.0]) == (False, True)
    assert tell(found[1:], 0, [60.0], [1_000.0]) == (True, False) and tell(found[1:2], 0, [1_100.0], [1_000.0]) == (None, True)
    with tempfile.TemporaryDirectory() as folder:
        path = pathlib.Path(folder, "new")
        path.write_text(json.dumps({"at": 5, "by": "event", "events": []}) + "\n" + json.dumps({"thoughts": 1}) + "\n")
        assert [at for at, *_ in what_is_later.read(path)[0]] == [5]
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    own = argparse.ArgumentParser(add_help=False)
    own.add_argument("--replay", required=True, type=pathlib.Path)
    own, rest = own.parse_known_args()
    sys.argv[1:] = rest
    its = miss.given()
    key = json.loads((its.sheet / "key.json").read_text())
    with open(its.sheet / "doings.csv", encoding="utf-8") as file:
        letter = miss.letters(key, list(csv.DictReader(file)), its.part, [friend_.read_marks(path.read_text(), len(key["rows"]))[0] for path in its.marks])
    _, times, poses = whose.read(its.bus, set())
    friend_.lost_remarks.real_talk.WANTED = friend_.TOPICS
    told = sorted((row for file in its.bus for row in friend_.lost_remarks.real_talk.rows(file) if its.since <= row[0] < its.until), key=lambda row: row[0])
    thoughts, looks = lost.the_thoughts(its.record)
    known = {name: one for name, one in causes(thoughts, looks, times, poses).items() if its.since - 60_000 <= one[0] < its.until}
    new = sorted(at for at, *_ in what_is_later.read(own.replay)[0])
    worlds = [(at, where(body) != "nobody") for at, topic, body in told if topic == "world/state"]
    inside = [at for at in new if its.since <= at < its.until]
    if not (known and worlds and times) or 2 * len(inside) < len(new):
        sys.exit(f"NO COUNT: {len(known)} thoughts, {len(worlds)} states of the world, {len(times)} readings of the joints; {len(inside)} of the replay's {len(new)} thoughts are in this hour")
    found, unknown = count([one for one in friend_.doings(told) if its.since <= one[0] < its.until], known, letter, new)
    print(f"{len(known)} thoughts in the real hour, {len(inside)} by the new head\n")
    return tell(found, unknown, miss.still(worlds, sorted(at for at, _ in known.values())), miss.still(worlds, inside))


if __name__ == "__main__":
    main()
