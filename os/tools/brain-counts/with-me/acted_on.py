#!/usr/bin/env python3
"""Of what really happened: did the lamp know it, how soon, and did it do or say something of its own within 15 s? The hour before beside the door's ("Less, but don't lose anything", the product owner on 30 December; the PM's bars, 8224008194 on #13196).

    acted_on.py --before AGREED.csv EVIDENCE.csv "2026-12-31 08:30" "2026-12-31 09:30" --door AGREED.csv EVIDENCE.csv "2026-12-31 09:45" "2026-12-31 10:45" [--before ... --door ...] --bus FILE [FILE...]
    acted_on.py --starts FILE "2026-12-31 08:30" "2026-12-31 09:30" --bus FILE [FILE...]
    acted_on.py --test
    topics: act/request act/progress mind/decision voice/line thought/step world/state

AGREED and EVIDENCE are the two of Results' form (8220039737): what two readers marked, who don't know which hour it is, and when the lamp first knew each. A moment's kind is its `change`, one of `KINDS` and nothing else (8224466414); any other word ends the count and is not printed. Printed are counts alone.

- **known, how soon:** `known_ms` less `at_ms`: when the senses had it. *They're the same programs in both hours, so this shows a fault of theirs and never the door's lateness*
- **until a thought had it:** `whole_ms` less `at_ms`, the first whole thought that has the moment in it. This is where a door is late (Reviewer 6, 8224525328)
- *how soon* and *until a thought had it* are each judged three times: *in the middle*, which finds most where the times are spread as on the lamp; *on the whole*, each moment of the door's against each of the hour before, which finds it where many times are alike; and at *nine in ten*, but not where the hour before says "never" there. Any of them MISSED is a loss
- What never came stands last, later than all, so the middle and nine in ten are of all moments
- **did something:** a thing of its own began within 15 s of `at_ms` (`would_a_friend.doings`: a remark aloud, a move, a light, a skill of the thinking's; not the head that follows a face, nor an answer)
- **... or its head turned:** the same, and a turn of the head to somebody that began (`act/request` from `attention`) counts as well: a smile it looks up at was seen. Shown beside, no bar
- **by chance:** in how many of 100 seconds with people there something of its own began within the next 15. *A lamp that does something 143 times an hour is there for 35 of 100 moments whatever they are.* So beside "did something" stands how much that is over chance

**What isn't known stays in** (Results, 8224442676). A moment in a gap of the recording is none that was missed and none that was held: every number is given as least..most, and so is a time by the readers' own `uncertainty_ms`. Each verdict is reached at both ends, the door at its worst and at its best. Where the ends differ it's "not known: a gap" or "not known: the marks' own error"; only a time that is held as read, and could be later by no more than that error, says so and is held.

**Bars, the PM's, before any of these hours:**
1. where a friend would act, no kind less often known, nor known or thought of later, than in the hour before
2. acted on: of the moments a friend would act on, at least as many as before, of 100
What falls short is held against the lot, as the two hours have other moments in them: the moments of both dealt out anew to the two sides. **MISSED** if so much less comes in at most 5 of 100 deals, else "less, and it may be chance". *With 23 moments a side a lamp that acts on half as many is MISSED in 59 of 100 hours only (Reviewer 6): one pair can show a loss, and never that there is none. Give both pairs, `--before` and `--door` twice, for that.* A kind with fewer than eight on either side says only its numbers.
3. shown, no bar: of the moments a friend would leave alone, how many it did something at; that should fall
*It can't say* whether what it did had to do with the moment: that's for Results' linked column and the readers of `would_a_friend.py`.

`--starts FILE FROM TO --bus ...` writes Results' `starts.csv` of an hour instead, `act_id,start_ms`: all it began by itself, and what began in the 20 s before and after, for the edges."""
import argparse
import bisect
import collections
import csv
import datetime
import os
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
WITHIN_MS, EDGE_MS, NEVER, DEALS, FEW = 15_000, 20_000, 10**12, 4_000, 8
FRIEND = ("act", "might", "no")
KINDS = tuple("object arrival departure look health laugh talk touch sound wait other".split())
# Each but the first two and the last is (at its best, as read, at its worst); as read is None in a gap.
Moment = collections.namedtuple("Moment", "kind friend known soon thought did turned error")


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


def until(when, at, error, gap):
    """How long until `when`, in ms: at best, as read, at worst."""
    if gap:
        return 0, None, NEVER
    if not when:
        return NEVER, NEVER, NEVER
    late = int(when) - at
    if late < -error:
        raise ValueError("a proof older than its moment")
    return max(0, late - error), max(0, late), max(0, late + error)


