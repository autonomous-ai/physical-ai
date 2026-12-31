#!/usr/bin/env python3
"""A skill is asked about with a thought, and not at each rest in others' talk; and a thought no longer begins by each thing a look has found (the PM, 8248665660 on #13331, 31 December: 300 -> 40 an hour). Which skills come later by it, by how much, and which not at all?
No model is asked, no word is printed but the names of skills, nothing is written.

    python3 -B a_skill_with_the_thought.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM        RECORD: the folder with `day.*.jsonl`
    python3 -B a_skill_with_the_thought.py --test

**The ways,** each on top of the one before, over the stretch's own questions. A question let go for what changed or happened is one with those asked anew for it, a chain; its first runs on to its answer in every way but today's:
- **one behind it:** tonight's (`f3efd54576`): behind the first one more, with all that has come till then. What the chain ended with is taken for that one's answer;
- **none behind it:** what came meanwhile goes with the next question that is asked anyway. **So a skill that was picked in a link asked anew waits for that one.** *Until 15:35 this script took the chain for one question with its last answer: no program can do that, as the first doesn't know what comes;*
- **not at a rest with nobody here:** a question that no thought stood behind waits, where the lamp itself held nobody to be there (`here.someone` false; Radio, 8248806949: in an empty room each line of others begins one);
- **not at a rest, whoever is here:** each such question waits, but one behind something said to themselves;
- **and the finds gathered:** one behind a thought that a look's find or a new place began (`new` in the record) waits as well, for the next thought begun by anything else, or till twelve such have waited: the room a moment has.
- **as `887b0ae9be` has it:** the first of these and the third alone, without the second.
**A new skill** is one not picked in the ten minutes before. For each that a way doesn't ask at its moment: how much later the next question is that has the skill on offer, and whether that one, as it was answered then, named it too. No such question before the stretch ends, or the skill off the list by then: lost.
**What it can't say:** whether the later question would answer as the earlier. *That is what "named it there too" is beside it for; by the dice of 30 December (print 4676) few will.*
**Bar, before any run: 0 lost.** How late is for the PM to weigh: there's no bar for that yet."""
import argparse, collections, datetime, sys, tempfile, json, pathlib  # noqa: E401

import a_skill_is_asked_once as once
import no_skill_is_lost as lost
import why_a_skill_again as again
from a_skill_by_its_own import asked
from with_me import ZONE, of, rows

ROOM, GATHERED = 12, ("looked", "a place")
WAYS = ("as today", "one behind it", "none behind it", "not at a rest with nobody here", "not at a rest, whoever is here", "and the finds gathered", "as `887b0ae9be`: one behind it, none at a rest with nobody here")


def came_of(folder, since):
    """[(when each whole thought came, what was new to it)]"""
    causes, out = {}, []
    for row in rows(folder):
        name = str(row.get("id", ""))
        if row.get("what") == "asked" and of(row, "facts", "cause") in ("change", "clock") and of(row, "facts", "round") in (None, 1):
            causes[name] = of(row, "facts", "new")
        elif row.get("what") == "answered" and name in causes and of(row, "facts", "ended") == "whole" and row["at_ms"] >= since - once.SOON_MS:
            out.append((row["at_ms"], causes.pop(name)))
    return sorted(out, key=lambda one: one[0])


def begun(found, whole, gone):
    """{when a question was asked: (what was new to the thought it stands behind, or None at a rest; whether it's the one before, asked anew)}"""
    out, before = {}, None
    for at, *_ in found:
        why = next((why for then, why in reversed(gone) if 0 <= at - then <= once.SOON_MS), None)
        thought = next((new or "not told" for then, new in reversed(whole) if 0 <= at - then <= once.SOON_MS), None)
        anew = why in once.ENDED_BY_NEWS and before is not None
        # One asked anew stands behind whatever the first stood behind, unless a thought has just come as well.
        out[at] = before = (thought or (before[0] if anew else None), anew and thought is None)
    return out


def to_themselves(found):
    """When a question was asked that has something new in it that they said to themselves."""
    return {this[0] for before, this in zip(found, found[1:]) if "a line to themselves" in again.why(before[1], this[1])}


def play(found, by, way, alone, selves=frozenset(), new=None):
    """(how many it asks, [(skill, ms later or None, whether it was named there too)] of the new ones)"""
    new, asks, waits, late, gathered = lost.new_ones(found) if new is None else new, 0, [], [], 0
    chains = []
    for one in found:
        if way >= 1 and by[one[0]][1] and chains:
            chains[-1].append(one)
        else:
            chains.append([one])
    for each in chains:
        first, what = each[0][0], by[each[0][0]][0]
        gathered += what in GATHERED
        rests = what is None and (4 <= way <= 5 and first not in selves or way in (3, 6) and alone.get(first))
        if not (rests or way == 5 and what in GATHERED and gathered < ROOM):
            asks, gathered = asks + (2 if way in (1, 6) and len(each) > 1 else 1), 0
            _, state, how, skill = each[0]
            late += [(name, first - then, how == again.PICK and skill == name) for then, name in waits if name in state[0]]
            waits = [one for one in waits if one[1] not in state[0]]
            answered = each if way in (0, 1, 6) else each[:1]
        else:
            answered = []
        late += [(one[3], 0, True) for one in answered if one[0] in new]
        waits += [(one[0], one[3]) for one in each[len(answered):] if one[0] in new]
    return asks, late + [(name, None, False) for _, name in waits]


