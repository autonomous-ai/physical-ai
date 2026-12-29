#!/usr/bin/env python3
"""The thinking wishes to say something, it is let go as others are talking, and it wishes again. Does it hold on to one thing, or is each a new one? And is it lost?

    python3 -B into_a_talk.py [--from HH:MM] [--to HH:MM] BUS [...]
    python3 -B into_a_talk.py --test

BUS is what is_it_true.py reads, whose rows this reads. No model. It prints counts and clocks: no words, no ids.

A remark is a `talk` the thinking asked for by itself. Its end is `mind/decision`'s `quiet`, `act/progress` stopped with why, or that its voice began.
**A row:** remarks let go for others' talk one behind the other, with none heard in between.
**The same thing:** at least half of the longer words of the shorter one stand in the other. It is a coarse mark: the same wish in quite other words counts as new.
**Asked again:** what the lamp keeps until there is room (`-again-` in the ask's id, 28 December) is no new wish. Its end is the wish's, and how old a
remark was when it was heard is counted from the step that chose it.
**After it was told so:** how often a step wishes to talk, in the steps right behind such an end, against all others with as many people there."""
import collections
import os
import re
import statistics
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import is_it_true as truth

truth.TOPICS |= {"thought/step", "world/state"}
OTHERS, HEARD = truth.OTHERS, "heard"
# How many steps behind an end count as told of it: the end stands in the next moment, and in the time so far behind that.
BEHIND = 3


def words(text):
    return set(re.findall(r"[^\W\d_]{4,}", (text or "").lower()))


def same(one, other):
    least = min(len(one), len(other))
    return least > 0 and len(one & other) * 2 >= least


def day(told):
    """Each remark (asked at, its words, its end, ended at), and each step (at, wishes to talk, how many people were in view)."""
    remarks, speech, steps, people = {}, {}, [], 0
    wish = lambda ident: str(ident).split("-again-")[0]
    for at, topic, body in told:
        if topic == "act/request" and body.get("from") == "thought" and (body.get("action") or {}).get("kind") == "talk":
            action = body["action"]
            if not (action.get("args") or {}).get("asked"):
                if wish(body["id"]) in remarks:
                    remarks[wish(body["id"])]["asked"] += 1
                    continue
                remarks[body["id"]] = {"asked": 1, "at": at, "words": words(action.get("what")), "end": None, "over": at}
        elif topic == "mind/decision" and wish(body.get("cause_id")) in remarks:
            its = remarks[wish(body["cause_id"])]
            if body.get("quiet"):
                its["end"], its["over"] = body["quiet"], at
            for ask in body.get("says") or []:
                speech[ask] = body["cause_id"]
        elif topic == "act/progress" and body.get("kind") == "speech":
            its = remarks.get(wish(speech.get(body.get("id")) or (body.get("id") if wish(body.get("id")) in remarks else body.get("cause"))))
            if its and body.get("status") == "started":
                its["end"], its["over"] = HEARD, at
            elif its and its["end"] != HEARD and body.get("status") in ("stopped", "dropped", "failed"):
                its["end"], its["over"] = body.get("why") or body["status"], at
        elif topic == "world/state":
            people = body.get("people_in_view") or 0
        elif topic == "thought/step":
            steps.append((at, any(action.get("kind") == "talk" for action in body.get("actions") or []), people))
    return sorted(remarks.values(), key=lambda one: one["at"]), steps


def rows_of(remarks):
    row, out = [], []
    for one in remarks:
        if one["end"] == OTHERS:
            row.append(one)
        elif one["end"] == HEARD and row:
            out.append(row)
            row = []
    return out + [row] * bool(row)


def share(some):
    return f"{sum(wish for _, wish, _ in some)} of {len(some)}" + (f", {100 * sum(wish for _, wish, _ in some) / len(some):.0f} of 100" if some else "")


