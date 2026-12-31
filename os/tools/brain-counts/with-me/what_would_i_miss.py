#!/usr/bin/env python3
"""A thought is to begin only for a reason that's a fact, 251 an hour down to 40; all else is gathered and told with the next (Brain Loop, 8260845283 on #13392, 1 January). Somebody sits at the desk: what would they miss of what the lamp did there in a real hour? By its own record and the two readers' letters; no model is asked and no word is printed.

    python3 -B what_would_i_miss.py RECORD --from "2026-12-31 13:30" --to "2026-12-31 14:30" --sheet FOLDER --part desk --marks A.txt B.txt --bus FILE...
    python3 -B what_would_i_miss.py --test
    topics: act/request act/progress mind/decision voice/line thought/step world/state body/joint_states

FOLDER is `would_a_friend.py --sheet`'s with its `key.json` and `doings.csv`, PART the name that hour has in it, A and B the two readers' marks of it.
**Begins at once,** by the list there: all that isn't a look's find or a place. Of these only that somebody came or left, a thing the lamp didn't know (`interested.py`, which has what each means), a find its record doesn't name, and an own look that ended.
**Waits:** a thing that was moved or changed or that it knows, and a place, also one it had never been at: *so the first head has it, `151283e80c` (8261174685).* It's told with the next thought that begins at once, and **how late that is, is what a person sees.**
*An event is taken whole, though a face lost and found and what others say wait as well, and the record doesn't say which it was: so more waits in truth. And a thought that begins as enough is gathered isn't in the record of a lamp that gathers nothing: so it waits less long in truth.*

**1. What a friend would do there,** by both readers: how many begin at once, and how late the others would.
**2. Is it dull?** The time with somebody there in which it does nothing of its own, on end: today, and by the list, if what waits did nothing at all any more. *A gathered thought does something as well, so that's the worst it can be.*
**3. What would no longer be done, that both found needless.** That's the good of it.

**Bars, set on 1 January, 00:25, before any run:**
1. of what both readers found fitting 9 of 10 at the time of today, or at most `SOON_S` later
2. with somebody there never longer than `STILL_MIN` on end without a thing of its own, or no longer than today. *A cat beside me that hasn't stirred for a quarter of an hour is asleep.*"""
import argparse, bisect, collections, csv, datetime, json, pathlib, re, sys  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "qwen")]
import interested  # noqa: E402
import what_was_lost as lost  # noqa: E402
import whose_new_place as whose  # noqa: E402
import would_a_friend as friend_  # noqa: E402
from with_me import ZONE, where  # noqa: E402

SOON_S, STILL_MIN, GAP_MS = 10, 15, 20_000
LATE = ((SOON_S, f"at most {SOON_S} s later"), (60, "within a minute"), (300, "within five"), (float("inf"), "later still"))


def begins(thoughts, looks, times, poses):
    """{the thought's id: (when, what had begun it, whether it still begins at once)}"""
    out, since = {}, float("-inf")
    for one in thoughts:
        kind = interested.why(one, since, looks, times, poses) if one["new"] in ("a place", "looked") else one["new"]
        out[one["id"]] = one["at"], kind or "not said", one["new"] != "a place" and (kind not in interested.KINDS or kind in interested.STAYS)
        since = one["at"]
    return out


def of_its_thought(name, known):
    """A skill it had picked is asked by a question of its own behind the thought."""
    return known.get(name) or known.get(re.sub(r"-fits$", "", name))


def letters(key, listed, part, marks):
    """{ms at which a doing began: "fitting", "needless" or "split"} of one part"""
    at = {row["doing_id"]: int(row["at_ms"]) for row in listed}
    out = {}
    for n, row in enumerate(key["rows"], 1):
        if row["part"] == part:
            two = [each[n] for each in marks]
            out[at[row["doing"]]] = "fitting" if two == ["f", "f"] else "needless" if set(two) <= {"n", "s"} else "split"
    return out


