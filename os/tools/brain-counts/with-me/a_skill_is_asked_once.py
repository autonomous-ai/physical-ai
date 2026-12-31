#!/usr/bin/env python3
"""160 times an hour among people the lamp asks whether a skill fits, wanted are 20 (the PM, 8246635975 on #13331, 31 December). What begins each, and how many are left if what is new goes along with the next one?
No model is asked, no word is printed but the names of skills, nothing is written.

    python3 -B a_skill_is_asked_once.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM        RECORD: the folder with `day.*.jsonl`
    python3 -B a_skill_is_asked_once.py --test

**What begins one:** a whole thought that has just come (within a second), one that was let go and is asked anew, or a rest, as others have stopped talking.
**The ways,** each on top of the one before, over the same questions:
- **nothing that changes or happens ends one:** it is answered, and what came meanwhile goes along with the next that is asked anyway. Only words said to the lamp end one, as today. What happens begins a thought of its own, and the question stands behind that.
- **with nobody here, a line for somebody else asks none:** the lamp hears people it has not seen come, and a hint of its own would be for nobody it knows of.
- **a line for somebody else asks none, whoever is here:** to show what that would cost.
**A pick is held to come** with the next question that way asks with its skill on offer, by how much later stands beside it; is there none, it is lost. The same skill again, on offer without a break since it was last picked, is *the same thing again*
(air that stays stuffy) and is told apart: that one has its own mend, which keeps the pick until there is room (`1d54e4986d`).
**What it can't say:** whether a question asked later says the same.

**Bars, set on 31 December, 13:50, before any run:** of the picks that are new at most 1 in 20 is lost or over a minute late. Under twenty of them: no verdict by that stretch."""
import argparse, collections, datetime, json, pathlib, sys, tempfile  # noqa: E401

import why_a_skill_again as again
from a_skill_by_its_own import NOTHING, TIME, asked
from with_me import ZONE, of, rows

SOON_MS, LATE_MS, FEW = 1_000, 60_000, 20
SOFT = {"a line not for it", "a slight event", NOTHING, TIME}
ENDED_BY_NEWS = ("over_it_happened", "over_facts_changed", "moment_over")
THOUGHT, ANEW, REST = "a whole thought", "one let go, asked anew", "a rest in their talk, or else"
WAYS = ("as today", "nothing that changes or happens ends one", "… and with nobody here a line for somebody else asks none", "… and none whoever is here")


def beside(folder, since, until):
    """(when each whole thought came, when each question was let go and why, {when a question was asked: nobody was here})."""
    whole, gone, alone, parts, causes, worlds = [], [], {}, {}, {}, {}
    for row in rows(folder):
        what, name = row.get("what"), str(row.get("id", ""))
        if what == "part":
            parts[row["is"]] = row["text"]
        elif what == "facts":
            worlds[name] = of(row, "words", "world")
        elif what == "asked" and of(row, "facts", "round") in (None, 1):
            causes[name] = of(row, "facts", "cause")
            if causes[name] == "skills" and since <= row["at_ms"] < until:
                here = of(worlds.get(name), "here")
                if isinstance(here, dict) and "part" in here:
                    here = json.loads(parts.get(here["part"]) or "null")
                alone[row["at_ms"]] = of(here, "someone") is False
        elif what == "answered" and name in causes:
            ended = of(row, "facts", "ended")
            if causes[name] == "skills" and ended != "whole":
                gone.append((row["at_ms"], ended))
            elif causes[name] in ("change", "clock") and ended == "whole":
                whole.append(row["at_ms"])
    return whole, gone, alone


def begun(at, whole, gone):
    """What began the question asked at `at`, and why the one before was let go, if that did."""
    near = [why for then, why in gone if 0 <= at - then <= SOON_MS]
    return (ANEW, near[-1]) if near else (THOUGHT if any(0 <= at - then <= SOON_MS for then in whole) else REST, None)


