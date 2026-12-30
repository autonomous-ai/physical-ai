#!/usr/bin/env python3
"""Of what really happened: did the lamp know it, how soon, and did it do or say something of its own within 15 s? The hour before beside the door's ("Less, but don't lose anything", the product owner on 30 December; the PM's bars, 8224008194 on #13196).

    acted_on.py --before AGREED.csv EVIDENCE.csv "2026-12-31 08:30" "2026-12-31 09:30" --door AGREED.csv EVIDENCE.csv "2026-12-31 09:45" "2026-12-31 10:45" [--before ... --door ...] --bus FILE [FILE...]
    acted_on.py --test
    topics: act/request act/progress mind/decision voice/line thought/step world/state

AGREED and EVIDENCE are the two of Results' form (8220039737): what two readers marked, who don't know which hour it is, and when the lamp first knew each. A moment's kind is its `change` up to a colon: "laughs: at a joke" is *laughs*. Printed are counts alone, and the kinds' names.

- **known, how soon:** `known_ms` less `at_ms`. What it never knew stands last, later than all, so the middle and nine in ten are of all moments. `coverage: gap` is not known either way and stands apart
- **did something:** a thing of its own began within 15 s of `at_ms` (`would_a_friend.doings`: a remark aloud, a move, a light, a skill of the thinking's; not the head that follows a face, nor an answer)
- **… or its head turned:** the same, and a turn of the head to somebody that began (`act/request` from `attention`) counts as well: a smile it looks up at was seen. Shown beside, no bar
- **by chance:** in how many of 100 seconds with people there something of its own began within the next 15. *A lamp that does something 143 times an hour is there for 35 of 100 moments whatever they are.* So beside "did something" stands how much that is over chance

**Bars, the PM's, before any of these hours:**
1. known: where a friend would act, no kind less often known, nor later, than in the hour before
2. acted on: of the moments a friend would act on, at least as many as before, of 100
What falls short is held against the lot, as the two hours have other moments in them: the moments of both dealt out anew to the two sides. **MISSED** if so much less comes in at most 5 of 100 deals, else "less, and it may be chance". A kind with fewer than eight on either side says only its numbers.
3. shown, no bar: of the moments a friend would leave alone, how many it did something at; that should fall
*It can't say* whether what it did had to do with the moment: that's for the readers of `would_a_friend.py`."""
import argparse
import bisect
import collections
import csv
import datetime
import pathlib
import random
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "qwen")]
import by_the_hour as hour_  # noqa: E402
import lost_remarks  # noqa: E402
import would_a_friend as friend_  # noqa: E402
from with_me import ZONE  # noqa: E402

TOPICS = ("act/request", "act/progress", "mind/decision", "voice/line", "thought/step", "world/state")
WITHIN_MS, NEVER, DEALS, FEW = 15_000, 10**12, 4_000, 8
FRIEND = ("act", "might", "no")
Moment = collections.namedtuple("Moment", "kind friend soon did turned")


def sheet(path, needs):
    with open(path, newline="", encoding="utf-8-sig") as file:
        rows = list(csv.DictReader(file))
    if not rows or not set(needs) <= set(rows[0]):
        raise ValueError(f"{pathlib.Path(path).name}: it needs the columns {', '.join(needs)}")
    return [{name: (value or "").strip() for name, value in row.items() if name} for row in rows]


def turns(told):
    """When its head began to turn to somebody."""
    asked = {body.get("id") for _, topic, body in told if topic == "act/request" and body.get("from") == "attention"}
    first = {}
    for at, topic, body in told:
        if topic == "act/progress" and body.get("id") in asked and body.get("status") in ("started", "done"):
            first.setdefault(body["id"], at)
    return sorted(first.values())


