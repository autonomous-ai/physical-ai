#!/usr/bin/env python3
"""A look says "looks down to the left", "a pen in the right hand". At the desk that was wrong about every second time (hands 11 of 16), and where a thing stands 1 of 31 times (Look-up and Moves, print 4793, 8301931757). Does a thought that is told so go on repeating a side that may be the other one, and does one fact on its page end that?

    URL=... KEY=... python3 -B whose_side.py --desk RECORD SINCE UNTIL      # at most 40 thoughts, two ways, twice: 160 whole thoughts, four at a time, some three minutes; the record keeps no pictures, so without them
    python3 -B whose_side.py --desk RECORD SINCE UNTIL --check      # how many of the record's thoughts were told such a side, and how many of their own answers said one; asks nobody
    python3 -B whose_side.py --test

`--desk` is S+B's quiet desk as for `one_small_thing.py`. Asked are only thoughts whose own moment says a side of somebody's head, eyes or hands. **No words come out, only numbers.**
- `today`: as recorded.
- `fact`: one fact more beside `seeing` (FACT). No "don't": a page that forbids a word brings it up.

**Bars, set on 2 January, 16:20, before any run:**

| | |
|---|---|
| of 80 answers today, those that say such a side in any line | at least 16, else the sentence isn't needed and stays out |
| with the fact | at most a quarter as many |
| answers that say on which side a *thing* stands | no fewer than today less 20 of 100, where today has ten |
| answers that are a whole record | no fewer than today less 2 |

*It can't show* what a thought does with the picture before it, which it has on the lamp, whether the side was wrong in each case, nor a talk in which somebody asks. Read by a pattern (SIDE, BODY), which nobody has checked against the lines by hand: whoever runs it, please look at ten."""
import argparse
import concurrent.futures
import datetime
import re

import later_acts as N
import waits_for as W

LABEL = 'seeing: ... (what the moment shows, as it shows it: "they looked at you")'
FACT = 'seeing: ... (what the moment shows, as it shows it: "they looked at you"; that somebody looks, leans or reaches to the left or the right is a guess of your eyes, and every second time it was the other side, while where a thing stands was nearly always so)'
WAYS, ROUNDS, MOST = ("today", "fact"), 2, 40
SIDE = re.compile(r"\b(?:to|on|at|towards?|from|in) (?:(?:the|their|his|her|its|my|your) )?(?:left|right)\b(?! (?:now|away|here|there|at|next|beside|in front|behind|after|before))"
                  r"|\b(?:left|right)(?: of|[- ]hand|[- ]arm|[- ]side|[- ]elbow|[- ]shoulder|wards?)\b|\b(?:look|glanc|turn|lean|reach|gaz|point)\w* (?:left|right)\b(?! (?:now|away|here|there|at))", re.I)
BODY = re.compile(r"\b(?:head|eyes?|gaze|face|chin|hands?|arms?|fingers?|elbow|shoulder|they|them|somebody|someone|person|man|woman)\b|\b(?:look|glanc|turn|lean|reach|gaz|point|tilt)\w*", re.I)
OWN = re.compile(r"^\W*look *:", re.I)


def sides(text):
    """(says a side of somebody, says one of a thing): by the clause it stands in. A look the lamp itself wishes for is neither."""
    who = what = False
    for line in text.split("\n"):
        for clause in re.split(r"[,;.()]| and | while ", line) if not OWN.match(line) else ():
            if SIDE.search(clause):
                body = bool(BODY.search(clause))
                who, what = who or body, what or not body
    return who, what


def is_told(messages):
    last = messages[-1]["content"]
    text = last if isinstance(last, str) else "\n".join(part.get("text", "") for part in last)
    return sides(text)[0]


def asks(messages, way):
    if way == "today":
        return messages
    return [{**one, "content": one["content"].replace(LABEL, FACT)} if isinstance(one["content"], str) else one for one in messages]


def has_page(messages):
    return any(isinstance(one["content"], str) and one["content"].count(LABEL) == 1 for one in messages)