def tell(told):
    remarks, steps = day(sorted(told, key=lambda row: row[0]))
    gone = [one for one in remarks if one["end"] == OTHERS]
    print(f"{len(remarks)} remarks of its own; their ends: " + ", ".join(f"{end or 'none told'} {n}" for end, n in collections.Counter(one["end"] for one in remarks).most_common()))
    kept = [one for one in remarks if one["asked"] > 1]
    if kept:
        ages = sorted(one["over"] - one["at"] for one in kept if one["end"] == HEARD)
        print(f"kept until there was room: {len(kept)}, its voice asked {sum(one['asked'] for one in kept)} times for them, at most {max(one['asked'] for one in kept)} for one; "
              f"heard {len(ages)}" + (f", {statistics.median(ages):.0f} s after it was chosen in the middle, {ages[-1]:.0f} at most" if ages else ""))
    anew, again = 0, 0
    waits = []
    for one, following in zip(remarks, remarks[1:]):
        if one["end"] == OTHERS:
            waits.append(following["at"] - one["over"])
            again += same(one["words"], following["words"])
            anew += not same(one["words"], following["words"])
    if waits:
        print(f"after one was let go for others' talk, the next wish came {statistics.median(waits):.1f} s later in the middle, {sum(wait < 10 for wait in waits)} of {len(waits)} within 10 s; it was the same thing {again}, another {anew}")
    before = lambda one: any(same(one["words"], old["words"]) for old in gone if old["at"] < one["at"])
    heard = lambda one: any(same(one["words"], new["words"]) for new in remarks if new["end"] == HEARD and new["at"] > one["at"])
    things = [one for one in gone if not before(one)]
    lost = [one for one in things if not heard(one)]
    print(f"different things among them: {len(things)}; of these never heard later either: {len(lost)}")
    some = rows_of(remarks)
    print(f"rows without one heard: {len(some)}; how many remarks in each, the longest first: {sorted(map(len, some), reverse=True)[:15]}")
    for row in sorted(some, key=len, reverse=True)[:5]:
        kinds = sum(not any(same(one["words"], old["words"]) for old in row[:at]) for at, one in enumerate(row))
        print(f"  {truth.clock(row[0]['at'])} to {truth.clock(row[-1]['at'])}: {len(row)}, {kinds} different things")
    ends = sorted(one["over"] for one in gone)
    behind, others, at = [], [], 0
    left = 0
    for step in steps:
        while at < len(ends) and ends[at] <= step[0]:
            left, at = BEHIND, at + 1
        (behind if left else others).append(step)
        left = max(0, left - 1)
    for many, name in ((lambda n: n == 0, "nobody in view"), (lambda n: n == 1, "one"), (lambda n: n > 1, "two and more")):
        print(f"{name}: a step wishes to talk right behind such an end {share([step for step in behind if many(step[2])])}; else {share([step for step in others if many(step[2])])}")
    return len(things), len(lost), again, anew, list(map(len, some))


def test():
    told = [(0, "world/state", {"people_in_view": 2})]
    def remark(n, at, what, end):
        told.append((at, "act/request", {"id": f"t{n}", "from": "thought", "action": {"kind": "talk", "what": what}}))
        told.append((at - 0.1, "thought/step", {"actions": [{"kind": "talk", "what": what}]}))
        if end == HEARD:
            told.extend([(at + 1, "mind/decision", {"cause_id": f"t{n}", "says": [f"s{n}"]}), (at + 2, "act/progress", {"id": f"s{n}", "kind": "speech", "status": "started"})])
        else:
            told.append((at + 1, "mind/decision", {"cause_id": f"t{n}", "quiet": end}))
    remark(1, 10, "ask about the green umbrella", OTHERS)
    remark(2, 15, "whose is that green umbrella", OTHERS)
    remark(3, 20, "tell them about the pigeon outside", OTHERS)
    remark(4, 60, "the green umbrella, whose is it", HEARD)
    remark(5, 90, "praise the drawing", OTHERS)
    # Kept, asked for again twice, and heard then.
    remark(6, 120, "ask what they are building", OTHERS)
    remark("6-again-1", 130, "ask what they are building", OTHERS)
    remark("6-again-2", 150, "ask what they are building", HEARD)
    got = tell(told)
    assert got == (3, 2, 1, 3, [3, 1]), got
    print("ok")


def main(argv):
    bounds = {"--from": "00:00", "--to": "99:99"}
    while argv and argv[0] in bounds:
        bounds[argv[0]], argv = argv[1], argv[2:]
    if not argv:
        sys.exit(__doc__)
    for path in argv:
        tell([row for row in truth.rows(path) if bounds["--from"] <= truth.clock(row[0])[:5] < bounds["--to"]])


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
