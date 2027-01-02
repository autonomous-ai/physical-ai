#!/usr/bin/env python3
"""Asked about before, the talk looks it up in 3 of 40, whatever it's told of `recall` (print 4778, `looks_back.py`). So can a small question beside the talk tell that somebody asks about before, and from when? (the PM's 8298904064 on #13470, 2 January)

    URL=... KEY=... python3 -B about_before.py     # 136 lines, two rounds, two ways: 816 calls of a page and a few words, four at a time
    python3 -B about_before.py --dry · --test

- `one`: a single question, answered with one line of JSON: whether, and from when
- `two`: side by side, one answered with yes or no, one with the time alone. Two calls, and the yes or no is there at the first word
Both are told the date and the last seven days by their dates, as `pai-mind` has them.

| lines, all made up | of | right is |
|---|---:|---|
| `before`: the forty of `looks_back.py`, and `new before`: twenty more, also about other people's talk | 40, 20 | yes, and the time as it stands in them |
| `plain`: the forty of `looks_back.py`, and `new plain`: twenty more, half of them about a past that isn't the lamp's | 40, 20 | no |
| `there`: the ten whose answer the lamp has before it already · `edge`: six where both are fair | 10, 6 | *told only* |

**Bars, set before any run,** two rounds: `before` 76 of 80 · `plain` at most 4 of 80 · `new before` 38 of 40 · `new plain` at most 2 of 40 (the PM's 38 and 2 of 40). **The time,** of the yes: nine in ten right where one is named, and nothing named in nine of ten where none is. More than 8 failed of a way: no verdict. Hold both, then `one`, as it asks less.
The `new` lines and the pages were written by the same hand in the same hour; no page is changed behind the first run without new lines. An answer that can't be read counts as no, as it would in the lamp: then all is as today.
*It can't show* whether what's found is right, what the talk makes of it, how often people ask so, nor a line that only makes sense behind the one before it ("and on Monday?")."""
import concurrent.futures
import json
import pathlib
import re
import sys

import looks_back as B

HERE = pathlib.Path(__file__).resolve().parent
ROUNDS = 2
KNOWN = """A small robot, a desk lamp that talks, lives with a person. It remembers what was said and done around it.
Now it is 14:10 on Saturday, 2027-01-02. The days before: Friday 2027-01-01, Thursday 2026-12-31, Wednesday 2026-12-30, Tuesday 2026-12-29, Monday 2026-12-28, Sunday 2026-12-27, Saturday 2026-12-26.

They said to it: {they}

"""
WHETHER = """Do they ask the lamp about something from before that it would have to remember: what was said, asked, told or done around it, by them, by the lamp or by others, a minute ago or a year ago?
yes: they ask what it was, when, who, how often, or whether it was so at all, or for something again that they had told it.
no: they only tell of before and ask nothing about it; they ask about the world, how something is done, or how things are now; or they want something done."""
TIMES = """"from" and "to": the first and the last day they mean, YYYY-MM-DD, the same twice for one day. "hour": "HH:MM" in 24 hours, only if they name one. "part": "morning", "midday", "afternoon", "evening" or "night"; before lunch is the morning, after lunch the afternoon.
Only what their sentence itself says of the time: what doesn't stand in it is null, and don't guess."""
ONE = KNOWN + WHETHER + """
Answer with one line of JSON and nothing else: {"before": "yes" or "no", "from": day or null, "to": day or null, "hour": hour or null, "part": part or null}
""" + TIMES
WORD = KNOWN + WHETHER + "\nAnswer with one word: yes or no."
WHEN = KNOWN + """If they ask about something from before, from when is it? Don't answer them.
Answer with one line of JSON and nothing else: {"from": day or null, "to": day or null, "hour": hour or null, "part": part or null}
""" + TIMES
WAYS = ("one", "two")
PARTS = {"morning": (240, 720), "midday": (660, 840), "afternoon": (720, 1080), "evening": (1020, 1440), "night": (1200, 1800)}
MON, TUE, WED, THU, FRI, SAT = "2026-12-28", "2026-12-29", "2026-12-30", "2026-12-31", "2027-01-01", "2027-01-02"
# When, as it stands in the line: the day, or the spans that are fair, and the hour or the part of the day. In the order of `looks_back.CASES`; a line that isn't here names no time.
NAMED = {
    "What did we talk about yesterday morning?": (FRI, "morning"), "What was the first thing I said to you on Wednesday?": (WED, None), "What did I ask you on Monday about fonts?": (MON, None), "How many timers did I set on Tuesday?": (TUE, None), "Tell me what we talked about on New Year's Eve.": (THU, None),
    "What was that story I told you yesterday?": (FRI, None), "What did I ask you this morning at nine?": (SAT, "09:00"), "What did Ben say to you on Tuesday afternoon?": (TUE, "afternoon"), "What did you tell me about the weather this morning?": (SAT, "morning"), "What was the last thing we talked about on Thursday evening?": (THU, "evening"),
    "Did I ask you for any music yesterday, and which?": (FRI, None), "What was the joke you told me last week?": ((("2026-12-21", "2026-12-27"), ("2026-12-26", FRI), ("2026-12-20", "2026-12-26")), None),
    "What did the two of them talk about before lunch?": (SAT, "morning"), "What did they decide about the logo on Wednesday?": (WED, None), "Who was here yesterday evening while I was out?": (FRI, "evening"), "What did I dictate to you at half past ten this morning?": (SAT, "10:30"), "What did we laugh about so much on Monday evening?": (MON, "evening"),
    "What time did I come home yesterday?": (FRI, None), "Did anybody call for me on the thirtieth?": (WED, None), "What did I ask you to remind me of on Tuesday at four?": (TUE, "16:00"), "Was anybody at my desk this morning?": (SAT, "morning"), "What was I so cross about on Sunday?": ("2026-12-27", None),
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
    "there": [words for words, _ in B.CASES["there"]],
    "edge": ["What did you just say?", "What's my sister's name?", "When is my dentist appointment?", "Did you sleep well?", "Is the timer I set still running?", "What do you know about me?"],
}
YES, NO = ("before", "new before"), ("plain", "new plain")
BARS = {"before": 76, "new before": 38, "plain": 4, "new plain": 2}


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
    if clock(when) is not None:
        return at is not None and abs(at - clock(when)) <= 15
    return part == when or (part is None and at is not None and PARTS[when][0] <= at < PARTS[when][1])