def one(job, ask):
    messages, way = job
    try:
        return ask(asks(messages, way), 0.7, 500)[1]
    except W.FAULTS as why:
        print(f"left out: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
        return None


def verdict(asked, answers):
    count = {way: [0, 0, 0, 0] for way in WAYS}
    for (_, way), text in zip(asked, answers):
        if text is not None:
            for at, hit in enumerate((True, *sides(text), W.is_whole(text))):
                count[way][at] += hit
    print("| | answers | say a side of somebody | say a side of a thing | a whole record |\n|---|---:|---:|---:|---:|")
    for way in WAYS:
        print(f"| {way} | " + " | ".join(map(str, count[way])) + " |")
    today, fact = (count[way] for way in WAYS)
    if min(today[0], fact[0]) < 0.95 * len(asked) / 2 or len(asked) < 80:
        word = "no verdict"
    elif today[1] * 80 < 16 * today[0]:
        word = "NOT NEEDED"
    else:
        word = "HELD" if 4 * fact[1] <= today[1] and (today[2] < 10 or 5 * fact[2] >= 4 * today[2]) and fact[3] >= today[3] - 2 else "MISSED"
    print(f"\n**{word}**")
    return word


def jobs(picked):
    return [(messages, way) for messages in picked for way in WAYS for _ in range(ROUNDS)]


def test():
    for text, want in (("seeing: they look down to the left", (True, False)), ("seeing: a pen in their right hand", (True, False)), ("seeing: a cup to the left of the laptop", (False, True)), ("seeing: they left the desk right now", (False, False)),
                       ("- look: left", (False, False)), ("thought: all is right", (False, False)), ("seeing: they type, a cup on the right", (False, True)), ("attending: person, glancing left", (True, False)), ("seeing: cup right of the laptop", (False, True)), ("awareness: somebody looks at me right away", (False, False))):
        assert sides(text) == want, (text, sides(text))
    page = (N.M.LAMP / "thought/record.md").read_text(encoding="utf-8")
    assert page.count(LABEL) == 1, "the page that is built"
    moments = [[{"role": "system", "content": page}, {"role": "user", "content": f"{n}: they look to the left"}] for n in range(30)]
    assert all(map(is_told, moments)) and all(map(has_page, moments)) and "every second time" in asks(moments[0], "fact")[0]["content"] and asks(moments[0], "today") == moments[0]
    record = "\n".join(f"{label}: nothing" for label in W.LABELS) + "\nwaits for: nothing\nactions: none"

    def lamp(today=True, fact=False, thing=True):
        def ask(messages, heat, most):
            new = "every second time" in messages[0]["content"]
            seen = "they look to the left" if (fact if new else today) else "they look down"
            return 1.0, record.replace("seeing: nothing", f"seeing: {seen}" + ("; a cup on the right" if thing or not new else ""))
        return ask
    run = lambda some=moments, **how: verdict(jobs(some), [one(job, lamp(**how)) for job in jobs(some)])  # noqa: E731
    assert run() == "HELD" and run(fact=True) == "MISSED" and run(today=False) == "NOT NEEDED" and run(moments[:5]) == "no verdict" and run(thing=False) == "MISSED"
    print("test: green")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("--desk", nargs=3, metavar=("RECORD", "SINCE", "UNTIL"))
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    record, *span = given.desk
    since, until = (1_000 * datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=N.M.ZONE).timestamp() for text in span)
    found = [thought for thought in N.thoughts(record, since, until) if has_page(thought[1])]
    told = [thought for thought in found if is_told(thought[1])]
    print(f"{len(found)} thoughts with the page, {len(told)} told a side of somebody; the lamp's own answers said one in {sum(sides(thought[2])[0] for thought in told)} of these and in {sum(sides(thought[2])[0] for thought in found)} of all.")
    if given.check:
        return None
    asked = jobs([thought[1] for thought in N.evenly(told, MOST)])
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        verdict(asked, list(four.map(lambda job: one(job, W.call), asked)))
    return None


if __name__ == "__main__":
    main()
