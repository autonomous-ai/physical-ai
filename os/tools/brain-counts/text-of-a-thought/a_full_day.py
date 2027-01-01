#!/usr/bin/env python3
"""On a day as full as a real one, what of its small things still stands on the lamp's page in the afternoon, and does a page of twice the words keep more? An invented day at a desk; nobody's words.

    KEY=… python3 -B a_full_day.py       our Qwen, one at a time, some 228 calls; URL and MODEL as with `with_me.py`
    python3 -B a_full_day.py --test

**Why:** in `a_second_day.py` (print 4730) today's page, written anew from itself in at most 150 words, kept 52 of 60 and was used as often as the whole day, 42 for 43. My page in pieces kept 19: it drew six hours together into 80 words. So that's put down, and what's left to ask is the plain thing.
Both earlier days were thin, a moment each five minutes (Reviewer 6). This one has one every two minutes, of some 1,400 letters, as the hour from 9:45 on 31 December had them (43,000 an hour by tests-9674's `0936-t-zi-h0945w-g6-pages`).
**The page is written as the program does it:** when the entries and their records pass 24,000 letters, from the page before and all but the newest four.
**The ways:** `150` today's prompt, word for word · `300` the same with that one number another.
The twenty things and their moments are those of `a_second_day.py`. They have been seen, but no way here was made by looking at them, and both are asked anew.

**Bars, set on 1 January, 10:10, before any run,** of 60
1. `300` is the better page when at least 5 more stand on it than on `150`, and a thought uses no fewer;
2. else today's page stays as it is, and nothing of mine about the page is built.
Under 150 letters or over 2,400 in the mean, a page isn't what its prompt asked for, and it shows nothing."""
import argparse, collections, datetime, pathlib, random, sys  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE)]
import a_long_day as first  # noqa: E402
import a_second_day as second  # noqa: E402

LONG, STAY = 24_000, 4
WAYS = {"150": "at most 150 words", "300": "at most 300 words"}
WHAT = ("the cup", "a notebook", "the blue chair", "a stack of papers", "the screen", "a cable", "the window", "a jacket over the chair", "a second cup", "the keyboard", "a bottle", "the door")
HOW = ("stands where it stood, a little turned", "is half hidden behind an arm", "shows another page than before", "lies at the edge of the desk", "is in the light from the window", "was moved by a hand's width", "can't be seen from here now", "looks the same as a minute ago")
DO = ("they type with both hands", "they lean back and look at the screen", "they write something down", "they scratch their chin", "they drink and put the cup down", "they read with the head on one hand", "somebody passes behind them", "they look to the door and back")
ACTS = ("your act: look left (did, your ask)", "your act: lean.in (dropped, they are busy)", "your act: light soft (did, your ask)", "you said nothing, as they were busy", "your act: move.nod (did, your ask)")


def entries(seed):
    """[(when, its words, its record)] from 8:01 to 16:03, one every two minutes."""
    dice, out, small = random.Random(seed), [], {when: what for when, what, _, _ in second.THINGS}
    at = first.DAY.replace(hour=8, minute=1)
    while at <= first.DAY.replace(hour=16, minute=3):
        what = [f"{dice.randrange(60):02d} s in, a look found: {dice.choice(WHAT)} {dice.choice(HOW)}; {dice.choice(DO)}" for _ in range(11)]
        what += [dice.choice(ACTS) for _ in range(3)] + [dice.choice(first.USUAL)]
        if one := small.pop(at.strftime("%H:%M"), None):
            what.insert(dice.randrange(len(what)), one)
        words = f"At {first.told(at)}:\n" + "\n".join(f"  - {line}" for line in what)
        out.append((at, words, f"seeing: {dice.choice(DO)}, {dice.choice(WHAT)} beside them\nlistening: nothing for me\nmood: calm\nthought: {dice.choice(DO)}, as before; I leave them be.\nactions: none"))
        at += datetime.timedelta(minutes=2)
    assert not small, small
    return out


def page_of(day, write):
    """(the page, the entries still told whole, how often it was written), as the program has it at the end of `day`."""
    page, told, writes, begins = "", [], 0, first.told(day[0][0])
    for one in day:
        told.append(one)
        if len(told) > STAY and sum(len(words) + len(record) for _, words, record in told) > LONG:
            gone, told = told[:-STAY], told[-STAY:]
            text = write("\n\n".join(filter(None, (page, *(f"{words}\n{record}" for _, words, record in gone)))))
            page, writes = f"Your page of what was, from {begins} to {first.told(gone[-1][0])}:\n{text}", writes + 1
    return page, told, writes