def new_picks(found):
    """The times of the picks that aren't the same thing again."""
    out, since = set(), {}
    for at, state, how, skill in found:
        since = {name: then for name, then in since.items() if name in state[0]}
        if how == again.PICK:
            if skill not in since:
                out.add(at)
            since[skill] = at
    return out


def replay(found, origin, alone, way):
    """(how many it asks, [(skill, ms later or None, new)])"""
    new, last, asks, late, waits = new_picks(found), None, 0, [], []
    for at, state, how, skill in found:
        why = again.why(last, state) if last else {again.OFFER}
        goes = True
        if way >= 1 and origin[at][1] in ENDED_BY_NEWS:
            goes = False
        if (way == 2 and alone.get(at) or way == 3) and why <= SOFT:
            goes = False
        if goes:
            asks, last = asks + 1, state
            late += [(name, at - then if name in state[0] else None, is_new) for then, name, is_new in waits]
            waits = []
        if how == again.PICK:
            if goes:
                late.append((skill, 0, at in new))
            else:
                waits.append((at, skill, at in new))
    return asks, late + [(name, None, is_new) for _, name, is_new in waits]


def show(found, origin, alone, hours):
    came = collections.Counter(how for _, _, how, _ in found)
    new = new_picks(found)
    print(f"{len(found)} questions in {60 * hours:.0f} min, {len(found) / hours:.0f} an hour: " + " · ".join(f"{how} {n}" for how, n in came.most_common()))
    print(f"Nobody here at {sum(map(bool, (alone.get(one[0]) for one in found)))} of them. Of the picks {len(new)} new, {came[again.PICK] - len(new)} the same thing again.")
    print("\n| begun by | questions | none | let go | a skill | nobody here |\n|---|---:|---:|---:|---:|---:|")
    groups = collections.defaultdict(list)
    for one in found:
        kind, why = origin[one[0]]
        groups[f"{kind}: {why}" if why else kind].append(one)
    for name, each in sorted(groups.items(), key=lambda one: -len(one[1])):
        by = collections.Counter(one[2] for one in each)
        print(f"| {name} | {len(each)} | {by[again.NONE]} | {by[again.LET_GO]} | {by[again.PICK]} | {sum(bool(alone.get(one[0])) for one in each)} |")
    print("\n| | an hour | of 100 | new picks at once | within a minute | later | lost | |\n|---|---:|---:|---:|---:|---:|---:|---|")
    told, verdicts = [], []
    for way, name in enumerate(WAYS):
        asks, late = replay(found, origin, alone, way)
        ms = [each for _, each, is_new in late if is_new]
        bad = sum(one is None or one > LATE_MS for one in ms)
        verdicts.append(None if len(ms) < FEW else 20 * bad <= len(ms))
        word = {None: f"no verdict, {len(ms)} new picks", True: "HELD", False: "MISSED"}[verdicts[-1]] if way else ""
        print(f"| {name} | {asks / hours:.0f} | {100 * asks / len(found):.0f} | {ms.count(0)} | {sum(one is not None and 0 < one <= LATE_MS for one in ms)} | {sum(one is not None and one > LATE_MS for one in ms)} | {ms.count(None)} | {word} |")
        some = [f"{skill} {'lost' if one is None else f'{one / 1000:.0f} s'}" for skill, one, is_new in late if is_new and one != 0]
        if some:
            told.append(f"- {name}: " + " · ".join(some))
    print("\n" + "\n".join(told))
    return verdicts