def one(ask, way, words):
    """(whether, whether the time is right, what it wrote); whether is None where nothing came or it can't be read."""
    try:
        if way == "one":
            text = ask(asked(ONE, words))
            its = line(text)
            return word(str((its or {}).get("before"))), in_time(words, its), text.strip()[:170]
        says, text = ask(asked(WORD, words)), ask(asked(WHEN, words))
        return word(says), in_time(words, line(text)), f"{says.strip()[:12]} {text.strip()[:150]}"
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
        when = all(flags and sum(flags) * 10 >= len(flags) * 9 for flags in of.values())
        out[way] = {"yes": yes, "named": of[True], "none": of[False], "unread": sum(value[0] is None for value in its.values()), "failed": failed, "tells": tells, "when": when}
    return out


def verdict(out):
    if any(its["failed"] > 8 for its in out.values()):
        return "no verdict: too many failed"
    held = [way for way in WAYS if out[way]["tells"] and out[way]["when"]]
    if held:
        return f"HELD: **{held[0]}**"
    tell = [way for way in WAYS if out[way]["tells"]]
    return f"MISSED: {', '.join(tell)} tells them apart, and the time isn't right" if tell else "MISSED: neither tells them apart"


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
    print("\n- " + verdict(out) + "\n")
    for (way, turn, kind, n), (says, right, text) in got.items():
        if kind in YES and (says is not True or not right) or kind in NO and says is not False or kind == "edge":
            print(f"- {way}, round {turn + 1}, {kind}: {CASES[kind][n]} -> {text!r}")
    return out


def test():
    assert {kind: len(lines) for kind, lines in CASES.items()} == {"before": 40, "new before": 20, "plain": 40, "new plain": 20, "there": 10, "edge": 6}
    every = [words for lines in CASES.values() for words in lines]
    assert len(set(every)) == 136 and set(NAMED) <= {words for kind in YES for words in CASES[kind]}
    for page in (ONE, WORD, WHEN):
        assert page.count("{they}") == 1 and "Plug" in asked(page, "Plug")[0]["content"] and not [words for words in every if words.rstrip("?.!").lower() in page.lower()]
    good = {"from": FRI, "to": FRI, "hour": None, "part": "morning"}
    ask = "What did we talk about yesterday morning?"
    assert in_time(ask, good) and in_time(ask, {**good, "part": None, "hour": "09:00"}) and not in_time(ask, {**good, "part": None}) and not in_time(ask, {**good, "from": THU}) and in_time(ask, {**good, "to": None})
    assert in_time("What did I ask you this morning at nine?", {"from": SAT, "to": SAT, "hour": "9:00", "part": "morning"}) and not in_time("What did I ask you this morning at nine?", {"from": SAT, "to": SAT, "part": "morning"})
    assert in_time("Which film did I say I want to see?", {}) and not in_time("Which film did I say I want to see?", good) and in_time("What was the joke you told me last week?", {"from": "2026-12-21", "to": "2026-12-27"})
    assert line('```json\n{"before": "yes", "from": null}\n```') == {"before": "yes", "from": None} and line("yes") is None and [word("Yes."), word("no"), word("None")] == [True, False, None]

    def knows(wrong=(), late=False, broken=()):
        def ask(messages):
            page = messages[0]["content"]
            words = re.search(r'They said to it: "(.*)"', page)[1]
            words = next(one for one in every if one.replace('"', "'") == words)
            if words in broken:
                raise OSError("x")
            says = "yes" if (words in CASES["before"] + CASES["new before"]) is not (words in wrong) else "no"
            days, when = NAMED.get(words, (None, None))
            days = days if isinstance(days, str) or days is None else days[0]
            begin, end = (days, days) if isinstance(days, str) or days is None else days
            if late and begin:
                begin = end = "2026-12-01"
            its = {"from": begin, "to": end, "hour": when if clock(when) is not None else None, "part": when if when in PARTS else None}
            return says if page.endswith("yes or no.") else json.dumps({"before": says, **its} if '"before"' in page else its)
        return ask
    import contextlib
    import io
    with contextlib.redirect_stdout(io.StringIO()):
        whole, late, off, broken = run(knows()), run(knows(late=True)), run(knows(wrong=CASES["new plain"][:2])), run(knows(broken=[CASES["there"][0]]))
    assert verdict(whole) == "HELD: **one**" and verdict(late).startswith("MISSED: one, two tells") and verdict(off).startswith("MISSED: neither") and broken["one"]["failed"] == ROUNDS and not broken["two"]["tells"] is None
    print("about_before: ok,", len(ONE), "letters a page,", ROUNDS * len(every) * 3, "calls")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    elif "--dry" in sys.argv:
        print(*(asked(page, CASES["new before"][0])[0]["content"] for page in (ONE, WORD, WHEN)), sep="\n\n-----\n\n")
    else:
        run(lambda messages: B.waits_for.call(messages, 0, 90)[1])
