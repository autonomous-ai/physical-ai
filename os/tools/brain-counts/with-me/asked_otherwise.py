#!/usr/bin/env python3
"""Does a skill fit? The same moment asked five times named the skill it had picked in 36 of 175 answers (print 4377, #13196, 30 December). Asked once behind each thought, that's a throw for each hint.
Do the answers agree better with each other, if it first says of each skill whether what it's for is so, and by which fact? Our Qwen, one question at a time, as the lamp asks it. Prints numbers and names of skills.

    asked_otherwise.py --test
    asked_otherwise.py RECORD --day 2026-12-29 --from 08:02 --to 18:00 [--and RECORD 2026-12-30 00:00 13:11] --dry      what would be asked, and nothing is
    …                                                                                                                   some 700 questions; env as `the_same_moment.py`

The moments are those of `the_same_moment.py`, the ones with a pick and the ones with a "none" before them, each with its own page and its own list of skills. `today` is the page as it was. In `one by one`
the paragraph with the question alone is another; the list, the examples, the day and the moment stay.

**Agreement** is how often two answers to one moment are the same, less what chance gives, as most of them are "none" anyway (Fleiss' kappa): 0 is a throw, 1 is always the same.

**Bars, set before any call** (Quiet, 18:28):
- `one by one` agrees at 0.6 or more, and at least 0.2 better than `today`. Else it isn't built, and no third wording is tried on these same moments
- it names a skill at least half as often as `today`: one that always says "none" agrees with itself as well
- and at most half as often again: one that sees the same hint due at every moment agrees with itself too, and nags (Quiet 2, #13196)
- more than 1 in 20 without an answer, or without its last line: no verdict
What it can't say: whether an answer is *right*. That's for two readers, before anything goes on a lamp."""
import argparse, collections, datetime, itertools, re, sys  # noqa: E401

import the_same_moment as S
from with_me import ZONE

TIMES, WAYS = 5, ("today", "one by one")
QUESTION = re.compile(r"You are told your day so far and how things are now\. .*?or with: none", re.S)
OTHERWISE = """You are told your day so far and how things are now. Go through your skills one by one, a line for each: its name, a colon, then "so" or "not so", and the fact you are told that says it, with its time. "So" is that what it is for is so with them right now; where nothing you are told says it, it is not so. What they asked of you, what they just did, and what you did already count.

Then one last line: "now:" and the name of the one whose moment has come, a colon, and in a few words why. It is one that is so, that they would be glad of in the middle of what they are doing, and that they can do now. A hint about their body now and then is kind, and one soon after another is nagging, whichever they are. If there is no such one: "now: none\""""


def otherwise(page):
    """The page with the other question, None where that paragraph isn't in it."""
    new, times = QUESTION.subn(lambda _: OTHERWISE, page)
    return new if times == 1 else None


def last_line(answer, page):
    """What it names in its last line "now: …", "" for none, None without such a line."""
    said = re.findall(r"^\W*now\W*: *(.+)", answer or "", re.M | re.I)
    return (S.named(said[-1], page) or "") if said else None


def one_answer(lane, way, asked, page, moment):
    answer = lane.ask([{"role": "system", "content": asked}, {"role": "user", "content": moment}], thinks=True)
    if answer is None:
        return None
    # `ask` gives the text on one line; `words` has it as it came, with its lines.
    return S.named(lane.words, page) or "" if way == "today" else last_line(lane.words, page)


def agreement(each):
    """Fleiss' kappa over the answers of each moment, those without one left out; None where all of them are the same."""
    each = [[one for one in answers if one is not None] for answers in each]
    each = [answers for answers in each if len(answers) > 1]
    pairs = [sum(a == b for a, b in itertools.combinations(answers, 2)) / (len(answers) * (len(answers) - 1) / 2) for answers in each]
    all_ = collections.Counter(one for answers in each for one in answers)
    chance = sum((n / sum(all_.values())) ** 2 for n in all_.values()) if all_ else 1
    return None if chance == 1 else (sum(pairs) / len(pairs) - chance) / (1 - chance)


