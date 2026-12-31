#!/usr/bin/env python3
"""Whether a skill fits is asked 160 times an hour among people, and 158 of them bring nothing (the PM, 8246635975 on #13331). Which reasons to ask may go, so that some 20 are left and no skill is lost?
No model is asked, no word is printed but the names of skills, nothing is written. The replay is `a_skill_by_its_own.py`'s: a pick counts as kept if that way asks then, as late if with its next question, that skill still on offer.

    python3 -B fewer_skill_questions.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM        RECORD: the folder with `day.*.jsonl`
    python3 -B fewer_skill_questions.py --test

Three things stand first in each way, as they're built or decided: a question let go for a changed fact, or as something happened, comes to its end, where the next was asked within five seconds (`31c00b5568` does the first of the two); and **a
skill that was picked and is picked again within ten minutes is one pick and not two:** what others talked over is kept for its gap now (`ecb799f106`), and it's the first of them that must not be lost.
- **others' lines:** what people say to each other, on the phone or to a pet is no reason. What somebody says to themselves is one, and what is said to the lamp.
- **nor who is in view:** a face more or less, alone or not, somebody here: no reason by itself. That somebody has *come* or gone is one.
- **an event or the offer:** only what happened, a line for it or to themselves, or another offer. No fact.
- **the offer or a line:** what happened isn't one either.
- **the offer alone:** a skill has become possible that wasn't, by its maker's own numbers.

**Bars, set on 31 December, 13:41, before any run:** a way is worth building if it asks at most 1 in 4 times as often as today, and of the picks at most 1 in 20 comes over a minute late or not at all, and no skill loses all of its own. Under twenty picks: no
verdict. *What it can't say:* whether a question asked later is answered the same."""
import argparse, collections, datetime, sys  # noqa: E401

import a_skill_by_its_own as own
import why_a_skill_again as again
from with_me import ZONE

VIEW = {"fact: who is in view", "fact: alone in view or not", "fact: somebody here"}
GONE = own.TIME, own.NOTHING, own.SLIGHT
AGAIN_MS, LET = 600_000, ("over_facts_changed", "over_it_happened")
LINES = {"a line for it", "a line to themselves", "a line, for whom isn't told"}
WAYS = {"with those two alone": lambda why: True,
        "time and slight things": lambda why: why - {*GONE},
        "others' lines": lambda why: why - {*GONE, "a line not for it"},
        "nor who is in view": lambda why: why - {*GONE, "a line not for it", *VIEW},
        "an event or the offer": lambda why: {one for one in why if one == again.OFFER or one in LINES or one.startswith("event ")},
        "the offer or a line": lambda why: why & {again.OFFER, *LINES},
        "the offer alone": lambda why: why & {again.OFFER}}


def to_their_end(found):
    """The questions without those let go for what the next one, at most five seconds behind, was asked with."""
    return [one for one, after in zip(found, [*found[1:], None])
            if not (one[2] == again.LET_GO and one[3] in LET and after and after[0] - one[0] <= own.AT_ONCE_MS)]


def once_each(found):
    """The same, where a skill picked again within ten minutes of its last pick is none: it's kept, or was said."""
    last, out = {}, []
    for at, state, how, skill in found:
        if how == again.PICK:
            anew = at - last.get(skill, -AGAIN_MS) >= AGAIN_MS
            last[skill] = at
            how, skill = (how, skill) if anew else (again.NONE, None)
        out.append((at, state, how, skill))
    return out


