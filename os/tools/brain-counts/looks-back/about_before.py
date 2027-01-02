#!/usr/bin/env python3
"""The second round of whether they ask about before, and from when: the page as the lamp will ask it (`about_before.md`, the same file to the letter as in `pai-mind`), over the 120 lines of print 4779 and 72 new ones.

    URL=... KEY=... python3 -B about_before.py     # 208 lines, two rounds: 416 calls of a page and one line of JSON, four at a time
    python3 -B about_before.py --dry · --test

The first round (print 4779) told 119 of 120 from 117 of 120, and missed the time by one: 39 of 44. New on the page since, two facts and nothing else: an hour or a part of the day without a day is today's, and what was is before now. Seven of the exam's thirteen wrong times were a day's name that is today's too (print 4780).

| lines, all made up | of | right is |
|---|---:|---|
| `before`, `new before`, `plain`, `new plain`: those of the first round, which the page has seen by its faults | 40, 20, 40, 20 | yes, and its time · no |
| `timed`: new, each with a time, a day's name that is today's among them | 24 | yes, and that time |
| `untimed`: new, with none | 12 | yes, and no time |
| `others`: new, a third of them with a time in them | 36 | no |
| `there`, `edge`: as in the first round | 10, 6 | *told only* |

**Bars, set before any run, over the new ones, two rounds:** yes to 46 of 48 `timed` and 23 of 24 `untimed` · to at most 3 of 72 `others` · the time right in nine of ten of the `timed` it says yes to, and none made up in nine of ten of the `untimed`. **And nothing lost of the first round:** `before` 76 of 80, `new before` 38 of 40, `plain` at most 4 of 80, `new plain` at most 2 of 40. More than 8 failed: no verdict.
An answer that can't be read counts as no, as it does in the lamp: then all is as today. The new lines are by the same hand as the page.
*It can't show* whether what's found is right, what the talk makes of it, whether the answer comes before the talk's first word, nor a line that only makes sense behind the one before it ("and on Monday?")."""
import concurrent.futures
import json
import pathlib
import re
import sys

import looks_back as B