def still(worlds, deeds):
    """[s on end with somebody there and nothing of its own done]; a gap in the record ends none and counts for nothing."""
    out, now, last, n = [], 0, None, 0
    for at, there in worlds:
        while n < len(deeds) and deeds[n] <= at:
            out, now, n = [*out, now], 0, n + 1
        if there and last is not None and at - last < GAP_MS:
            now += at - last
        elif not there and now:
            # Whoever has gone sees nothing of it: the next one begins anew.
            out, now = [*out, now], 0
        last = at
    return sorted((one / 1000 for one in [*out, now] if one), reverse=True)


def count(did, known, letter, worlds):
    """(rows of what a friend would do: (what had begun it, begins at once, s later or None), needless [at once, waits], stretches today, by the list)"""
    at_once = sorted(at for at, _, stays in known.values() if stays)
    fitting, needless, stay, unknown = [], [0, 0], [], 0
    for at, name, _ in did:
        its = of_its_thought(name, known)
        unknown += its is None
        began, kind, stays = its or (at, "its thought isn't in the record", True)
        if stays:
            stay.append(at)
        if letter.get(at) == "fitting":
            n = bisect.bisect_right(at_once, began)
            fitting.append((kind, stays, None if stays else (at_once[n] - began) / 1000 if n < len(at_once) else float("inf")))
        elif letter.get(at) == "needless":
            needless[not stays] += 1
    return fitting, needless, still(worlds, [at for at, *_ in did]), still(worlds, stay), unknown


def tell(fitting, needless, today, by_list, unknown):
    kinds = collections.defaultdict(list)
    for kind, stays, late in fitting:
        kinds[kind, stays].append(late)
    print("| what a friend would do, by what had begun it | things | | how late, s |\n|---|---:|---|---|")
    for (kind, stays), late in sorted(kinds.items(), key=lambda one: (not one[0][1], -len(one[1]))):
        print(f"| {kind} | {len(late)} | {'at once' if stays else '**waits**'} | " + ("" if stays else " · ".join("never in this hour" if one == float("inf") else f"{one:.0f}" for one in sorted(late))) + " |")
    waits = [late for _, stays, late in fitting if not stays]
    under = 0
    for most, name in LATE:
        n = sum(under < late <= most or late == 0 == under for late in waits)
        print(f"- {name}: {n}")
        under = most
    soon = len(fitting) - sum(late > SOON_S for late in waits)
    longest = [max(each, default=0) / 60 for each in (today, by_list)]
    print(f"\nneedless by both: {needless[0]} still at once, **{needless[1]} no more at once**; {unknown} things whose thought isn't in the record are taken as at once")
    for name, each, most in zip(("today", "by the list, at worst"), (today, by_list), longest):
        print(f"with somebody there and nothing of its own on end, {name}: longest {most:.1f} min; over five minutes {sum(s > 300 for s in each)} times")
    held = None if not fitting else 10 * soon >= 9 * len(fitting), longest[1] <= max(STILL_MIN, longest[0]) + 1e-9
    said = {None: "NO VERDICT, nothing fitting", True: "HELD", False: "MISSED"}
    print(f"\n1. at the time of today, {soon} of {len(fitting)}: **{said[held[0]]}**\n2. never duller than a cat, {longest[1]:.1f} min: **{said[held[1]]}**")
    return held