def near(began, at, error, gap):
    """Whether something began within 15 s: at best, as read, at worst, wherever in `error` the moment really was."""
    if gap:
        return True, None, False
    # Going through the times the moment may have had: each must have a beginning in the 15 s behind it.
    covered, n = at - error, bisect.bisect_left(began, at - error)
    for start in began[n:]:
        if start - WITHIN_MS > covered or covered > at + error:
            break
        covered = start + 1
    return n < len(began) and began[n] <= at + error + WITHIN_MS, follows(began, at), covered > at + error


def moments(agreed, evidence, began, turned):
    """The moments of one hour that both lists, joined, take in."""
    links = {row["event_id"]: row for row in evidence}
    out = []
    for row in agreed:
        if row["decision"] == "exclude":
            continue
        if row["decision"] != "include":
            raise ValueError(f"moment {row['event_id']}: not settled yet")
        if row["change"] not in KINDS:
            raise ValueError(f"moment {row['event_id']}: its change is none of {', '.join(KINDS)}")
        if row["friend"] not in FRIEND or not row["at_ms"].isdecimal() or not row["uncertainty_ms"].isdecimal() or row["event_id"] not in links:
            raise ValueError(f"moment {row['event_id']}: a friend's word, a time, its uncertainty and its evidence, all four")
        link, at, error = links[row["event_id"]], int(row["at_ms"]), int(row["uncertainty_ms"])
        if link["coverage"] not in ("full", "gap"):
            raise ValueError(f"moment {row['event_id']}: coverage is full or gap")
        gap, ever = link["coverage"] == "gap", bool(link["known_ms"])
        soon, thought = (until(link[name], at, error, gap) for name in ("known_ms", "whole_ms"))
        out.append(Moment(row["change"], row["friend"], (True, None, False) if gap else (ever,) * 3, soon, thought, near(began, at, error, gap), near(sorted(began + turned), at, error, gap), error))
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


def later_on_the_whole(before, door):
    """Each moment of the door's against each of the hour before: in what share it's the later one, over one half. Two that are alike count half.
    The middles alone hardly tell 1 s twenty times from 113 s twenty times: by lot one of the two groups nearly always has most of the late ones (Results)."""
    before = sorted(before)
    return sum(bisect.bisect_left(before, one) + bisect.bisect_right(before, one) for one in door) / (2 * len(before) * len(door)) - 0.5


def later(p):
    return lambda before, door: rank(door, p) - rank(before, p)


BEST, READ, WORST = range(3)


def ends(before, door, worse, gaps_alone=False):
    """The verdict with the door at its best and at its worst."""
    def side(its, end):
        return [one[end] if not gaps_alone or one[READ] is None else one[READ] for one in its]
    return [held(side(before, mine), side(door, its), worse) for mine, its in ((WORST, BEST), (BEST, WORST))]


def verdict(before, door, worse, error_ms, times):
    """(the word, by lot): one that no gap and no error of the marks can turn, or why there is none."""
    good, bad = ends(before, door, worse)
    if good[0] == bad[0]:
        return bad if bad[0] == "held" else good
    good, bad = ends(before, door, worse, gaps_alone=True)
    if good[0] != bad[0]:
        return "not known: a gap", None
    if times and good[0] == "held":
        return f"held, as near as the marks can tell, {error_ms / 1000:.1f} s", None
    return "not known: the marks' own error", None


def shown(ms):
    return "never" if ms >= NEVER else f"{ms / 1000:.0f} s"


def span(low, high):
    return str(low) if low == high else f"{low}..{high}"


def of(its):
    """How many of how many, least..most, and of 100."""
    if not its:
        return "–"
    least, most = sum(one[WORST] for one in its), sum(one[BEST] for one in its)
    return f"{span(least, most)} of {len(its)}, {span(f'{100 * least / len(its):.0f}', f'{100 * most / len(its):.0f}')}"


def middle(its, *ranks):
    return " · ".join(span(*(shown(rank([one[end] for one in its], p)) for end in (BEST, WORST))) for p in ranks) if its else "–"


def over(its, chance):
    if not its or chance is None:
        return "–"
    return span(*(f"{100 * sum(one[end] for one in its) / len(its) - chance:+.0f}" for end in (WORST, BEST)))


