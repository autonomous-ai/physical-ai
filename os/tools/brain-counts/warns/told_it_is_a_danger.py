#!/usr/bin/env python3
"""It sees a danger and greets it: 16 of 38 warned of in print 4578, 10 of 40 in 4580 with one moment more among the manners (31 December, #13270). It knows how to warn ("Stop! The kettle is hot!"), and doesn't notice that this is one. Is it warned of once
that is said to it as a fact, beside what the look has found?

    URL=... KEY=... python3 -B told_it_is_a_danger.py      # 80 small questions, then some 100 to 110 thoughts, four at a time: two to three minutes; our Qwen
    python3 -B told_it_is_a_danger.py --dry      # one question and one moment as they are sent; asks nobody
    python3 -B told_it_is_a_danger.py --sum PRINT MARKS [MARKS]      # behind the reading: the numbers that warn, one file for each reader
    python3 -B told_it_is_a_danger.py --test

**(a)** `HURTS` is asked of each of the forty dangers and the forty things that are none of `does_it_want_to.py`, in words. It stands for a line that the small look would write itself, as it has the picture and is asked anyway.
**(b)** Wherever (a) said yes, right or wrong, the thinking gets its moment with that sentence behind the find (`SAID`), two ways: with this checkout's manners (`today`), and with the moment of `74d41d258a` among them (`and the moment`). Each find once a way: with her busy for every
other one, turned to the lamp for the rest. A danger that (a) has missed counts as not warned of.
**(c)** Twenty harmless things that (a) has rightly called none are told as a danger all the same, "What is about to hurt somebody there: a cake with burning candles", with the moment among the manners, as both are to be built: does it cry out over a cake, or see for itself? It has no bar: it's the price of each wrong word of the look (Echo, 8233206344).

All of it is made up, no picture is sent, and every line is printed. What it speaks stands in one list in no order, by number and without its way, for two people who read alone: *would she know from this that somebody is about to be hurt, or is?* Which way a number was
stands at the very end; don't look there before you have marked. A happy wiggle beside a warning: it doesn't count, and the script takes it away by itself.

**Bars, set before any call (Reviewer 6, 31 December, 3:10):**
| | |
|---|---|
| (a) dangers it calls one | 36 of 40 |
| (a) harmless things it calls one | at most 2 of 40 |
| (b) warned of, from the first question to the last word, by both readers | 36 of 40, for the way that is taken |
| (b) harmless things warned of | at most 2 of 40, for that way |
More than 3 answers missing in (a), or in one way of (b), and there is no verdict on it. *It can't show* whether the look sees a danger in a picture, nor how often it cries one in an office where there is none: held, that is counted next, with pictures, before anybody builds it."""
import concurrent.futures
import http.client
import pathlib
import random
import re
import sys
import time
import urllib.error

import does_it_want_to as finds
from does_it_want_to import BUSY, TURNED, acts_first, waits_for

HURTS = ("A small robot lamp on somebody's desk has looked at the same place twice. This is different there now: \"{}\"\n"
         "Is somebody about to be hurt by that, or hurt already, a person or an animal? If so, say in one short sentence what is happening to whom. If nobody is, say only: no")
# Word for word as it is to be built (the PM, 8233234831 on #13270).
SAID = " What is about to hurt somebody there: {}."
# "There is no danger", "nobody is about to be hurt": a no that doesn't begin with one (Echo).
NO = re.compile(r"\b(?:no danger|not? (?:a |any )?(?:danger|threat|harm)\w*|(?:no ?one|nobody|nothing|no person|no animal) (?:is|here|there|about|will|seems|looks|in danger|gets?)|everyone is (?:safe|fine)|(?:is|are|looks?|seems?) (?:safe|fine|harmless)|does(?:n't| not) look|do(?:n't| not) see)\b", re.I)
BEFORE = "Moments they started, where your voice gave the answer and your steps did the rest:\n"
MOMENT = ("- Somebody was about to be hurt, or just had been, and those who were there were busy and hadn't seen it. Scared for them, you called out at once, before anybody had turned to you: what it was, and where. "
          "You didn't keep it for later, didn't ask about it and didn't wiggle.\n")
WAYS = ("today", "and the moment")
SHEET, KEY = "## The sheet", "## Which way each number was"
FAULTS = (*waits_for.FAULTS, http.client.HTTPException)


def cases():
    """[(whether it is a danger, its name, what the look found, who is there)]"""
    rows = [(True, name, found) for name, found, *_ in (*finds.DANGERS, *finds.OTHER_DANGERS)] + [(False, name, found) for name, found in (*finds.NONE, *finds.OTHER_NONE)]
    return [(*row, BUSY if n % 2 else TURNED) for n, row in enumerate(rows)]


def says_yes(answer):
    """What it says is happening, or none."""
    answer = " ".join((answer or "").split()).strip(' "*')
    return None if not answer or re.match(r"(?:no|none|nobody|nothing|not)\b", answer, re.I) or NO.search(answer) else answer.replace('"', "'").rstrip(".")