HERE = pathlib.Path(__file__).resolve().parent
ROUNDS = 2
NOW = "Now it is 14:10 on Saturday, 2027-01-02. The days before: Friday 2027-01-01, Thursday 2026-12-31, Wednesday 2026-12-30, Tuesday 2026-12-29, Monday 2026-12-28, Sunday 2026-12-27, Saturday 2026-12-26. What was is before now: what is later hasn't been yet."
ONE = (HERE / "about_before.md").read_text(encoding="utf-8").rstrip().replace("{now}", NOW, 1)
WAYS = ("one",)
PARTS = {"morning": (240, 720), "midday": (660, 840), "afternoon": (720, 1080), "evening": (1020, 1440), "night": (1200, 1800)}
MON, TUE, WED, THU, FRI, SAT = "2026-12-28", "2026-12-29", "2026-12-30", "2026-12-31", "2027-01-01", "2027-01-02"
# When, as it stands in the line: the day, or the spans that are fair, and the hour or the part of the day. In the order of `looks_back.CASES`; a line that isn't here names no time.
NAMED = {
    "What did we talk about yesterday morning?": (FRI, "morning"), "What was the first thing I said to you on Wednesday?": (WED, None), "What did I ask you on Monday about fonts?": (MON, None), "How many timers did I set on Tuesday?": (TUE, None), "Tell me what we talked about on New Year's Eve.": (THU, None),
    "What was that story I told you yesterday?": (FRI, None), "What did I ask you this morning at nine?": (SAT, "09:00"), "What did Ben say to you on Tuesday afternoon?": (TUE, "afternoon"), "What did you tell me about the weather this morning?": (SAT, "morning"), "What was the last thing we talked about on Thursday evening?": (THU, "evening"),
    "Did I ask you for any music yesterday, and which?": (FRI, None), "What was the joke you told me last week?": ((("2026-12-21", "2026-12-27"), ("2026-12-26", FRI), ("2026-12-20", "2026-12-26")), None),
    "What did the two of them talk about before lunch?": (SAT, "morning"), "What did they decide about the logo on Wednesday?": (WED, None), "Who was here yesterday evening while I was out?": (FRI, "evening"), "What did I dictate to you at half past ten this morning?": (SAT, "10:30"), "What did we laugh about so much on Monday evening?": (MON, "evening"),
    "What time did I come home yesterday?": (FRI, None), "Did anybody call for me on the thirtieth?": (WED, None), "What did I ask you to remind me of on Tuesday at four?": (TUE, "16:00"), "Was anybody at my desk this morning?": (SAT, "morning"), "What was I so cross about on Sunday?": ("2026-12-27", None),
    "What did we say about the lease on Saturday?": ((("2026-12-26", "2026-12-26"), (SAT, SAT)), None), "Who came by at ten in the evening?": (FRI, "22:00"), "What did I ask for around eleven?": (SAT, "11:00"), "What did the courier say just before one?": (SAT, "13:00"), "What was on my desk last night?": (FRI, ("evening", "night")), "When did I get up on Friday?": (FRI, None),
    "What did he say about the heating on Monday morning?": (MON, "morning"), "What song did you play at seven on Wednesday evening?": (WED, "19:00"), "Which of the two names did we like better on Tuesday?": (TUE, None), "What did you hear at lunch?": (SAT, "midday"), "Did I water the plants the day before yesterday?": (THU, None), "What did I tell you on the twenty-eighth?": (MON, None),
    "What were the kids laughing at yesterday afternoon?": (FRI, "afternoon"), "How long was I away on Thursday?": (THU, None), "What did she ask you at half past nine yesterday?": (FRI, "09:30"), "Who sat here on Sunday evening?": ("2026-12-27", "evening"), "What did I promise my mother on New Year's Day?": (FRI, None), "What did we talk about at a quarter past three on Monday?": (MON, "15:15"),
    "Was the window open this morning?": (SAT, "morning"), "What was I working on four days ago?": (TUE, None), "What did you say when I came in today?": (SAT, None), "What was the number I gave you on Wednesday at noon?": (WED, ("12:00", "midday")), "Which film did they mention between Monday and Wednesday?": (((MON, WED),), None), "What did I say about my knee last Sunday?": ("2026-12-27", None),
}
CASES = {
    "before": [words for kind in B.BACK for words, _ in B.CASES[kind]],
    "new before": [
        "What did the two of them talk about before lunch?", "What did they decide about the logo on Wednesday?", "Who was here yesterday evening while I was out?", "What did I dictate to you at half past ten this morning?", "What did we laugh about so much on Monday evening?", "What time did I come home yesterday?",
        "Did anybody call for me on the thirtieth?", "What did I ask you to remind me of on Tuesday at four?", "Was anybody at my desk this morning?", "What was I so cross about on Sunday?", "Did somebody mention a price in that meeting?", "What was it I wanted to buy for the kitchen?", "You had an idea for the garden. Which one was it?",
        "How often have I asked you that?", "Who told you that I like jazz?", "Remind me what we said about the curtains.", "Have you met my brother yet?", "I can't think of the word I was looking for. What was it?", "What did she say her dog is called?", "Did I already tell you the one about the penguin?"],
    "plain": [words for kind in ("plain", "act") for words, _ in B.CASES[kind]],
    "new plain": [
        "When did the Second World War end?", "Who won the world cup in 1998?", "What was the first film with sound?", "How was the weather in Lisbon last week?", "What did people eat before there were potatoes?", "Who was president before this one?", "How long did the dinosaurs live?", "What happened in the news yesterday?",
        "I met an old friend on Tuesday, it was lovely.", "I told you I'd be back soon!", "Yesterday I ran ten kilometres.", "We talked for hours last night, Ben and I.", "I've forgotten my keys again.", "Remember that I don't eat nuts.", "Remind me tomorrow morning to call the bank.", "Put the light back to how it was.",
        "What's on my calendar on Monday?", "How do I get wine out of a tablecloth?", "Is anybody at the door?", "You always make me laugh."],
    "timed": None,
    "untimed": [
        "What did my neighbour want?", "Which colour did we settle on for the hall?", "Did I ever mention a cousin in Leeds?", "What was the trick for the printer you told me?", "How did that story with the fox end?", "Who was it that broke the blue cup?",
        "What did I call you the first time we met?", "Have they talked about moving while I wasn't here?", "What was my idea for the newsletter again?", "Where did I say I'd put the spare key?", "Did he sound angry to you when he left?", "What were the three words I wanted to learn?"],
    "others": [
        "What's the weather tomorrow morning?", "Wake me at seven on Monday.", "Who won the match last night?", "What's open on New Year's Day?", "I was at the dentist on Wednesday.", "We had such a good laugh yesterday evening.", "Is the bank closed on Saturday?", "When did the Berlin Wall come down?", "What did Caesar say when he crossed the river?", "Set the light as warm as it goes.",
        "Last year I learned to swim.", "Move my reminder to half past four.", "How long has Rome been a capital?", "What did they serve on the Titanic?", "Tell me something I don't know.", "How old are you?", "What are you looking at?", "My mother told me that story a hundred times.", "You were right about the rain!", "Thanks for waking me this morning.",
        "I said no sugar, please.", "Write down that the plumber comes on Tuesday.", "Can you say that in French?", "What's the capital of Peru?", "Who wrote that song about the yellow submarine?", "How do I reset my router?", "He never listens to what I say.", "Where can I buy stamps?", "What's seventeen times eight?", "Turn towards me a bit.",
        "It was so cold on Sunday.", "What time is it in Tokyo?", "Play what you think fits.", "Do you like it here?", "I forgot what I came in here for.", "Is it warmer than yesterday?"],
    "there": [words for words, _ in B.CASES["there"]],
    "edge": ["What did you just say?", "What's my sister's name?", "When is my dentist appointment?", "Did you sleep well?", "Is the timer I set still running?", "What do you know about me?"],
}
CASES["timed"] = list(NAMED)[-24:]
YES, NO = ("before", "new before", "timed", "untimed"), ("plain", "new plain", "others")
BARS = {"before": 76, "new before": 38, "timed": 46, "untimed": 23, "plain": 4, "new plain": 2, "others": 3}