def tell(sides):
    """`sides`: {"before" and "door": ([Moment], its chance, the chance with the head's turns)}. Gives {bar: what it says}."""
    print("| moments a friend … | | known | how soon: in the middle · nine in ten | **until a thought had it** | did something within 15 s, of 100 | over chance | … or its head turned | over chance |\n|---|---|---:|---:|---:|---:|---:|---:|---:|")
    for word in FRIEND:
        for side, (its, chance, wide) in sides.items():
            mine = [one for one in its if one.friend == word]
            did, turned = [one.did for one in mine], [one.turned for one in mine]
            cells = (of([one.known for one in mine]), middle([one.soon for one in mine], 50, 90), middle([one.thought for one in mine], 50, 90), of(did), over(did, chance), of(turned), over(turned, wide))
            print(f"| {'would act on' if word == 'act' else 'might act on' if word == 'might' else 'would leave alone'} | {side} | {' | '.join(cells)} |")
    print("\nby chance something of its own begins within 15 s, of 100 seconds with people there: " + " · ".join(f"{side} {chance:.0f}, or its head turns {wide:.0f}" if chance is not None else f"{side} –" for side, (_, chance, wide) in sides.items()))
    print("in a gap of the recording, and so in every least..most: " + " · ".join(f"{side} {sum(one.known[READ] is None for one in its)} of {len(its)}" for side, (its, *_) in sides.items()))
    act = {side: [one for one in its if one.friend == "act"] for side, (its, *_) in sides.items()}
    error = max((one.error for its in act.values() for one in its), default=0)
    nine = later(90)
    bars = (("known", "known", fewer, False), ("known: how soon, in the middle", "soon", later(50), True), ("known: how soon, on the whole", "soon", later_on_the_whole, True), ("known: how soon, nine in ten", "soon", nine, True),
            ("until a thought had it, in the middle", "thought", later(50), True), ("until a thought had it, on the whole", "thought", later_on_the_whole, True), ("until a thought had it, nine in ten", "thought", nine, True), ("acted on", "did", fewer, False))

    def judged(its, bar):
        _, field, worse, times = bar
        before, door = ([getattr(one, field) for one in its[side]] for side in ("before", "door"))
        # Nothing is later than never: where the hour before has it there already, no door could miss it (Reviewer 6).
        if worse is nine and rank([one[BEST] for one in before], 90) >= NEVER:
            return "no verdict: never in the hour before, too", None
        return verdict(before, door, worse, error, times)
    out, lost = {}, []
    print("\n| where a friend would act, by kind | before: known · in the middle · until a thought | door: known · in the middle · until a thought | |\n|---|---:|---:|---|")
    for kind in KINDS:
        its = {side: [one for one in mine if one.kind == kind] for side, mine in act.items()}
        if not any(its.values()):
            continue
        if min(map(len, its.values())) < FEW:
            out[kind] = said = "too few"
        else:
            # Each kind by all that the whole goes by, but for what was done: one that comes sooner would else make up for one that comes later (Results).
            words = {bar[0]: judged(its, bar)[0] for bar in bars[:-1]}
            none = [name for name, word in words.items() if word.startswith("no verdict")]
            open_ = {name: word for name, word in words.items() if name not in none and not word.startswith("held")}
            missed = [name for name, word in open_.items() if word == "MISSED"]
            out[kind] = "MISSED" if missed else next(iter(open_.values()), "held")
            said = f"**MISSED**: {'; '.join(missed)}" if missed else "; ".join(f"{name}: {word}" for name, word in open_.items()) or "held"
            said += "".join(f"; {name}: {words[name]}" for name in none)
            lost += [kind] if missed else []
        print(f"| {kind} | {' | '.join(' · '.join((of([one.known for one in mine]), middle([one.soon for one in mine], 50), middle([one.thought for one in mine], 50))) for mine in its.values())} | {said} |")
    if lost:
        print(f"\n**A loss in {', '.join(lost)}, whatever the lines below say of all kinds together.**")
    print()
    if min(map(len, act.values())) < FEW:
        print("fewer than eight moments that a friend would act on, on a side: no verdict")
        return {**out, **{bar[0]: "too few" for bar in bars}}
    # By kind most are too few, so all of them together as well.
    for bar in bars:
        out[bar[0]], chance = judged(act, bar)
        print(f"- {bar[0]}: **{out[bar[0]]}**" + (f" (as much by lot in {100 * chance:.0f} of 100)" if chance is not None else ""))
    print("\nOne pair of hours can show a loss, and never that there is none: anything but MISSED is for both pairs together to say.")
    return out


