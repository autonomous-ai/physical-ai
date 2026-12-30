#!/usr/bin/env python3
"""Does a skill fit? Half of what the question sends is the day so far, and 97 of 100 letters of that stood in the question before as well (`what_it_is_told.py`, 30 December, #13196). Does it answer any
differently without it? Our Qwen, one question at a time, as the lamp asks it. Prints numbers and names of skills.

    without_the_day.py --test
    without_the_day.py RECORD --day 2026-12-29 --from 08:02 --to 18:00 [--and RECORD 2026-12-30 00:00 13:11] --dry
    …                                                                       some 1,000 questions; env as `the_same_moment.py`

The moments are those of `the_same_moment.py`, with a pick and with a "none". `today` is as it was sent. `without` is the same less all that stands before "Now:". What stays: the wording and its examples, each skill
with when it was last done, what they asked of the lamp, how things are, and what is new since the question before. **`said`** keeps of the day what the lamp said and what they said to it (Reviewer 5): a remark of the thinking's own,
"I've just had one" and "not now" stand there and on no skill's line, so `without` could hold every bar below and still say a thing twice.

**Bars, set before any call** (Quiet, 30 December, 21:13), for each of the two by itself, held against `today`:
- **it doesn't nag:** of the skills it names, those done within the last hour by their own line are no more than with the day. By the toss, as one moment that falls the other way brings up to five at once: which of a moment's two was `today`
  is tossed 2,000 times, and a gap as large in fewer than 5 of 100 is nagging. *That's what the day is for: "what you did already"*
- it names a skill at least two thirds as often as with the day, and at most half as often again
- the answers to one moment agree with each other as well as with the day, 0.1 less at most (`asked_otherwise.agreement`)
- more than 1 in 20 without an answer: no verdict
**Does `said` hold, `without` is let be,** whatever it says: it can't see a remark that would come twice.
Held, it still isn't known whether something in the day would have spoken against a hint, a "not today" that stands nowhere else: two readers look at the picks whose day has a word of the person in it, before a lamp."""
import argparse, collections, datetime, random, re, sys  # noqa: E401

import asked_otherwise as A
import the_same_moment as S
from with_me import ZONE

TIMES, WAYS = 5, ("today", "without", "said")
AGO = re.compile(r"(?:You last did it|Last run|You last asked to start it) (\d+) (s|min|h)\b")


def without(moment):
    """The moment less the day before it; None where there is none to leave out."""
    before, now, after = moment.partition("\nNow:\n")
    return "Now:\n" + after if now and before.strip() else None


def said_alone(moment):
    """The moment with nothing left of its day but what the lamp said and what was said to it, each under its time."""
    if without(moment) is None:
        return None
    before, now, after = moment.partition("\nNow:\n")
    kept, head = [], None
    for line in before.split("\n"):
        if re.match(r"At \d\d:\d\d\b", line):
            head = re.sub(r"(: nothing new.*|:)$", ":", line)
        elif re.match(r"\s+- (?:you said|they said to you|said to you, to stop or to wait)\b", line):
            kept += [head] if head else []
            kept, head = [*kept, line], None
    return ("Your day so far, oldest first:\n" + "\n".join(kept) + "\n" + now if kept else "Now:\n") + after


def by_a_toss(one, other):
    """Of a hundred tosses, for each moment, which of its two counts was `other`'s: in how many is `other` ahead by as much?"""
    gaps = [b - a for a, b in zip(one, other)]
    draw, all_ = random.Random(1), sum(gaps)
    return sum(sum(draw.choice((gap, -gap)) for gap in gaps) >= all_ for _ in range(2_000)) / 20


def lately(page, skill):
    """Whether `skill` was done within the last hour, by its own line on the page."""
    line = next((one for one in page.split("\n") if one.startswith(f"- {skill}: ")), "")
    ago = AGO.search(line)
    return bool(ago) and (ago[2] != "h")