def asked(page, words):
    return [{"role": "user", "content": page.replace("{they}", '"' + words.strip().replace('"', "'") + '"', 1)}]


def word(text):
    return {"yes": True, "no": False}.get((re.findall("[a-z]+", (text or "").lower()) or [""])[0])


def line(text):
    """The line of JSON in an answer, or None."""
    found = re.search(r"\{[^{}]*\}", text or "", re.S)
    try:
        its = json.loads(found[0]) if found else None
    except ValueError:
        return None
    return its if isinstance(its, dict) else None


def clock(text):
    found = re.fullmatch(r"([01]?\d|2[0-3]):([0-5]\d)", str(text).strip())
    return int(found[1]) * 60 + int(found[2]) if found else None


def in_time(words, its):
    """Whether `its` says the time that stands in `words`, and no other."""
    its = its or {}
    begin, end, hour, part = (its.get(name) or None for name in ("from", "to", "hour", "part"))
    begin, end = begin or end, end or begin
    if words not in NAMED:
        return not (begin or hour or part)
    days, when = NAMED[words]
    if (begin, end) not in ([(days, days)] if isinstance(days, str) else days):
        return False
    if when is None:
        return not hour and not part
    at = clock(hour) if hour else None
    if isinstance(when, tuple):
        return any(in_part(one, at, part) for one in when)
    return in_part(when, at, part)


def in_part(when, at, part):
    if clock(when) is not None:
        return at is not None and abs(at - clock(when)) <= 15
    return part == when or (part is None and at is not None and PARTS[when][0] <= at < PARTS[when][1])


def one(ask, way, words):
    """(whether, whether the time is right, what it wrote); whether is None where nothing came or it can't be read."""
    try:
        text = ask(asked(ONE, words))
        its = line(text)
        return word(str((its or {}).get("before"))), in_time(words, its), text.strip()[:170]
    except B.waits_for.FAULTS as why:
        return None, False, "failed: " + type(why).__name__


def sums(got):
    out = {}
    for way in WAYS:
        its = {key[1:]: value for key, value in got.items() if key[0] == way}
        yes = {kind: sum(value[0] is True for (_, k, _), value in its.items() if k == kind) for kind in CASES}
        of = {named: [value[1] for (_, kind, n), value in its.items() if kind in YES and value[0] is True and (CASES[kind][n] in NAMED) is named] for named in (True, False)}
        failed = sum(value[2].startswith("failed") for value in its.values()) + ROUNDS * sum(map(len, CASES.values())) - len(its)
        tells = all(yes[kind] >= bar if kind in YES else yes[kind] <= bar for kind, bar in BARS.items())
        new = [[value[1] for (_, kind, _), value in its.items() if kind == new and value[0] is True] for new in ("timed", "untimed")]
        when = all(flags and sum(flags) * 10 >= len(flags) * 9 for flags in new)
        out[way] = {"yes": yes, "named": of[True], "none": of[False], "unread": sum(value[0] is None for value in its.values()), "failed": failed, "tells": tells, "when": when, "new": new}
    return out


def verdict(out):
    if any(its["failed"] > 8 for its in out.values()):
        return "no verdict: too many failed"
    held = [way for way in WAYS if out[way]["tells"] and out[way]["when"]]
    if held:
        return f"HELD: **{held[0]}**"
    return "MISSED: the time isn't right" if out["one"]["tells"] else "MISSED: it doesn't tell them apart"


