#!/usr/bin/env python3
"""Of the questions whether a skill fits, 94 in 100 are answered "none" (the PM, 8242209749 on #13331). Which needn't have been asked, and which skill would have begun later, had they not been?
No model is asked, no word is printed but the names of skills, nothing is written.

    python3 -B a_skill_by_its_own.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM        RECORD: the folder with `day.*.jsonl`
    python3 -B a_skill_by_its_own.py --test

**A replay of the same questions.** In each way one is asked only where a reason of that way has come *since the last one that was asked in it*, not since the last one there was. What has changed is read off the lamp's own words for both moments
(`why_a_skill_again.py`): the skills on offer, what is told as happened, and which facts read otherwise, all numbers and times taken off.
- **as today**
- **time alone asks nothing:** a minute more at the desk is no reason. How long somebody must have sat, how stuffy it must be, how long ago the last one was: each skill has its own numbers for that (`starts`), and once they're met it's *on offer*, and that is a reason.
- **nor does nothing that is told:** the two moments read the same but for times: somebody's place in the picture, or an entry of the lamp's own.
- **nor does a slight thing:** a turned head, a face that came and went, that they talk or have paused.
- **only its own:** the offer has changed, or something was said, or they did something (`EVENTS`). Facts alone are no reason.
**A pick isn't lost by it but late:** it's held to come with the next question that way asks, if it is asked with that skill still on offer; how much later stands by its name. Is there none till the end of the stretch, it is lost.
**What it can't say:** whether a question asked at another moment says the same, as one and the same moment asked five times gave the same skill 36 times in 175 (30 December, #13196). So a pick kept is one that could have come, and none that must.

**Let to its end:** a question that is out when a fact changes is let go today, and the next is asked at once. Let it come to its end instead: a "none" stands, and what has changed is asked about behind the next thought, as any change; a pick is held against the
facts as they are by then, and only that one is asked again. In the replay the one asked within five seconds of such a letting go is spared, and a pick of it is held to come with the next one. *The most that can be late:* the one that was let go might have picked it itself.
**Its bars, set on 31 December, 10:18, with 141 of 607 let go that way known and nothing of this row:** it spares at least 15 of 100 questions, and at most 1 in 10 picks comes over a minute late or not at all.

**Bars, set on 31 December, 9:50, before any run:** a way is worth building if it asks at most two thirds as often as today, and of the picks at most 1 in 10 is lost or over a minute late. Under twenty picks: no verdict."""
import argparse, collections, datetime, json, pathlib, re, sys, tempfile  # noqa: E401

import why_a_skill_again as again
from with_me import ZONE, told, of, rows

again.FACTS += [("In view (", "who is in view"), ("Nobody is in view", "who is in view"), ("You have seen no face", "who is in view"), ("They are talking with you", "a talk with it"), ("Your light now", "its light"), ("Your last move", "its own body"),
                ("Nothing is pushing", "a hand on it")]
# The lamp's own light is told and is no change (`Stream::changed`). In the print of 9:57 it stood as one, in 111 of 386: this script's fault, not the lamp's.
again.THEIR_OWN |= {"a talk with it", "its light"}
TIME, NOTHING, SLIGHT, MINUTE_MS, FEW = again.MINUTE, again.NOTHING, "a slight event", 60_000, 20
WAYS = {"as today": lambda why: True,
        "time alone asks nothing": lambda why: why - {TIME},
        "nor does nothing that is told": lambda why: why - {TIME, NOTHING},
        "nor does a slight thing": lambda why: why - {TIME, NOTHING, SLIGHT},
        "only its own: the offer, words, what they did": lambda why: {one for one in why if one == again.OFFER or one.startswith(("event ", "a line"))}}


def second(messages):
    """(skill, its kinds) of the second question under the same id, asked once a skill is picked: which of its kinds, or the job for one that is a page (`fits-step.md`, `Fitting::chosen`)."""
    words = messages[0] or "" if messages else ""
    name = re.search(r"one of your skills, ([a-z0-9-]+)[:.]", words)
    kinds = re.search(r"^It comes in these kinds: (.+?)\. You are told", words, re.M)
    return name and (name[1], kinds[1].lower().split(", ") if kinds else None)