def tell(said, pages, letters):
    """`said`: {way: [answers of each moment]}; `letters`: {way: how many were sent}."""
    print("\n| | answers | without one | names a skill | of 100 | done within the hour | agreement | letters sent, of 100 |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    share, again, kappa, lost = {}, {}, {}, 0
    for way in WAYS:
        whole = [one for answers in said[way] for one in answers if one is not None]
        gone = sum(one is None for answers in said[way] for one in answers)
        lost = max(lost, gone / max(1, gone + len(whole)))
        share[way] = sum(map(bool, whole)) / max(1, len(whole))
        again[way] = [sum(bool(one) and lately(page, one) for one in answers) for page, answers in zip(pages, said[way])]
        kappa[way] = A.agreement(said[way])
        print(f"| {way} | {len(whole)} | {gone} | {sum(map(bool, whole))} | {100 * share[way]:.0f} | {sum(again[way])} | {'all the same' if kappa[way] is None else f'{kappa[way]:.2f}'} | {100 * letters[way] / max(1, letters['today']):.0f} |")
    names = {way: collections.Counter(one for answers in said[way] for one in answers if one) for way in WAYS}
    print("\n" + "\n".join(f"{way}: " + (" · ".join(f"{name} {n}" for name, n in names[way].most_common()) or "none") for way in WAYS))
    if lost > 1 / 20:
        return f"NO VERDICT: {100 * lost:.0f} of 100 without an answer"
    out = {}
    for way in WAYS[1:]:
        missed, toss = [], by_a_toss(again["today"], again[way])
        print(f"{way}: {sum(again[way]) - sum(again['today']):+d} answers name one done within the hour; by a toss as many in {toss:.0f} of 100")
        if toss < 5:
            missed.append("it nags")
        if not share["today"] * 2 / 3 <= share[way] <= share["today"] * 1.5:
            missed.append("it names one too seldom" if share[way] < share["today"] else "it names one too often")
        if (kappa[way] or 0) < (kappa["today"] or 0) - 0.1:
            missed.append("its answers agree less")
        out[way] = "MISSED: " + ", ".join(missed) if missed else "HELD: two readers next"
    return " · ".join(f"{way} {said_}" for way, said_ in out.items())


def test():
    day = 'Your day so far, oldest first:\nAt 09:10 on Tuesday:\n  - you said: "Have a sip?"\n  - your act: light warm (did)\nAt 09:12 on Tuesday, 4 moments alike: nothing new.\nAt 09:14 on Tuesday:\n  - said to you, to stop or to wait: "Not now."\n  - said to somebody else: "x"'
    moment = day + "\n\nNow:\nIt is 10:00.\n"
    assert without(moment) == "Now:\nIt is 10:00.\n" and without("Now:\nIt is 10:00.\n") is None and said_alone("Now:\nx\n") is None
    assert said_alone(moment) == 'Your day so far, oldest first:\nAt 09:10 on Tuesday:\n  - you said: "Have a sip?"\nAt 09:14 on Tuesday:\n  - said to you, to stop or to wait: "Not now."\n\nNow:\nIt is 10:00.\n', said_alone(moment)
    assert said_alone("Your day so far, oldest first:\nAt 09:12 on Tuesday: nothing new.\n\nNow:\nx\n") == "Now:\nx\n"
    page = "skills:\n- sip: a hint. You last did it 12 min ago.\n- stand-up: a hint. You last did it 2 h ago.\n- posture: x. Last run 40 s ago, speech completed.\n- nap: x"
    assert [lately(page, name) for name in ("sip", "stand-up", "posture", "nap", "gone")] == [True, False, True, False, False]
    letters = {"today": 100, "without": 52, "said": 60}
    pages, some = [page] * 40, [["stand-up", "", "", "", "stand-up"]] * 40
    def run(new, was=some):
        both = tell({"today": was, "without": new, "said": was}, pages, letters)
        assert both.endswith("said HELD: two readers next") or "NO VERDICT" in both, both
        return both.split(" · ")[0].removeprefix("without ") if hasattr(str, "removeprefix") else both.split(" · ")[0].replace("without ", "", 1)
    assert run(some) == "HELD: two readers next"
    assert run([["sip", "", "", "", "sip"]] * 40) == "MISSED: it nags"
    # One moment that falls the other way, five answers at once, is no nagging; eight moments of forty are.
    assert run([["sip", "sip", "sip", "sip", "sip"]] + some[1:]) == "HELD: two readers next" and "nags" in run([["sip", "", "", "", "sip"]] * 8 + some[8:])
    assert run([[""] * 5] * 38 + [["stand-up"] * 5] * 2).startswith("MISSED: it names one too seldom") and run([["stand-up"] * 5] * 40).startswith("MISSED: it names one too often")
    assert run([[None] * 5] * 4 + some[4:]).startswith("NO VERDICT")
    sure = [["stand-up"] * 5] * 16 + [[""] * 5] * 24
    assert run(some, sure) == "MISSED: its answers agree less"
    # Where nothing differs, the toss calls it nagging seldom: about as often as it is set to.
    draw, wrong = random.Random(2), 0
    for _ in range(200):
        true = [draw.choice((0, 0, 0, 0.3)) for _ in range(40)]
        throw = lambda: [sum(draw.random() < share for _ in range(5)) for share in true]
        wrong += by_a_toss(throw(), throw()) < 5
    assert wrong <= 20, wrong


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--and", dest="more", nargs=4, action="append", default=[], metavar=("RECORD", "DAY", "FROM", "TO"))
    given.add_argument("--dry", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("OK")
    ms = lambda day, clock: int(datetime.datetime.strptime(f"{day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    moments, bare = [], 0
    for record, day, begin, to in [(given.record, given.day, given.begin, given.to), *given.more]:
        for _, each in S.groups(S.questions(record, ms(day, begin), ms(day, to))):
            for page, moment in filter(None, (each["picked"], each["none"])):
                less = without(moment)
                bare += less is None
                if less:
                    moments.append((page, moment, less, said_alone(moment)))
    if not moments:
        sys.exit("NOTHING READ: no such moment with a day before it")
    letters = {way: sum(len(page) + len(texts[n]) for page, *texts in moments) for n, way in enumerate(WAYS)}
    print(f"{len(moments)} moments, {bare} left out as no day stood before them; {len(moments) * TIMES * len(WAYS)} questions; without the day {100 * letters['without'] / letters['today']:.0f} of 100 letters are sent, with what was said alone {100 * letters['said'] / letters['today']:.0f}")
    if given.dry:
        return None
    import every_skill
    lane, said = every_skill.Lane(), {way: [[] for _ in moments] for way in WAYS}
    for _ in range(TIMES):
        for n, (page, *texts) in enumerate(moments):
            for way, text in zip(WAYS, texts):
                said[way][n].append(A.one_answer(lane, "today", page, page, text))
    print("\n" + tell(said, [page for page, *_ in moments], letters))
    return print(dict(lane.used))


if __name__ == "__main__":
    main()