def test():
    base = 1_800_000_000_000
    line = {"event_id": "0", "decision": "include", "change": "laugh", "friend": "act", "at_ms": str(base), "uncertainty_ms": "500"}
    proof = {"event_id": "0", "known_ms": str(base + 4_000), "whole_ms": str(base + 29_000), "coverage": "full"}
    one = lambda began=(), turned=(), a=None, e=None: moments([{**line, **(a or {})}], [{**proof, **(e or {})}], list(began), list(turned))  # noqa: E731
    yes, no, unsure = (True,) * 3, (False,) * 3, (True, None, False)
    assert one([base + 14_000], [base + 2_000]) == [Moment("laugh", "act", yes, (3_500, 4_000, 4_500), (28_500, 29_000, 29_500), yes, yes, 500)]
    assert one([], [base + 2_000])[0][5:7] == (no, yes) and one(a={"decision": "exclude"}) == []
    assert one(e={"known_ms": "", "whole_ms": ""})[0][2:5] == (no, (NEVER,) * 3, (NEVER,) * 3)
    assert one([base + 1_000], e={"coverage": "gap"})[0][2:7] == (unsure, (0, None, NEVER), (0, None, NEVER), unsure, unsure)
    # At the edge of the 15 s, and just at the moment itself, the marks' own error decides; two beginnings can cover each other.
    assert one([base + 15_000])[0].did == (True, True, False) and one([base + 15_300])[0].did == (True, False, False) and one([base])[0].did == (True, True, False)
    assert one([base, base + 9_000])[0].did == yes and one([base + 15_501])[0].did == no and one([base - 501])[0].did == no
    for a, e in (({"friend": ""}, {}), ({"at_ms": "soon"}, {}), ({"uncertainty_ms": ""}, {}), ({"event_id": "77"}, {}), ({"decision": "unresolved"}, {}), ({"change": "laugh: at a joke of Mia's"}, {}), ({}, {"coverage": ""}), ({}, {"known_ms": str(base - 501)})):
        try:
            one(a=a, e=e)
        except ValueError as why:
            assert "Mia" not in str(why)
            continue
        raise AssertionError((a, e))
    # Every place the moment may have had, tried one by one, says the same as `near`.
    draw = random.Random(5)
    for _ in range(300):
        began, error = sorted(draw.randrange(0, 60) * 1_000 + draw.randrange(3) for _ in range(draw.randrange(5))), draw.choice((0, 3, 40))
        at = draw.choice([*began, 30_000]) - draw.choice((0, 15_000, 7_000)) + draw.randrange(-4, 5)
        each = [follows(began, at + by) for by in range(-error, error + 1)]
        assert near(began, at, error, False) == (any(each), follows(began, at), all(each)), (began, at, error)
    told = [(1, "act/request", {"id": "a-1", "from": "attention"}), (2, "act/request", {"id": "e-1", "from": "expression"}), (3, "act/progress", {"id": "e-1", "status": "started"}), (5, "act/progress", {"id": "a-1", "status": "started"}), (9, "act/progress", {"id": "a-1", "status": "done"})]
    assert turns(told) == [5]
    # Something begins each 40 s: a second out of the 15 before each is followed by it, 16 of 40.
    seconds = [base + s * 1_000 for s in range(3_600)]
    assert round(by_chance([base + s * 1_000 for s in range(0, 3_601, 40)], seconds)) == 40 and by_chance([], seconds) == 0 and by_chance([], []) is None

    def side(thought_ms=1_000, did=6, many=20, missed=0, gaps=0, known_ms=300, error=0, edge=0):
        """`many` moments a friend would act on: `missed` never known, `gaps` not recorded, `edge` acted on just at the 15 s, else of ten `did` with something done; as many that they'd leave alone."""
        some = []
        for n in range(many):
            gap, never, acted = n < gaps, n < missed, n % 10 < did
            time = lambda ms: (0, None, NEVER) if gap else (NEVER,) * 3 if never else (max(0, ms - error), ms, ms + error)  # noqa: E731,B023
            done = unsure if gap else (True, True, False) if n < edge else (acted,) * 3
            some.append(Moment(KINDS[n % 2], "act", unsure if gap else (not never,) * 3, time(known_ms + n), time(thought_ms + n * 100), done, done, error))
        return some + [Moment("talk", "no", yes, (300,) * 3, (900,) * 3, (n % 10 < 3,) * 3, yes, error) for n in range(many)], 30.0, 60.0
    late, slow, often = "until a thought had it, in the middle", "until a thought had it, nine in ten", "acted on"
    assert set(tell({"before": side(), "door": side()}).values()) == {"held"}
    # The door this was made for: its senses have all at once, and its thinking comes after 113 s (Reviewer 6).
    door = tell({"before": side(), "door": side(113_000)})
    assert door["known"] == door["known: how soon, in the middle"] == door[often] == "held" and door[late] == door[slow] == door["object"] == "MISSED", door
    lost = tell({"before": side(), "door": side(did=1, missed=8)})
    assert lost["known"] == lost[often] == lost[slow] == "MISSED", lost
    assert tell({"before": side(), "door": side(did=5)})[often] == "less, and it may be chance"
    # Results' case: twelve of twenty in a gap, or acted on just at the edge. Nothing is "held" by leaving them out.
    gaps = tell({"before": side(did=10), "door": side(did=10, gaps=12)})
    assert {gaps[name] for name in ("known", "known: how soon, in the middle", late, slow, often)} == {"not known: a gap"}, gaps
    assert tell({"before": side(did=10), "door": side(did=10, edge=20, error=500)})[often] == "not known: the marks' own error"
    # A loss so large that no gap can turn it is still one; and an error of the marks alone makes no loss of two hours alike.
    assert tell({"before": side(), "door": side(113_000, gaps=2)})[late] == "MISSED"
    alike = tell({"before": side(error=500), "door": side(error=500)})
    assert alike[late] == "held, as near as the marks can tell, 0.5 s" and alike["known"] == alike[often] == "held", alike
    # Three of twenty never thought of in the hour before: nine in ten says nothing then, and the whole still does.
    never = tell({"before": side(missed=3), "door": side(113_000, missed=3)})
    assert never[slow].startswith("no verdict") and never[late] == never["until a thought had it, on the whole"] == "MISSED", never
    # All of one time on either side, as Results tried it.
    assert held([1_000] * 20, [113_000] * 20, later_on_the_whole)[0] == "MISSED" and later_on_the_whole([1, 2], [1, 2]) == 0 and later_on_the_whole([1, 2], [3, NEVER]) == 0.5
    # Looks that come later and arrivals that come sooner by just as much: all kinds together see nothing, the kind does (Results).
    def two(looks, arrivals):
        some = [("look", 1_000)] * (20 - looks) + [("look", 113_000)] * looks + [("arrival", 1_000)] * (20 - arrivals) + [("arrival", 113_000)] * arrivals
        return [Moment(kind, "act", yes, (200,) * 3, (ms,) * 3, yes, yes, 0) for kind, ms in some], 30.0, 60.0
    swapped = tell({"before": two(0, 9), "door": two(9, 0)})
    assert swapped["look"] == "MISSED" and swapped["arrival"] == "held" and swapped["until a thought had it, on the whole"] == "held", swapped
    few = tell({"before": side(many=6), "door": side()})
    assert few["known"] == few["object"] == "too few", few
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
    given.add_argument("--starts", nargs=3, metavar=("FILE", "FROM", "TO"))
    given.add_argument("--bus", nargs="+")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.bus or not (given.starts or given.before and given.door):
        sys.exit("--before and --door, each with its two sheets and its hour, or --starts; and --bus")
    ms = lambda text: int(datetime.datetime.fromisoformat(text).replace(tzinfo=ZONE).timestamp() * 1000)  # noqa: E731
    hours = [(name, *paths, ms(begin), ms(end)) for name in ("before", "door") for *paths, begin, end in getattr(given, name)]
    if given.starts:
        hours = [("starts", None, None, ms(given.starts[1]), ms(given.starts[2]))]
    reader = lost_remarks.real_talk
    reader.WANTED = TOPICS
    told = sorted((hour_.placed(row) for file in given.bus for row in reader.rows(file) if any(begin - EDGE_MS <= row[0] < end + EDGE_MS for *_, begin, end in hours)), key=lambda row: row[0])
    began = [at for at, _, _ in friend_.doings(told)]
    turned = turns(told)
    sides = {"before": [[], []], "door": [[], []]}
    for name, agreed, evidence, begin, end in hours:
        missing = [topic for topic in ("world/state", "act/request", "thought/step") if not any(topic == row[1] and begin <= row[0] < end for row in told)]
        if missing:
            sys.exit(f"NOTHING READ of {', '.join(missing)} for {name}: is the bus of that time among the files?")
        if given.starts:
            with open(given.starts[0], "x", newline="", encoding="utf-8") as file:
                csv.writer(file).writerows([("act_id", "start_ms"), *enumerate(began, 1)])
            os.chmod(given.starts[0], 0o600)
            return print(f"{len(began)} beginnings written, {sum(begin <= at < end for at in began)} of them in the hour itself")
        try:
            lists = sheet(agreed, ("event_id", "decision", "change", "friend", "at_ms", "uncertainty_ms")), sheet(evidence, ("event_id", "known_ms", "whole_ms", "coverage"))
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