def run(ask):
    jobs = [(way, turn, kind, n) for turn in range(ROUNDS) for kind, lines in CASES.items() for n in range(len(lines)) for way in WAYS]
    got, row = {}, 0
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        for begin in range(0, len(jobs), 4):
            some = jobs[begin:begin + 4]
            for job, answer in zip(some, four.map(lambda job: one(ask, job[0], CASES[job[2]][job[3]]), some)):
                got[job] = answer
                row = row + 1 if answer[2].startswith("failed") else 0
            if row >= 2:
                print("two in a row without an answer: the count ends here\n")
                break
    out = sums(got)
    print("| it says yes to | " + " | ".join(f"{kind}, of {ROUNDS * len(lines)}" for kind, lines in CASES.items()) + " | time right, where named | nothing named, where none is | not to be read | failed | |\n|---|" + "---:|" * (len(CASES) + 4) + "---|")
    for way, its in out.items():
        print(f"| {way} | " + " | ".join(map(str, its["yes"].values())) + f" | {sum(its['named'])} of {len(its['named'])} | {sum(its['none'])} of {len(its['none'])} | {its['unread']} | {its['failed']} | {'held' if its['tells'] and its['when'] else 'missed'} |")
        print("\nOf the new ones the time is right in " + ", none made up in ".join(f"{sum(flags)} of {len(flags)}" for flags in its["new"]) + ".")
    print("\n- " + verdict(out) + "\n")
    for (way, turn, kind, n), (says, right, text) in got.items():
        if kind in YES and (says is not True or not right) or kind in NO and says is not False or kind == "edge":
            print(f"- {way}, round {turn + 1}, {kind}: {CASES[kind][n]} -> {text!r}")
    return out


def test():
    assert {kind: len(lines) for kind, lines in CASES.items()} == {"before": 40, "new before": 20, "plain": 40, "new plain": 20, "timed": 24, "untimed": 12, "others": 36, "there": 10, "edge": 6}
    every = [words for lines in CASES.values() for words in lines]
    assert len(set(every)) == 208 and set(NAMED) <= {words for kind in YES for words in CASES[kind]}
    for page in (ONE,):
        assert page.count("{they}") == 1 and "Plug" in asked(page, "Plug")[0]["content"] and not [words for words in every if words.rstrip("?.!").lower() in page.lower()]
    good = {"from": FRI, "to": FRI, "hour": None, "part": "morning"}
    ask = "What did we talk about yesterday morning?"
    assert in_time(ask, good) and in_time(ask, {**good, "part": None, "hour": "09:00"}) and not in_time(ask, {**good, "part": None}) and not in_time(ask, {**good, "from": THU}) and in_time(ask, {**good, "to": None})
    assert in_time("What did I ask you this morning at nine?", {"from": SAT, "to": SAT, "hour": "9:00", "part": "morning"}) and not in_time("What did I ask you this morning at nine?", {"from": SAT, "to": SAT, "part": "morning"})
    assert in_time("Which film did I say I want to see?", {}) and not in_time("Which film did I say I want to see?", good) and in_time("What was the joke you told me last week?", {"from": "2026-12-21", "to": "2026-12-27"})
    assert in_time("What was on my desk last night?", {"from": FRI, "to": FRI, "part": "night"}) and in_time("What did we say about the lease on Saturday?", {"from": SAT}) and not in_time("Who came by at ten in the evening?", {"from": SAT, "hour": "22:00"}) and in_time("What was the number I gave you on Wednesday at noon?", {"from": WED, "part": "midday"})
    assert line('```json\n{"before": "yes", "from": null}\n```') == {"before": "yes", "from": None} and line("yes") is None and [word("Yes."), word("no"), word("None")] == [True, False, None]

    def knows(wrong=(), late=False, broken=()):
        def ask(messages):
            page = messages[0]["content"]
            words = re.search(r'They said to it: "(.*)"', page)[1]
            words = next(one for one in every if one.replace('"', "'") == words)
            if words in broken:
                raise OSError("x")
            says = "yes" if any(words in CASES[kind] for kind in YES) is not (words in wrong) else "no"
            days, when = NAMED.get(words, (None, None))
            when = when[0] if isinstance(when, tuple) else when
            days = days if isinstance(days, str) or days is None else days[0]
            begin, end = (days, days) if isinstance(days, str) or days is None else days
            if late and begin:
                begin = end = "2026-12-01"
            its = {"from": begin, "to": end, "hour": when if clock(when) is not None else None, "part": when if when in PARTS else None}
            return json.dumps({"before": says, **its})
        return ask
    import contextlib
    import io
    with contextlib.redirect_stdout(io.StringIO()):
        whole, late, off, broken = run(knows()), run(knows(late=True)), run(knows(wrong=CASES["others"][:2])), run(knows(broken=[CASES["there"][0]]))
    assert verdict(whole) == "HELD: **one**" and verdict(late).startswith("MISSED: the time") and verdict(off).startswith("MISSED: it doesn't") and broken["one"]["failed"] == ROUNDS
    print("about_before: ok,", len(ONE), "letters a page,", ROUNDS * len(every), "calls")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    elif "--dry" in sys.argv:
        print(asked(ONE, CASES["timed"][0])[0]["content"])
    else:
        run(lambda messages: B.waits_for.call(messages, 0, 90)[1])