def show(found, by, hours, alone, selves=frozenset()):
    behind = collections.Counter("asked anew" if anew else what or "a rest" for what, anew in by.values())
    print(f"{len(found)} questions in {60 * hours:.0f} min. Behind: " + " · ".join(f"{name} {n}" for name, n in behind.most_common()))
    print("\n| | an hour | new skills at once | later: the middle, the longest | named there too | **lost** | |\n|---|---:|---:|---|---:|---:|---|")
    held, told = [], []
    for way, name in enumerate(WAYS):
        asks, late = play(found, by, way, alone, selves)
        gone, after = [one for one in late if one[1] is None], sorted(one[1] for one in late if one[1])
        held.append(not gone if late else None)
        word = {None: "no verdict, no new skill", True: "HELD", False: "MISSED"}[held[-1]] if way else ""
        print(f"| {name} | {asks / hours:.0f} | {len(late) - len(gone) - len(after)} | " + (f"{len(after)}: {after[len(after) // 2] / 1000:.0f} s, {after[-1] / 1000:.0f} s" if after else "none") + f" | {sum(one[2] for one in late if one[1])} | **{len(gone)}** | {word} |")
        if some := [f"{skill} {'lost' if ms is None else f'{ms / 1000:.0f} s'}" for skill, ms, _ in late if ms != 0]:
            told.append(f"- {name}: " + " · ".join(some))
    print("\n" + "\n".join(told))
    return held


def test():
    N, P, G = again.NONE, again.PICK, again.LET_GO
    offer = lambda *names: (frozenset(names), frozenset(), None)
    both = offer("sip", "air")
    found = [(1_000, both, G, None), (2_000, both, P, "sip"), (20_000, both, P, "air"), (30_000, both, N, None), (40_000, both, P, "air"), (900_000, both, P, "sip"), (950_000, offer("air"), N, None)]
    whole, gone = [(900, "event"), (29_900, "looked"), (39_900, "line"), (949_900, "event")], [(1_900, "over_facts_changed")]
    by = begun(found, whole, gone)
    assert by == {1_000: ("event", False), 2_000: ("event", True), 20_000: (None, False), 30_000: ("looked", False), 40_000: ("line", False), 900_000: (None, False), 950_000: ("event", False)}, by
    assert play(found, by, 0, {})[0] == 7 and play(found, by, 1, {}) == (7, [("sip", 0, True), ("air", 0, True), ("sip", 0, True)]), play(found, by, 1, {})
    # The first knew nothing of what came: its sip goes with the rest's question, and with none at a rest with the find's.
    assert play(found, by, 2, {}) == (6, [("sip", 18_000, False), ("air", 0, True), ("sip", 0, True)]) == play(found, by, 3, {}), play(found, by, 2, {})
    assert play(found, by, 3, {20_000: True}) == (5, [("sip", 28_000, False), ("air", 10_000, False), ("sip", 0, True)]), play(found, by, 3, {20_000: True})
    assert play(found, by, 4, {}) == (4, [("sip", 28_000, False), ("air", 10_000, False), ("sip", None, False)]), play(found, by, 4, {})
    assert play(found, by, 6, {}) == play(found, by, 1, {}) and play(found, by, 6, {20_000: True}) == (6, [("sip", 0, True), ("air", 10_000, False), ("sip", 0, True)]), play(found, by, 6, {20_000: True})
    assert play(found, by, 4, {}, {20_000, 900_000}) == play(found, by, 2, {})
    assert play(found, by, 5, {}) == (3, [("sip", 38_000, False), ("air", 20_000, True), ("sip", None, False)]), play(found, by, 5, {})
    # Twelve finds are a full moment, asked with the twelfth.
    many = [(at * 10_000, both, N, None) for at in range(1, 26)]
    assert play(many, {one[0]: ("looked", False) for one in many}, 5, {})[0] == 2
    assert show(found, by, 1, {}) == [True, True, True, True, False, False, True]
    says = lambda who, at: (both[0], *again.read(f'Now:\nJust now, oldest first:\n  - 1 s ago, {who}: "x"\n', at))
    assert to_themselves([(0, says("said to somebody else", 0), N, None), (5_000, says("they spoke to themselves", 5_000), N, None), (9_000, says("said to somebody else", 9_000), N, None)]) == {5_000}
    day = [{"what": "asked", "id": "r-1", "at_ms": 10, "facts": {"cause": "change", "new": "looked", "round": 1}}, {"what": "answered", "id": "r-1", "at_ms": 90, "facts": {"ended": "whole"}},
           {"what": "asked", "id": "r-2", "at_ms": 100, "facts": {"cause": "change", "new": "event"}}, {"what": "answered", "id": "r-2", "at_ms": 190, "facts": {"ended": "failed"}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        assert came_of(folder, 0) == [(90, "looked")]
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
        sys.exit("NOTHING READ: no question on skills in that time")
    _, gone, alone = once.beside(given.record, since, until)
    show(found, begun(found, came_of(given.record, since), gone), (until - since) / 3_600_000, alone, to_themselves(found))


if __name__ == "__main__":
    main()