def test():
    offer = frozenset({"stand-up", "stuffy-air"})
    state = lambda *entries, on=offer: (on, *again.read("Now:\nJust now, oldest first:\n" + "".join(f"  - {ago} s ago, {what}\n" for ago, what in entries), 1_000_000))
    N, P, G = again.NONE, again.PICK, again.LET_GO
    other, pat = (1, 'said to somebody else: "x"'), (1, "touch (head)")
    found = [(0, state(), N, None), (10_000, state(pat), G, "over_it_happened"), (12_000, state(pat, (2, "arrived (f)")), P, "stand-up"), (30_000, state(other), N, None),
             (50_000, state((2, 'said to somebody else: "y"')), P, "stuffy-air"), (70_000, state((3, 'said to somebody else: "z"')), P, "stuffy-air"), (90_000, state((1, "touch (head)"), on=frozenset({"stand-up"})), N, None),
             (99_000, state((1, 'they said to you: "x"')), P, "stuffy-air")]
    assert new_picks(found) == {12_000, 50_000, 99_000}, new_picks(found)      # the second is the same air, the third another
    whole, gone, alone = [29_500, 98_800], [(11_900, "over_it_happened")], {30_000: True, 50_000: True, 70_000: False}
    origin = {one[0]: begun(one[0], whole, gone) for one in found}
    assert origin[12_000] == (ANEW, "over_it_happened") and origin[30_000] == (THOUGHT, None) and origin[50_000] == (REST, None)
    assert replay(found, origin, alone, 0) == (8, [("stand-up", 0, True), ("stuffy-air", 0, True), ("stuffy-air", 0, False), ("stuffy-air", 0, True)])
    # The one asked anew falls away, and its pick comes with the next.
    assert replay(found, origin, alone, 1) == (7, [("stand-up", 18_000, True), ("stuffy-air", 0, True), ("stuffy-air", 0, False), ("stuffy-air", 0, True)]), replay(found, origin, alone, 1)
    # Nobody here, and only others' talk since: not asked, unless something else has come too.
    talk = [(0, state(), N, None), (20_000, state(other), N, None), (40_000, state((2, 'said to somebody else: "y"')), P, "stand-up"), (200_000, state(pat), N, None)]
    calm = {one[0]: (THOUGHT, None) for one in talk}
    assert replay(talk, calm, {}, 2) == (4, [("stand-up", 0, True)])
    assert replay(talk, calm, {20_000: True, 40_000: True}, 2) == (2, [("stand-up", 160_000, True)]) == replay(talk, calm, {}, 3)
    assert show(found, origin, alone, 1) == [None] * 4
    # As the lamp writes it: a thought, a question with the world beside it, let go, and the next.
    day = [{"what": "part", "is": "w", "text": '{"someone": false}'}]
    def ask(name, at, cause, world):
        day.extend([{"what": "facts", "id": name, "at_ms": at, "words": {"world": world}},
                    {"what": "asked", "id": name, "at_ms": at, "facts": {"cause": cause, "round": 1}, "words": {"messages": [{"role": "system", "content": "- stand-up: a break"}, {"role": "user", "content": "Now:\n"}]}}])
    back = lambda name, at, ended: day.append({"what": "answered", "id": name, "at_ms": at, "facts": {"ended": ended}, "words": {"text": "none"}})
    ask("r-1", 100, "change", {}), back("r-1", 900, "whole")
    ask("r-1-fits", 910, "skills", {"here": {"part": "w"}}), back("r-1-fits", 2_000, "over_facts_changed")
    ask("r-2-fits", 2_010, "skills", {"here": {"someone": True}}), back("r-2-fits", 4_000, "whole")
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        whole, gone, alone = beside(folder, 0, 9_000)
        assert (whole, gone, alone) == ([900], [(2_000, "over_facts_changed")], {910: True, 2_010: False}), (whole, gone, alone)
        assert [begun(one[0], whole, gone)[0] for one in asked(folder, 0, 9_000)] == [THOUGHT, ANEW]
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    since, until = ms(given.begin), ms(given.to)
    found = asked(given.record, since, until)
    if not found:
        sys.exit("NOTHING READ: no such question in that time")
    whole, gone, alone = beside(given.record, since, until)
    show(found, {one[0]: begun(one[0], whole, gone) for one in found}, alone, (until - since) / 3_600_000)


if __name__ == "__main__":
    main()