def asked(folder, since, until):
    """[(ms, (offered, entries, facts), what came of it, the skill)] of each question that was answered, in order.
    A skill with several kinds is answered in two: the one answer in the record is then the kind ("stretch") and names no skill, which the second question does."""
    parts, waits, kind_of, out = {}, {}, {}, []
    for row in rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
            continue
        facts, name = row.get("facts") or {}, row.get("id")
        if row.get("what") == "asked" and facts.get("cause") == "skills" and since <= row["at_ms"] < until:
            each = [told(one.get("content"), parts) for one in of(row, "words", "messages") or []]
            if len(each) >= 2 and None not in each:
                offered = frozenset(re.findall(r"^- ([a-z0-9-]+): ", each[0], re.M))
                waits[name] = (row["at_ms"], (offered, *again.read(each[-1], row["at_ms"])))
        elif row.get("what") == "asked" and facts.get("round") == 2 and name in waits:
            if of_it := second([told(one.get("content"), parts) for one in of(row, "words", "messages") or []]):
                kind_of[name] = of_it
        elif row.get("what") == "answered" and name in waits:
            at, state = waits.pop(name)
            skill, kinds = kind_of.pop(name, (None, None))
            text = (of(row, "words", "text") or "").strip().lower()
            if facts.get("ended") != "whole":
                out.append((at, state, again.LET_GO, f"{facts.get('ended')}: {facts.get('why') or facts.get('failed') or '-'}" if facts.get("ended") == "failed" else facts.get("ended")))
                continue
            pick = re.match(r"[^a-z0-9]*([a-z0-9_-]+)", text)
            word = pick[1] if pick else None
            pick = (skill if kinds is None or word in kinds else None) if skill else word if word in state[0] else None
            out.append((at, state, again.PICK if pick else again.NONE, pick))
    return sorted(out, key=lambda one: one[0])


def replay(found, way):
    """(how many it asks, how many a "none" behind a "none" it spares, [(skill, ms later or None)])"""
    last, asks, spared, late, waits, before = None, 0, 0, [], [], None
    for at, state, how, skill in found:
        goes = last is None or bool(way(again.why(last, state)))
        if goes:
            asks, last = asks + 1, state
            late += [(name, at - since) for since, name in waits if name in state[0]]
            # Not on offer any more: another part of the day.
            late += [(name, None) for _, name in waits if name not in state[0]]
            waits = []
            if skill and how == again.PICK:
                late.append((skill, 0))
        else:
            spared += how == before == again.NONE
            if how == again.PICK and skill not in [name for _, name in waits]:
                waits.append((at, skill))
        before = how
    return asks, spared, late + [(name, None) for _, name in waits]


CHANGED, AT_ONCE_MS = "over_facts_changed", 5_000


def to_its_end(found):
    """(how many are asked, which facts read otherwise in the one asked behind it, [(skill, ms later or None)]) where a changed fact lets none go."""
    asks, facts, late, waits, open_since = 0, collections.Counter(), [], [], None
    for n, (at, state, how, skill) in enumerate(found):
        if open_since is not None and at - open_since <= AT_ONCE_MS:
            before = found[n - 1][1]
            for one in again.why(before, state):
                facts[one] += 1
            if how == again.PICK:
                waits.append((at, skill))
            # That one was let go in its turn, for the same: it was never asked, so the next isn't either.
            open_since = at if how == again.LET_GO and skill == CHANGED else None
            continue
        asks += 1
        late += [(name, at - since if name in state[0] else None) for since, name in waits]
        waits = []
        if how == again.PICK:
            late.append((skill, 0))
        open_since = at if how == again.LET_GO and skill == CHANGED else None
    return asks, facts, late + [(name, None) for _, name in waits]