def show(found, hours):
    left = once_each(to_their_end(found))
    picks = sum(how == again.PICK for _, _, how, _ in left)
    print(f"{len(found)} questions in {hours:.1f} h, {len(found) / hours:.0f} an hour; {sum(one[2] == again.PICK for one in found)} picks, {picks} once each\n")
    print("| asked for | an hour | of today's | picks at once | up to a minute late | later | lost | |\n|---|---:|---:|---:|---:|---:|---:|---|")
    said, tells = {}, []
    for name, way in WAYS.items():
        asks, _, late = own.replay(left, way)
        some = [ms for _, ms in late if ms is not None]
        bad = [(skill, ms) for skill, ms in late if ms is None or ms > own.MINUTE_MS]
        of = collections.Counter(skill for skill, _ in late)
        whole = [skill for skill, n in collections.Counter(skill for skill, _ in bad).items() if n == of[skill]]
        said[name] = "no verdict" if picks < own.FEW else "HELD" if 4 * asks <= len(found) and 20 * len(bad) <= len(late) and not whole else "missed"
        print(f"| {name} | {asks / hours:.0f} | {100 * asks / len(found):.0f} % | {sum(ms == 0 for ms in some)} | {sum(0 < ms <= own.MINUTE_MS for ms in some)} | {sum(ms > own.MINUTE_MS for ms in some)} | {sum(ms is None for _, ms in late)} | {said[name]} |")
        if bad:
            tells.append(f"- {name}: " + " · ".join(f"{skill} {'lost' if ms is None else f'{ms / 1000:.0f} s'}" for skill, ms in bad) + (f" *(all of {', '.join(sorted(whole))})*" if whole else ""))
    print("\nlate or lost:\n" + "\n".join(tells or ["- none"]))
    print("\npicks once each: " + " · ".join(f"{skill} {n}" for skill, n in collections.Counter(skill for _, _, how, skill in left if how == again.PICK).most_common()))
    print("\nwhat had newly come as a skill was picked, since the last question: " + " · ".join(f"{one} {n}" for one, n in collections.Counter(one for before, now in zip(left, left[1:]) if now[2] == again.PICK for one in again.why(before[1], now[1])).most_common()))
    return said


def test():
    state = lambda *entries, on="a b", more="": (frozenset(on.split()), *again.read("Now:\n" + more + "\nJust now, oldest first:\n" + "".join(f"  - {ago} s ago, {what}\n" for ago, what in entries), 1_000_000))
    none, other, pat = state(), state((1, 'said to somebody else: "x"')), state((1, "touch (head)"))
    N, P, L = again.NONE, again.PICK, again.LET_GO
    assert again.why(none, other) == {"a line not for it"} and again.why(none, state((1, 'they spoke to themselves: "x"'))) == {"a line to themselves"}
    # Two let go within five seconds are one question with the third; a late one stays.
    assert len(to_their_end([(0, none, L, LET[0]), (4_000, pat, L, LET[1]), (6_000, pat, N, None)])) == 1
    assert len(to_their_end([(0, none, L, LET[0]), (9_000, pat, N, None)])) == 2 and len(to_their_end([(0, none, L, "over_somebody_spoke"), (1_000, pat, N, None)])) == 2
    # Thought of anew each minute, it's one pick; behind ten minutes of none, another.
    minutes = [(at * 60_000, none, P, "a") for at in (0, 1, 9, 18, 30)]
    assert [how for _, _, how, _ in once_each(minutes)] == [P, N, N, N, P]
    # A line of others, then a pick with nothing else new: the ways without others' lines find it with the next event only, or never.
    found = [(0, none, N, None), (10_000, other, P, "a"), (200_000, state((1, "touch (head)"), (190, 'said to somebody else: "x"')), N, None)]
    late = {name: own.replay(found, way)[2] for name, way in WAYS.items()}
    assert late["time and slight things"] == [("a", 0)] and late["others' lines"] == [("a", 190_000)] and late["the offer or a line"] == [("a", None)]
    # A new offer is a reason in every way.
    assert all(own.replay([(0, none, N, None), (1_000, state(on="a b c"), P, "c")], way)[::2] == (2, [("c", 0)]) for way in WAYS.values())
    offers = [(at * 60_000, state(on=f"a {at % 2}") if at % 5 == 0 else state((1, 'said to somebody else: "x"'), on=f"a {at // 5 * 5 % 2}"), P if at % 15 == 0 else N, "a" if at % 15 == 0 else None) for at in range(600)]
    said = show(offers, 10)
    assert said["others' lines"] == said["the offer alone"] == "HELD" and said["with those two alone"] == "missed", said
    assert set(show(offers[:60], 1).values()) == {"no verdict"}


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("test: green")
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    found = own.asked(given.record, ms(given.begin), ms(given.to))
    if not found:
        sys.exit("NOTHING READ: no such question in that time")
    show(found, (ms(given.to) - ms(given.begin)) / 3_600_000)


if __name__ == "__main__":
    main()