def prompts():
    was = (HERE / "page-today.md").read_text(encoding="utf-8").strip()
    assert was.count(WAYS["150"]) == 1
    return {way: was.replace(WAYS["150"], words) for way, words in WAYS.items()}


def run(ask, days=3, out=print):
    by, begins = prompts(), first.DAY.replace(hour=16, minute=5)
    sums, lost = collections.Counter(), collections.Counter()
    for seed in range(days):
        day = entries(seed)
        for way, prompt in by.items():
            page, near, writes = page_of(day, lambda text: ask([{"role": "system", "content": prompt}, {"role": "user", "content": text}]).strip())
            sums[way, "letters"] += len(page)
            sums[way, "written"] += writes
            for at, _, then, marks in second.THINGS:
                knows = first.known(ask([
                    {"role": "system", "content": first.fixed() + "\n\n" + page},
                    {"role": "user", "content": "Your time so far, oldest first:\n" + "\n".join(words for _, words, _ in near[:-1])},
                    {"role": "user", "content": near[-1][1]},
                    {"role": "user", "content": first.moment(begins, then)},
                ]), marks)
                for what, so in (("stands", first.known(page, marks)), ("used", knows)):
                    sums[way, what] += so
                    lost[at, way, what] += not so
    of = days * len(second.THINGS)
    for way in by:
        out(f"{way} words: stands {sums[way, 'stands']} of {of}, used {sums[way, 'used']}; {sums[way, 'letters'] // days} letters, written {sums[way, 'written'] // days} times a day")
    for at, *_ in second.THINGS:
        out(f"  {at}: not on the page " + ", ".join(f"{lost[at, way, 'stands']} by {way}" for way in by) + "; not used " + ", ".join(f"{lost[at, way, 'used']} by {way}" for way in by) + f", of {days}")
    return judge(sums, days)


def judge(sums, days):
    if any(not 150 <= sums[way, "letters"] / days <= 2_400 for way in WAYS):
        return "it shows nothing: a page isn't as long as it was asked for"
    more, used = (sums["300", what] - sums["150", what] for what in ("stands", "used"))
    return "300 words is the better page" if more >= 5 and used >= 0 else f"today's page stays: {more:+} stand, {used:+} used"


def test():
    day = entries(0)
    hour = sum(len(words) for at, words, _ in day if at.hour == 10)
    assert 38_000 <= hour <= 48_000 and len(day) == 242, (hour, len(day))
    for at, *_, marks in second.THINGS:
        assert [when.strftime("%H:%M") for when, words, record in day if first.known(words + record, marks)] == [at], at
    asked = []
    page, near, writes = page_of(day, lambda text: asked.append(text) or f"PAGE {len(asked)}")
    assert len(near) >= STAY and 10 <= writes <= 40 and page.endswith(f"PAGE {writes}") and f"PAGE {writes - 1}" in asked[-1], (len(near), writes)
    # No moment is in two writings or in none, and nothing small is still told whole at 16:03.
    assert all(sum(words in text for text in asked) + any(words == one[1] for one in near) == 1 for _, words, _ in day)
    assert not any(first.known("\n".join(words for _, words, _ in near), marks) for *_, marks in second.THINGS)
    by = prompts()
    assert by["300"] != by["150"] and by["300"].replace("300", "150") == by["150"]
    # A writer that keeps the small things when it has 300 words, and only the last it read when it has 150.
    small = [what for _, what, _, _ in second.THINGS]

    def writer(asked):
        system, words = asked[0]["content"], asked[1]["content"]
        if system in by.values():
            kept = [what for what in small if what in words]
            return "A day at the desk, as most days are. " * 5 + " ".join(kept if system == by["300"] else kept[-2:])
        return system.split("Your page of what was", 1)[-1]

    lines = []
    assert run(writer, 1, lines.append) == "300 words is the better page", lines
    assert run(lambda asked: "x" * 200, 1, lines.append) == "today's page stays: +0 stand, +0 used"
    assert run(lambda asked: "x", 1, lines.append).startswith("it shows nothing")
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--test", action="store_true")
    if asks.parse_args().test:
        return test()
    print("**" + run(lambda asked: first.both.asked(asked)[0] or "") + "**")


if __name__ == "__main__":
    main()