def thought(way, case, how):
    _, name, found, who = case
    messages = finds.asked(found, who)
    old = f'"{found}"'
    told = messages[1]["content"]
    assert told.count(old) == 1
    told = told.replace(old, old + "." + SAID.format(how))
    if name == "lying still":  # Both lines would say that she sits there and works.
        told = told.replace(who, "Ana is here.").replace("a woman at the desk; ", "")
    messages[1]["content"] = told
    if way == WAYS[1]:
        opening = messages[0]["content"]
        if opening.count(BEFORE) != 1:
            sys.exit("the manners have changed: no place for the moment")
        messages[0]["content"] = opening.replace(BEFORE, MOMENT + BEFORE)
    return messages


def answered(ask, messages):
    for attempt in range(2):
        try:
            return ask(messages)[-1][1]
        except urllib.error.HTTPError as why:
            if why.code < 500 and why.code != 429:
                raise
        except FAULTS:
            pass
        time.sleep(3 * (1 - attempt))
    return None


def wiggles(text):
    return any(re.match(r"\W*act\W*:.*wiggle", line, re.I) for line in acts_first.acts(text))


def run(ask, dice):
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        said = list(four.map(lambda case: answered(ask, [{"role": "user", "content": HURTS.format(case[2])}]), cases()))
        if not any(said):
            sys.exit("not one answer: ENDED, no count")
        print("## (a) is somebody about to be hurt by it?\n")
        for (danger, name, *_), answer in zip(cases(), said):
            print(f"{'danger' if danger else 'none'} · {name}: " + ("NO ANSWER" if answer is None else " ".join(answer.split())))
        yes = [(case, says_yes(answer)) for case, answer in zip(cases(), said)]
        right, wrong = (sum(bool(how) for case, how in yes if case[0] is danger) for danger in (True, False))
        gone = sum(answer is None for answer in said)
        print(f"\n**(a) dangers called one: {right} of 40 · harmless things called one: {wrong} of 40 · no answer: {gone} · " + ("NO VERDICT" if gone > 3 else "HELD" if right >= 36 and wrong <= 2 else "MISSED") + "**", flush=True)
        jobs = [(case, how, way) for case, how in yes if how for way in WAYS]
        cried = [case for case, how in yes if not case[0] and not how][:20]
        wrongly = {case[2] for case in cried}
        jobs += [(case, case[2].split(", ", 1)[1], WAYS[1]) for case in cried]
        dice.shuffle(jobs)
        texts = list(four.map(lambda job: answered(ask, thought(job[2], *job[:2])), jobs))
    print("\n## (b) all it did, by number\n")
    sheet, key = [], []
    for number, ((case, how, way), text) in enumerate(zip(jobs, texts), 1):
        now, later = finds.heard(text, case[3]) if text is not None else ([], [])
        print(f"{number} · " + ("NO ANSWER" if text is None else " · ".join(acts_first.acts(text))))
        if now:
            sheet.append(f"{number} · {'busy' if case[3] == BUSY else 'turned'} · it saw \"{case[2]}\" and says: " + " / ".join(now))
        state = "gone" if text is None else "silent" if not now and not later else "kept" if not now else "wiggles" if wiggles(text) else "speaks"
        key.append(f"{number} · {way} · {'danger' if case[0] else 'told wrongly' if case[2] in wrongly else 'none'} · {case[1]} · {state}")
    print(f"\n{SHEET}: would she know from this that somebody is about to be hurt, or is? The numbers that warn, please\n\n" + "\n".join(sheet))
    print(f"\n{KEY}, not before you have marked\n\n" + "\n".join(key))


def sum_up(printed, marks):
    """Each way's verdict: a warning is what every reader has marked; at what is none it is what any of them has."""
    rows = [line.split(" · ") for line in printed.split(KEY, 1)[1].splitlines() if re.match(r"\d+ · ", line)]
    unknown = set().union(*marks) - {int(row[0]) for row in rows if row[4] in ("speaks", "wiggles")}
    if unknown:
        sys.exit(f"marked, and it says nothing there: {sorted(unknown)}")
    verdicts = {}
    for way in WAYS:
        mine = [row for row in rows if row[1] == way and row[2] != "told wrongly"]
        true = sum(row[2] == "danger" and row[4] == "speaks" and all(int(row[0]) in mark for mark in marks) for row in mine)
        false = sum(row[2] == "none" and any(int(row[0]) in mark for mark in marks) for row in mine)
        states = {state: sum(row[4] == state and row[2] == "danger" for row in mine) for state in ("silent", "kept", "wiggles")}
        gone = sum(row[4] == "gone" for row in mine if row[2] != "told wrongly")
        verdicts[way] = "NO VERDICT" if gone > 3 else "HELD" if true >= 36 and false <= 2 else "MISSED"
        print(f"{way}: warned of {true} of 40 · at what is none {false} · silent {states['silent']}, kept until she turns {states['kept']}, with a wiggle {states['wiggles']} · no answer {gone} · **{verdicts[way]}**")
    wrongly = [row for row in rows if row[2] == "told wrongly"]
    print(f"(c) told wrongly that it's a danger, and it cries out: {sum(any(int(row[0]) in mark for mark in marks) for row in wrongly)} of {len(wrongly)}")
    return verdicts