def show(found, hours):
    whole = [one for one in found if one[2] != again.LET_GO]
    came = collections.Counter(how for _, _, how, _ in found)
    print(f"{len(found)} questions in {60 * hours:.0f} min, {len(found) / hours:.0f} an hour: " + " · ".join(f"{how} {n}" for how, n in came.most_common()))
    twice = [(a, b) for a, b in zip(whole, whole[1:]) if a[2] == b[2] == again.NONE]
    reasons = collections.Counter(one for a, b in twice for one in again.why(a[1], b[1]))
    alone = collections.Counter(min(why) for a, b in twice if len(why := again.why(a[1], b[1])) == 1)
    print(f"\na \"none\" right behind a \"none\": {len(twice)}. What had changed between the two:\n\n| | among others | it alone |\n|---|---:|---:|")
    for one, n in reasons.most_common():
        print(f"| {one} | {n} | {alone[one]} |")
    gone = collections.defaultdict(list)
    for (at, _, how, why), after in zip(found, found[1:]):
        if how == again.LET_GO:
            gone[str(why).split(":")[0]].append(after[0] - at)
    if gone:
        print("\n| let go before it had an answer, why | how often | the next was asked within 5 s of it |\n|---|---:|---:|")
        for why, next_ in sorted(gone.items(), key=lambda one: -len(one[1])):
            print(f"| {why} | {len(next_)} | {sum(ms <= 5_000 for ms in next_)} |")
    base, picks = len(found), came[again.PICK]
    print("\n| asked only where there is a reason: | an hour | of today's | a \"none\" behind a \"none\" spared | picks at once | up to a minute late | later | lost |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    asks, facts, late = to_its_end(found)
    bad = sum(ms is None or ms > MINUTE_MS for _, ms in late)
    end = f"\n**let to its end when a fact changes:** {asks / hours:.0f} an hour, {100 * asks / base:.0f} % of today's; of {len(late)} picks {bad} over a minute late or lost" + "".join(f" · {skill} {'lost' if ms is None else f'{ms / 1000:.0f} s'}" for skill, ms in late if ms != 0)
    end += (": " + ("HELD" if 100 * asks <= 85 * base and 10 * bad <= len(late) else "missed")) if picks >= FEW else ""
    end += "\nwhat read otherwise in the one asked behind it: " + (" · ".join(f"{one} {n}" for one, n in facts.most_common()) or "none")
    names = {}
    for name, way in WAYS.items():
        asks, spared, late = replay(found, way)
        some = [ms for _, ms in late if ms is not None]
        print(f"| {name} | {asks / hours:.0f} | {100 * asks / base:.0f} % | {spared} | {sum(ms == 0 for ms in some)} | {sum(0 < ms <= MINUTE_MS for ms in some)} | {sum(ms > MINUTE_MS for ms in some)} | {sum(ms is None for _, ms in late)} |")
        names[name] = late
    for name, late in names.items():
        by = collections.defaultdict(list)
        for skill, ms in late:
            if ms != 0:
                by[skill].append("lost" if ms is None else f"{ms / 1000:.0f} s")
        if by:
            print(f"\n{name}: " + " · ".join(f"{skill} {', '.join(each)}" for skill, each in sorted(by.items())))
    print(end)
    print(f"\n{picks} picks" + (f": under {FEW}, so no verdict by this stretch" if picks < FEW else ""))
    for name, late in list(names.items())[1:]:
        bad, asks = sum(ms is None or ms > MINUTE_MS for _, ms in late), replay(found, WAYS[name])[0]
        if picks >= FEW:
            print(f"- {name}: {'HELD' if 3 * asks <= 2 * base and 10 * bad <= len(late) else 'missed'} ({100 * asks / base:.0f} % of the questions, {bad} of {len(late)} picks lost or over a minute late)")


def test():
    offer = frozenset({"stand-up", "sip-of-water"})
    state = lambda sat, *entries, on=offer, view="In view (left): Ana, for 3 s.": (on, *again.read("Now:\n" + view + f"\nSomeone has been sitting at the desk for {sat} min.\nJust now, oldest first:\n" + "".join(f"  - {ago} s ago, {what}\n" for ago, what in entries), 1_000_000))
    a, b = state(40), state(41)
    assert again.why(a, b) == {TIME} and again.why(a, state(40, (1, "facing (f)"))) == {SLIGHT} and again.why(a, a) == {NOTHING}
    assert again.why(a, state(40, view="In view (left): Ben, for 3 s.")) == {"fact: who is in view"}
    assert again.why(a, state(40, view="In view (left): Ana, for 9 s.")) == {TIME}
    assert again.why(a, state(41, on=offer | {"posture"})) == {again.OFFER}
    pat = state(43, (1, "touch (head)"))
    N, P = again.NONE, again.PICK
    # A minute more, a minute more and a pick, then a pat: the pick comes with the pat, 20 s late.
    found = [(0, a, N, None), (60_000, b, N, None), (120_000, state(42), P, "stand-up"), (140_000, pat, N, None)]
    assert replay(found, WAYS["as today"]) == (4, 0, [("stand-up", 0)])
    assert replay(found, WAYS["time alone asks nothing"]) == (2, 1, [("stand-up", 20_000)])
    # Nothing more comes: lost. And no longer on offer as the next is asked: lost too.
    assert replay(found[:3], WAYS["time alone asks nothing"])[2] == [("stand-up", None)]
    gone = state(43, (1, "touch (head)"), on=frozenset({"sip-of-water"}))
    assert replay([*found[:3], (140_000, gone, N, None)], WAYS["time alone asks nothing"])[2] == [("stand-up", None)]
    # A name in view is a reason but for the last way; its numbers met are one in each.
    other = [(0, a, N, None), (9_000, state(40, view="In view (left): Ben, for 3 s."), N, None), (12_000, state(40, view="In view (left): Ben, for 3 s.", on=offer | {"posture"}), P, "posture")]
    assert [replay(other, way)[0] for way in WAYS.values()] == [3, 3, 3, 3, 2]
    # It is held against the last one asked: a head turned, and forty seconds on a pat, is a pat.
    assert replay([(0, a, N, None), (1_000, state(40, (1, "facing (f)")), N, None), (41_000, state(41, (1, "touch (head)")), P, "stand-up")], WAYS["nor does a slight thing"]) == (2, 1, [("stand-up", 0)])
    # One let go is no pick, and why it was stands apart.
    assert replay([(0, a, N, None), (1_000, pat, again.LET_GO, "over_it_happened"), (2_000, pat, N, None)], WAYS["as today"])[2] == []
    # A fact changes twice while one is out, and the third says "stand-up": one question and not three, and the pick comes with the next, 30 s on. Something that happened lets one go as today.
    dark = state(40, view="In view (left): Ben, for 3 s.")
    cut = [(0, a, again.LET_GO, CHANGED), (1_000, dark, again.LET_GO, CHANGED), (2_500, a, P, "stand-up"), (32_500, pat, again.LET_GO, "over_it_happened"), (33_000, pat, N, None)]
    assert to_its_end(cut)[::2] == (3, [("stand-up", 30_000)]) and to_its_end(cut)[1]["fact: who is in view"] == 2
    assert to_its_end([(0, a, again.LET_GO, CHANGED), (9_000, dark, P, "stand-up")])[::2] == (2, [("stand-up", 0)])
    # The lamp's own light is no change.
    lit = "In view (left): Ana, for 3 s.\nYour light now: warm at level "
    assert again.why(state(40, view=lit + "2 of 5"), state(40, view=lit.replace("warm", "red") + "4 of 5")) == {NOTHING}
    show([*found, (150_000, pat, again.LET_GO, "over_it_happened"), (151_000, pat, N, None)], 1)
    # As the lamp writes it: the first question, the second under the same id, and the last answer alone.
    first, day = "Your skills:\n- stand-up: a break\n- ask-page: a page\n- sip-of-water: a sip", []
    kinds = "You are about to use one of your skills, stand-up: a break\n\nIt comes in these kinds: stand_up, stretch, pause. You are told your day so far."
    for n, (then, answer) in enumerate([(None, "none"), (None, "sip-of-water: now"), (kinds, "**stand_up**"), (kinds, "none"), ("You picked one of your skills, ask-page. It reads.", '{"goal": "x"}')]):
        row = lambda what, facts, words: day.append({"what": what, "id": f"r-{n}-fits", "at_ms": n * 1000, "facts": facts, "words": words})
        row("asked", {"cause": "skills", "round": 1}, {"messages": [{"role": "system", "content": first}, {"role": "user", "content": "Now:\n"}]})
        if then:
            row("asked", {"round": 2}, {"messages": [{"role": "system", "content": then}, {"role": "user", "content": "Now:\n"}]})
        row("answered", {"ended": "whole", "round": 1}, {"text": answer})
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        assert [one[3] for one in asked(folder, 0, 9_000)] == [None, "sip-of-water", "stand-up", None, "ask-page"]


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
    found = asked(given.record, ms(given.begin), ms(given.to))
    if not found:
        sys.exit("NOTHING READ: no such question in that time")
    show(found, (ms(given.to) - ms(given.begin)) / 3_600_000)


if __name__ == "__main__":
    main()