def test():
    worlds = [(s * 1_000, s < 3_000) for s in range(0, 3_600, 5)]
    assert still(worlds, []) == [2_995.0], still(worlds, [])
    assert still(worlds, [1_000_000, 1_300_000]) == [1_700.0, 995.0, 300.0], still(worlds, [1_000_000, 1_300_000])
    # Nothing was written for ten minutes: nobody knows what it did then.
    assert still([one for one in worlds if not 1_000 < one[0] / 1_000 < 1_600], []) == [2_395.0]
    pose = dict.fromkeys(whose.NAMES, 0.0)
    look = lambda at, text: {"taken": at, "at": at, "ended": at + 500, "new": "another", "text": f"changed: yes\nthing: {text}\nwho: no\nseen: a desk"}  # noqa: E731
    looks = [look(1_000, "moved, a cup"), look(100_000, "new, a parcel")]
    thought = lambda n, at, new: {"id": f"r-{n}", "at": at, "new": new, "text": ""}  # noqa: E731
    known = begins([thought(1, 2_000, "looked"), thought(2, 5_000, "event"), thought(3, 60_000, "a place"), thought(4, 101_000, "looked"), thought(5, 200_000, "looks up")], looks, [0], [pose])
    assert [one[2] for one in known.values()] == [False, True, False, True, True] and known["r-1"][1] == "moved or changed", known
    key = {"rows": [{"part": "desk", "doing": f"D{n}"} for n in (2, 1, 3, 4)] + [{"part": "morning", "doing": "D9"}]}
    listed = [{"doing_id": f"D{n}", "at_ms": str(at)} for n, at in ((1, 2_100), (2, 5_100), (3, 60_100), (4, 101_100), (9, 7))]
    marks = [friend_.read_marks(text, 5)[0] for text in ("1 f\n2 f\n3 s\n4 f\n5 f", "1 f\n2 f\n3 n\n4 s\n5 f")]
    letter = letters(key, listed, "desk", marks)
    assert letter == {5_100: "fitting", 2_100: "fitting", 60_100: "needless", 101_100: "split"}, letter
    did = [(2_100, "r-1", []), (5_100, "r-2-fits", []), (60_100, "r-3", []), (101_100, "r-4", [])]
    fitting, needless, today, by_list, unknown = count(did, known, letter, [(s * 1_000, True) for s in range(0, 1_800, 5)])
    assert fitting == [("moved or changed", False, 3.0), ("event", True, None)] and needless == [0, 1] and unknown == 0, (fitting, needless)
    assert tell(fitting, needless, today, by_list, unknown) == (True, True)
    assert tell(fitting + [("a place it knows", False, 40.0)], needless, [100.0], [1_000.0], 1) == (False, False)
    assert tell([], [0, 0], [1_200.0], [1_100.0], 0) == (None, True)
    print("test: green")


def given():
    """The hour, its record, its bus and its letters, as they're told on the command line."""
    given = argparse.ArgumentParser()
    given.add_argument("record")
    given.add_argument("--from", dest="begin", required=True)
    given.add_argument("--to", required=True)
    given.add_argument("--sheet", type=pathlib.Path, required=True)
    given.add_argument("--part", required=True)
    given.add_argument("--marks", nargs=2, type=pathlib.Path, required=True)
    given.add_argument("--bus", nargs="+", required=True)
    given = given.parse_args()
    given.since, given.until = (int(datetime.datetime.fromisoformat(text).replace(tzinfo=ZONE).timestamp() * 1000) for text in (given.begin, given.to))
    return given


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    its = given()
    since, until = its.since, its.until
    key = json.loads((its.sheet / "key.json").read_text())
    with open(its.sheet / "doings.csv", encoding="utf-8") as file:
        letter = letters(key, list(csv.DictReader(file)), its.part, [friend_.read_marks(path.read_text(), len(key["rows"]))[0] for path in its.marks])
    # The joints of the whole record: which place it had been at before.
    _, times, poses = whose.read(its.bus, set())
    friend_.lost_remarks.real_talk.WANTED = friend_.TOPICS
    told = sorted((row for file in its.bus for row in friend_.lost_remarks.real_talk.rows(file) if since <= row[0] < until), key=lambda row: row[0])
    thoughts, looks = lost.the_thoughts(its.record)
    known = {name: one for name, one in begins(thoughts, looks, times, poses).items() if since - 60_000 <= one[0] < until}
    did = [one for one in friend_.doings(told) if since <= one[0] < until]
    worlds = [(at, where(body) != "nobody") for at, topic, body in told if topic == "world/state"]
    found = sum(at in letter for at, *_ in did)
    if not (known and times and worlds) or found < len(letter):
        sys.exit(f"NO COUNT: {len(known)} thoughts, {len(times)} readings of the joints, {len(worlds)} states of the world; {found} of the {len(letter)} things with letters are found again")
    print(f"{len(known)} thoughts, of which {sum(one[2] for one in known.values())} begin at once; {len(did)} things of its own, {len(letter)} with both letters; somebody there for {sum(still(worlds, [])) / 60:.0f} min\n")
    return tell(*count(did, known, letter, worlds))


if __name__ == "__main__":
    main()