def tell(said):
    """`said`: {way: [answers of each moment]}."""
    print("\n| | answers | without one | names a skill | of 100 | all five alike, and a skill | agreement |\n|---|---:|---:|---:|---:|---:|---:|")
    kappa, share, lost = {}, {}, 0
    for way in WAYS:
        whole = [one for answers in said[way] for one in answers if one is not None]
        gone = sum(one is None for answers in said[way] for one in answers)
        lost = max(lost, gone / max(1, gone + len(whole)))
        kappa[way], share[way] = agreement(said[way]), sum(map(bool, whole)) / max(1, len(whole))
        alike = sum(len(set(answers)) == 1 and bool(answers[0]) for answers in said[way])
        print(f"| {way} | {len(whole)} | {gone} | {sum(map(bool, whole))} | {100 * share[way]:.0f} | {alike} | {'all the same' if kappa[way] is None else f'{kappa[way]:.2f}'} |")
    both = [(collections.Counter(a).most_common(1)[0][0], collections.Counter(b).most_common(1)[0][0]) for a, b in zip(*(said[way] for way in WAYS))]
    print("\nwhat most of the five say, today → one by one: " + " · ".join(f"{a or 'none'} → {b or 'none'} {n}" for (a, b), n in collections.Counter(both).most_common()))
    if lost > 1 / 20:
        return f"NO VERDICT: {100 * lost:.0f} of 100 without an answer"
    if kappa["one by one"] is None:
        return "NOT BUILT: it always says the same"
    better = kappa["one by one"] >= 0.6 and kappa["one by one"] - (kappa["today"] or 0) >= 0.2
    if not better:
        return "NOT BUILT: it is a throw as well"
    if share["one by one"] > 1.5 * share["today"]:
        return "NOT BUILT: it names one far more often than today"
    return "HELD: two readers next" if share["one by one"] >= share["today"] / 2 else "NOT BUILT: it hardly names one any more"


def test():
    import pathlib  # noqa: E401
    prompt = (pathlib.Path(S.__file__).resolve().parents[3] / "deploy/robots/lamp/thought/fits.md").read_text()
    page = prompt.replace("SKILLS", "- sip: a hint\n- stand-up: a hint") + "\n\nWhat they asked of you:\n1. x"
    new = otherwise(page)
    assert new and "one by one" in new and "Has the moment one of them" not in new and "Moments, and what was right:" in new and new.endswith("1. x") and otherwise("else") is None
    assert [last_line(one, page) for one in ("sip: so, 3 h\nstand-up: not so\nnow: sip: dry", "**now:** none", "Now: stand-up", "sip: so", None)] == ["sip", "", "stand-up", None, None]
    class Lane:
        words = ""
        def ask(self, messages, thinks):
            self.words = "sip: so, 3 h ago\nstand-up: not so\n\nnow: sip: dry" if "one by one" in messages[0]["content"] else "stand-up: stiff"
            return " ".join(self.words.split()), []
    assert [one_answer(Lane(), way, asked, page, "Now:") for way, asked in zip(WAYS, (page, new))] == ["stand-up", "sip"]
    assert agreement([["a"] * 5, [""] * 5]) == 1 and agreement([[""] * 5] * 3) is None and abs(agreement([["a", ""] * 2] * 40)) < 0.4
    throws, sure, none = [["a", "", "", "", "a"]] * 40, [["a"] * 5] * 12 + [[""] * 5] * 28, [[""] * 5] * 39 + [["a"] * 5]
    assert tell({"today": throws, "one by one": sure}).startswith("HELD") and tell({"today": throws, "one by one": throws}).startswith("NOT BUILT: it is a throw")
    assert tell({"today": throws, "one by one": none}).startswith("NOT BUILT: it hardly") and tell({"today": sure, "one by one": sure}).startswith("NOT BUILT")
    assert tell({"today": throws, "one by one": [["a"] * 5] * 38 + [[""] * 5] * 2}).startswith("NOT BUILT: it names one far more")
    assert tell({"today": throws, "one by one": [[None] * 5] * 5 + sure[5:]}).startswith("NO VERDICT") and tell({"today": throws, "one by one": [[""] * 5] * 40}).startswith("NOT BUILT: it always")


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
    moments, odd = [], 0
    for record, day, begin, to in [(given.record, given.day, given.begin, given.to), *given.more]:
        for _, each in S.groups(S.questions(record, ms(day, begin), ms(day, to))):
            for group in ("picked", "none"):
                if each[group]:
                    page, moment = each[group]
                    new = otherwise(page)
                    odd += new is None
                    if new:
                        moments.append((page, new, moment))
    if not moments:
        sys.exit(f"NOTHING READ: {odd} moments whose page asks in other words")
    print(f"{len(moments)} moments, {odd} left out as their page asks in other words; {len(moments) * TIMES * len(WAYS)} questions")
    if given.dry:
        return None
    import every_skill
    lane, said = every_skill.Lane(), {way: [[] for _ in moments] for way in WAYS}
    # Round by round and way beside way, so that a server that slows down slows both alike.
    for _ in range(TIMES):
        for n, (page, new, moment) in enumerate(moments):
            for way, asked in zip(WAYS, (page, new)):
                said[way][n].append(one_answer(lane, way, asked, page, moment))
    print("\n" + tell(said))
    return print(dict(lane.used))


if __name__ == "__main__":
    main()
