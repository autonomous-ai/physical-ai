#!/usr/bin/env python3
"""Does a skill fit? Half of what the question sends is the day so far, and 97 of 100 letters of that stood in the question before as well (`what_it_is_told.py`, 30 December, #13196). Does it answer any
differently without it? Our Qwen, one question at a time, as the lamp asks it. Prints numbers and names of skills.

    without_the_day.py --test
    without_the_day.py RECORD --day 2026-12-29 --from 08:02 --to 18:00 [--and RECORD 2026-12-30 00:00 13:11] --dry
    …                                                                       some 700 questions; env as `the_same_moment.py`

The moments are those of `the_same_moment.py`, with a pick and with a "none". `today` is as it was sent. `without` is the same less all that stands before "Now:". What stays: the wording and its examples, each skill
with when it was last done, what they asked of the lamp, how things are, and what is new since the question before.

**Bars, set before any call** (Quiet, 21:10):
- **it doesn't nag:** of the skills it names, those done within the last hour by their own line are no more than with the day, give or take two answers. *That's what the day is for: "what you did already"*
- it names a skill at least two thirds as often as with the day, and at most half as often again
- the answers to one moment agree with each other as well as with the day, 0.1 less at most (`asked_otherwise.agreement`)
- more than 1 in 20 without an answer: no verdict
Held, it still isn't known whether something in the day would have spoken against a hint, a "not today" that stands nowhere else: two readers look at the picks whose day has a word of the person in it, before a lamp."""
import argparse, collections, datetime, re, sys  # noqa: E401

import asked_otherwise as A
import the_same_moment as S
from with_me import ZONE

TIMES, WAYS = 5, ("today", "without")
AGO = re.compile(r"(?:You last did it|Last run|You last asked to start it) (\d+) (s|min|h)\b")


def without(moment):
    """The moment less the day before it; None where there is none to leave out."""
    before, now, after = moment.partition("\nNow:\n")
    return "Now:\n" + after if now and before.strip() else None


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
        again[way] = sum(bool(one) and lately(page, one) for page, answers in zip(pages, said[way]) for one in answers)
        kappa[way] = A.agreement(said[way])
        print(f"| {way} | {len(whole)} | {gone} | {sum(map(bool, whole))} | {100 * share[way]:.0f} | {again[way]} | {'all the same' if kappa[way] is None else f'{kappa[way]:.2f}'} | {100 * letters[way] / max(1, letters['today']):.0f} |")
    names = {way: collections.Counter(one for answers in said[way] for one in answers if one) for way in WAYS}
    print("\n" + "\n".join(f"{way}: " + (" · ".join(f"{name} {n}" for name, n in names[way].most_common()) or "none") for way in WAYS))
    if lost > 1 / 20:
        return f"NO VERDICT: {100 * lost:.0f} of 100 without an answer"
    missed = []
    if again["without"] > again["today"] + 2:
        missed.append("it nags")
    if not share["today"] * 2 / 3 <= share["without"] <= share["today"] * 1.5:
        missed.append("it names one too seldom" if share["without"] < share["today"] else "it names one too often")
    if (kappa["without"] or 0) < (kappa["today"] or 0) - 0.1:
        missed.append("its answers agree less")
    return "MISSED: " + ", ".join(missed) if missed else "HELD: two readers next"


def test():
    assert without("Your day so far, oldest first:\nx\n\nNow:\nIt is 10:00.\n") == "Now:\nIt is 10:00.\n" and without("Now:\nIt is 10:00.\n") is None
    page = "skills:\n- sip: a hint. You last did it 12 min ago.\n- stand-up: a hint. You last did it 2 h ago.\n- posture: x. Last run 40 s ago, speech completed.\n- nap: x"
    assert [lately(page, name) for name in ("sip", "stand-up", "posture", "nap", "gone")] == [True, False, True, False, False]
    letters = {"today": 100, "without": 52}
    pages, some = [page] * 40, [["stand-up", "", "", "", "stand-up"]] * 40
    run = lambda new: tell({"today": some, "without": new}, pages, letters)
    assert run(some) == "HELD: two readers next"
    assert run([["sip", "", "", "", "sip"]] * 40) == "MISSED: it nags"
    assert run([[""] * 5] * 38 + [["stand-up"] * 5] * 2).startswith("MISSED: it names one too seldom") and run([["stand-up"] * 5] * 40).startswith("MISSED: it names one too often")
    assert run([[None] * 5] * 4 + some[4:]).startswith("NO VERDICT")
    sure = [["stand-up"] * 5] * 16 + [[""] * 5] * 24
    assert tell({"today": sure, "without": some}, pages, letters) == "MISSED: its answers agree less"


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
                    moments.append((page, moment, less))
    if not moments:
        sys.exit("NOTHING READ: no such moment with a day before it")
    letters = {way: sum(len(page) + len(texts[n]) for page, *texts in moments) for n, way in enumerate(WAYS)}
    print(f"{len(moments)} moments, {bare} left out as no day stood before them; {len(moments) * TIMES * len(WAYS)} questions; without the day {100 * letters['without'] / letters['today']:.0f} of 100 letters are sent")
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