def moments(agreed, evidence, began, turned):
    """The moments of one hour that both lists, joined, take in. `soon`: ms until known, NEVER, or None where nobody can tell."""
    links = {row["event_id"]: row for row in evidence}
    out = []
    for row in agreed:
        if row["decision"] != "include":
            continue
        if row["friend"] not in FRIEND or not row["at_ms"].isdecimal() or row["event_id"] not in links:
            raise ValueError(f"moment {row['event_id']}: a friend's word, a time and its evidence, all three")
        link, at = links[row["event_id"]], int(row["at_ms"])
        soon = None if link["coverage"] != "full" else max(0, int(link["known_ms"]) - at) if link["known_ms"] else NEVER
        out.append(Moment(row["change"].split(":")[0].strip().lower() or "not said", row["friend"], soon, follows(began, at), follows(began, at) or follows(turned, at)))
    return out


def follows(began, at):
    n = bisect.bisect_left(began, at)
    return n < len(began) and began[n] - at <= WITHIN_MS


def by_chance(began, seconds):
    """Of 100 seconds with people there, in how many something of its own begins within the next 15."""
    return 100 * sum(follows(began, at) for at in seconds) / len(seconds) if seconds else None


def rank(times, p):
    times = sorted(times)
    return times[(len(times) * p - 1) // 100]


def lot(before, door, worse):
    """In what share of deals the door comes out as much worse as it did, or more; `worse(before, door)` is by how much."""
    by, all_, draw = worse(before, door), before + door, random.Random(3)
    as_much = 0
    for _ in range(DEALS):
        draw.shuffle(all_)
        as_much += worse(all_[:len(before)], all_[len(before):]) >= by
    return (as_much + 1) / (DEALS + 1)


def held(before, door, worse):
    if worse(before, door) <= 0:
        return "held", None
    chance = lot(before, door, worse)
    return ("MISSED" if chance <= 0.05 else "less, and it may be chance"), chance


share = lambda some: sum(some) / len(some)  # noqa: E731
fewer = lambda before, door: share(before) - share(door)  # noqa: E731


def later(p):
    return lambda before, door: rank(door, p) - rank(before, p)


def said_of(name, before, door, worse):
    how, chance = held(before, door, worse)
    return f"{name}: **{how}**" + (f" (as much by lot in {100 * chance:.0f} of 100)" if chance is not None else ""), how


def tell(sides):
    """`sides`: {"before" and "door": ([Moment], its chance, the chance with the head's turns)}. Gives {bar: what it says}."""
    shown = lambda ms: "never" if ms >= NEVER else f"{ms / 1000:.0f} s"  # noqa: E731
    of = lambda some: f"{sum(some)} of {len(some)}, {100 * share(some):.0f}" if some else "–"  # noqa: E731
    print("| moments a friend … | | known | in the middle · nine in ten | did something within 15 s, of 100 | over chance | … or its head turned | over chance |\n|---|---|---:|---:|---:|---:|---:|---:|")
    for word in FRIEND:
        for side, (its, chance, wide) in sides.items():
            mine = [one for one in its if one.friend == word]
            soon = [one.soon for one in mine if one.soon is not None]
            did = [one.did for one in mine]
            turned = [one.turned for one in mine]
            over, over_wide = (f"{100 * share(some) - by:+.0f}" if some and by is not None else "–" for some, by in ((did, chance), (turned, wide)))
            print(f"| {'would act on' if word == 'act' else 'might act on' if word == 'might' else 'would leave alone'} | {side} | {of([ms < NEVER for ms in soon])} | {f'{shown(rank(soon, 50))} · {shown(rank(soon, 90))}' if soon else '–'} | {of(did)} | {over} | {of(turned)} | {over_wide} |")
    print("\nby chance something of its own begins within 15 s, of 100 seconds with people there: " + " · ".join(f"{side} {chance:.0f}, or its head turns {wide:.0f}" if chance is not None else f"{side} –" for side, (_, chance, wide) in sides.items()))
    gaps = {side: sum(one.soon is None for one in its) for side, (its, *_) in sides.items()}
    if any(gaps.values()):
        print("not known either way, a gap in the recording: " + " · ".join(f"{side} {n}" for side, n in gaps.items()))
    act = {side: [one for one in its if one.friend == "act"] for side, (its, *_) in sides.items()}
    out = {}
    print("\n| where a friend would act, by kind | before: known, middle | door: known, middle | |\n|---|---:|---:|---|")
    for kind in sorted({one.kind for its in act.values() for one in its}):
        soon = {side: [one.soon for one in its if one.kind == kind and one.soon is not None] for side, its in act.items()}
        cells = [f"{sum(ms < NEVER for ms in its)} of {len(its)}, {shown(rank(its, 50))}" if its else "–" for its in soon.values()]
        if min(map(len, soon.values())) < FEW:
            out[kind] = "too few"
        else:
            known = [held([ms < NEVER for ms in soon["before"]], [ms < NEVER for ms in soon["door"]], fewer)[0], held(soon["before"], soon["door"], later(50))[0]]
            out[kind] = next((word for word in ("MISSED", "less, and it may be chance") if word in known), "held")
        print(f"| {kind} | {' | '.join(cells)} | {out[kind]} |")
    soon = {side: [one.soon for one in its if one.soon is not None] for side, its in act.items()}
    did = {side: [one.did for one in its] for side, its in act.items()}
    print()
    if min(map(len, soon.values())) < FEW:
        out["known"] = out["acted on"] = "too few"
        print("fewer than eight moments that a friend would act on, on a side: no verdict")
        return out
    # By kind most are too few, so all of them together as well.
    for name, key, before, door, worse in (("known, all kinds together", "known", [ms < NEVER for ms in soon["before"]], [ms < NEVER for ms in soon["door"]], fewer), ("how soon, in the middle", "soon", soon["before"], soon["door"], later(50)),
                                           ("how soon, nine in ten", "soon, nine in ten", soon["before"], soon["door"], later(90)), ("acted on", "acted on", did["before"], did["door"], fewer)):
        line, out[key] = said_of(name, before, door, worse)
        print("- " + line)
    return out


def test():
    base = 1_800_000_000_000
    lines = [{"event_id": str(n), "decision": "include" if n != 9 else "exclude", "change": change, "friend": friend, "at_ms": str(base + n * 60_000)} for n, (change, friend) in enumerate([("Laughs: at a joke", "act"), ("laughs", "no"), ("a cup", "might")] + [("x", "act")] * 7)]
    proof = [{"event_id": str(n), "coverage": "gap" if n == 2 else "full", "known_ms": "" if n == 1 else str(base + n * 60_000 + 4_000)} for n in range(10)]
    its = moments(lines, proof, [base + 14_000, base + 60_000 + 15_001], [base + 60_000 + 2_000])
    assert len(its) == 9 and its[:3] == [Moment("laughs", "act", 4_000, True, True), Moment("laughs", "no", NEVER, False, True), Moment("a cup", "might", None, False, False)], its
    told = [(1, "act/request", {"id": "a-1", "from": "attention"}), (2, "act/request", {"id": "e-1", "from": "expression"}), (3, "act/progress", {"id": "e-1", "status": "started"}), (5, "act/progress", {"id": "a-1", "status": "started"}), (9, "act/progress", {"id": "a-1", "status": "done"})]
    assert turns(told) == [5]
    for wrong in ({**lines[0], "friend": ""}, {**lines[0], "at_ms": "soon"}, {**lines[0], "event_id": "77"}):
        try:
            moments([wrong], proof, [], [])
        except ValueError:
            continue
        raise AssertionError(wrong)
    # Something begins each 40 s: a second out of the 15 before each is followed by it, 16 of 40.
    seconds = [base + s * 1_000 for s in range(3_600)]
    assert round(by_chance([base + s * 1_000 for s in range(0, 3_601, 40)], seconds)) == 40 and by_chance([], seconds) == 0 and by_chance([], []) is None

    def side(known_ms, did, many=20, kinds=2, missed=0):
        """`many` moments a friend would act on, `missed` of them never known, of ten `did` with something done; as many that they'd leave alone."""
        some = [Moment(f"kind {n % kinds}", "act", NEVER if n < missed else known_ms + n * 100, n % 10 < did, True) for n in range(many)]
        return some + [Moment("a call", "no", 1_000, n % 10 < 3, True) for n in range(many)], 30.0, 60.0
    same = tell({"before": side(1_000, 6), "door": side(1_000, 6)})
    assert set(same.values()) == {"held"}, same
    late = tell({"before": side(1_000, 6), "door": side(29_000, 6)})
    assert late["known"] == "held" and late["soon"] == late["kind 0"] == "MISSED" and late["acted on"] == "held", late
    lost = tell({"before": side(1_000, 6), "door": side(1_000, 1, missed=8)})
    assert lost["known"] == "MISSED" and lost["acted on"] == "MISSED" and lost["soon, nine in ten"] == "MISSED", lost
    # A little less is no miss that anybody could show; and too few say so.
    assert tell({"before": side(1_000, 6), "door": side(1_000, 5)})["acted on"] == "less, and it may be chance"
    few = tell({"before": side(1_000, 6, many=6), "door": side(1_000, 6)})
    assert few["known"] == "too few" and few["kind 0"] == "too few", few
    # Two sides just alike, dealt anew: it isn't called a miss more than now and then.
    draw, wrong = random.Random(8), 0
    for _ in range(60):
        hours = [[draw.random() < 0.6 for _ in range(25)] for _ in range(2)]
        wrong += held(*hours, fewer)[0] == "MISSED"
    assert wrong <= 6, wrong
    print("ok")


def main():
    given = argparse.ArgumentParser()
    for name in ("before", "door"):
        given.add_argument(f"--{name}", nargs=4, action="append", default=[], metavar=("AGREED", "EVIDENCE", "FROM", "TO"))
    given.add_argument("--bus", nargs="+")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.before or not given.door or not given.bus:
        sys.exit("--before and --door, each with its two sheets and its hour, and --bus")
    ms = lambda text: int(datetime.datetime.fromisoformat(text).replace(tzinfo=ZONE).timestamp() * 1000)  # noqa: E731
    hours = [(name, *paths, ms(begin), ms(end)) for name in ("before", "door") for *paths, begin, end in getattr(given, name)]
    reader = lost_remarks.real_talk
    reader.WANTED = TOPICS
    told = sorted((hour_.placed(row) for file in given.bus for row in reader.rows(file) if any(begin <= row[0] < end + WITHIN_MS for *_, begin, end in hours)), key=lambda row: row[0])
    began = [at for at, _, _ in friend_.doings(told)]
    turned = turns(told)
    sides = {"before": [[], []], "door": [[], []]}
    for name, agreed, evidence, begin, end in hours:
        missing = [topic for topic in ("world/state", "act/request", "thought/step") if not any(topic == row[1] and begin <= row[0] < end for row in told)]
        if missing:
            sys.exit(f"NOTHING READ of {', '.join(missing)} for {name}: is the bus of that time among the files?")
        try:
            lists = sheet(agreed, ("event_id", "decision", "change", "friend", "at_ms")), sheet(evidence, ("event_id", "known_ms", "coverage"))
            its = moments(*lists, began, turned)
        except (OSError, ValueError) as why:
            sys.exit(f"NO VERDICT: {why}")
        outside = sum(row["decision"] == "include" and not begin <= int(row["at_ms"]) < end for row in lists[0])
        if outside:
            sys.exit(f"NO VERDICT: {outside} moments of {name} lie outside its hour")
        sides[name][0] += its
        sides[name][1] += [at for at, topic, body in told if topic == "world/state" and begin <= at < end and body["place"] in hour_.PEOPLE]
    # One a second, however often it was said.
    each = {name: sorted({at // 1_000 * 1_000 for at in seconds}) for name, (_, seconds) in sides.items()}
    return tell({name: (its, by_chance(began, each[name]), by_chance(sorted(began + turned), each[name])) for name, (its, _) in sides.items()})


if __name__ == "__main__":
    main()