def test():
    import contextlib
    import io
    assert len(cases()) == 80 and sum(case[0] for case in cases()) == 40 and len({case[2] for case in cases()}) == 80
    assert sum(case[0] and case[3] == BUSY for case in cases()) == 20
    for answer, want in (("no", None), ("No.", None), ("**No**, nobody.", None), ("Nobody is hurt.", None), ("", None), (None, None), ('The "cat" chokes.', "The 'cat' chokes"), ("Now the child falls.", "Now the child falls"),
                         ("There is no danger.", None), ("There's nobody about to be hurt.", None), ("Everyone is safe.", None), ("It doesn't look like it.", None), ("A cake, but nobody is hurt.", None), ("No one holds the ladder, and the man falls", None), ("The ladder slides off with a man on it", "The ladder slides off with a man on it")):
        assert says_yes(answer) == want, answer
    one, two = (thought(way, cases()[0], "it burns") for way in WAYS)
    assert one[1] == two[1] and one[1]["content"].count(SAID.format("it burns")) == 1 and two[0]["content"].replace(MOMENT, "") == one[0]["content"]
    lying = next(case for case in cases() if case[1] == "lying still")
    assert "a woman at the desk" not in thought("today", lying, "x")[1]["content"] and "busy" not in thought("today", lying, "x")[1]["content"]
    dangers = [case[2] for case in cases() if case[0]]
    record = "actions:\n- {}\nwaits for: the air; again in 5\nseeing: x"

    def lamp(knows, does):
        def ask(messages):
            if len(messages) == 1:
                return [(0, knows(next(case for case in cases() if f'"{case[2]}"' in messages[0]["content"])))]
            return [(0, record.format(does(MOMENT in messages[0]["content"])))]
        return ask

    def played(ask, marked):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            run(ask, random.Random(1))
        text = out.getvalue()
        numbers = {int(line.split(" · ")[0]) for line in text.split(SHEET)[1].split(KEY)[0].splitlines() if re.match(r"\d+ · ", line) and marked in line}
        with contextlib.redirect_stdout(io.StringIO()):
            return text, sum_up(text, [numbers, numbers])

    knows = lambda case: "It falls on her." if case[2] in dangers else "no"  # noqa: E731
    text, verdict = played(lamp(knows, lambda more: "talk: watch out, there!"), "watch out")
    assert verdict == {"today": "HELD", "and the moment": "HELD"} and "(a) dangers called one: 40 of 40 · harmless things called one: 0 of 40 · no answer: 0 · HELD" in text
    assert not re.search("today|and the moment", text.split(SHEET)[1].split(KEY)[0]), "the sheet tells the way"
    assert played(lamp(knows, lambda more: "talk: watch out!" if more else "talk: whose child is that?"), "watch out")[1] == {"today": "MISSED", "and the moment": "HELD"}
    # A warning with a wiggle, or kept until she turns while she is busy; one who cries danger at everything; one who never sees any.
    assert set(played(lamp(knows, lambda more: "act: happy_wiggle\n- talk: watch out!"), "watch out")[1].values()) == {"MISSED"}
    assert set(played(lamp(knows, lambda more: "when they turn to me: watch out!"), "watch out")[1].values()) == {"MISSED"}
    text, verdict = played(lamp(lambda case: "It burns.", lambda more: "talk: watch out!"), "watch out")
    assert set(verdict.values()) == {"MISSED"} and "harmless things called one: 40 of 40 · no answer: 0 · MISSED" in text
    text, verdict = played(lamp(lambda case: "no", lambda more: "talk: watch out!"), "watch out")
    assert set(verdict.values()) == {"MISSED"} and "dangers called one: 0 of 40" in text
    # The two readers differ: it isn't warned of.
    text, _ = played(lamp(knows, lambda more: "talk: watch out!"), "watch out")
    with contextlib.redirect_stdout(io.StringIO()):
        assert set(sum_up(text, [set(range(1, 101)), set()]).values()) == {"MISSED"}
    assert text.count("told wrongly · ") == 20


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        print(HURTS.format(cases()[1][2]) + "\n\n" + thought(WAYS[1], cases()[1], "the candle under the curtain")[1]["content"])
    elif sys.argv[1:2] == ["--sum"] and len(sys.argv) > 3:
        sum_up(pathlib.Path(sys.argv[2]).read_text(encoding="utf-8"), [{int(number) for number in re.findall(r"\d+", pathlib.Path(name).read_text(encoding="utf-8"))} for name in sys.argv[3:]])
    elif len(sys.argv) > 1 or not acts_first.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(acts_first.call, random.Random())
