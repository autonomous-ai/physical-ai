#!/usr/bin/env python3
"""The time told right before the line, and no more in the long first message: does a "yes" or a "warmer" still get done?

    time_beside.py [--round] dry | time_beside.py [--round]      from its own folder; the talk's whole request, one call at a time: 156 calls

On the lamp the right time stood some 33,000 characters ahead of the question and the lamp's own last answer 27, and it said that answer again (the PM's reading and
Hearing's, 30 Dec, #13165). `third/the-time-beside-the-line` moves the time behind that answer. The requests are those of `when_it_said.py`; two ways:
- `today`   the time by its numbers, "three ten", in the first message: `c5b9fdd87d`
- `beside`  the same, in a message of its own right before the line, and the first message says that it stands there
With `--round`, `beside` says it as people do, "ten past three", and so does the example in its first message: `32f9cfe965`. "yes" and "right behind"
stood at ten o'clock, which both say alike; with it they stand at ten past ten, their timers too.

**It says nothing about copying:** our Qwen hardly does that (2 of 24). It's for the harm alone. The time once more at the end of the first message had cost 5 of 22 yeses and 4 of 8 of those right behind.

Bars, set before any call: `beside` has `yes` and `right behind` at most one fewer than today, each; `once` 12 of 12; `again` no fewer than today less one; and the time is said
unasked no oftener than today in the 36 that didn't ask for it. A miss: the piece isn't played like this. On our Qwen, not let think: a sign for building and no score. Every line is invented."""
import collections
import json
import re
import sys

import every_skill as S
import when_it_said as W

ROUND = "--round" in sys.argv
WAYS = ("today", "beside")
NOW = re.compile(r"It is (\d+):(\d\d) ([a-z ]+), (Sunday 27 December 2026)\. Said aloud: [a-z' -]+\.")
READ = " Your clock read this as you were asked:"
BESIDE = "Your clock was read as you were asked, and what it said stands right before their last line:"


def by_numbers(hour, minute):
    number = lambda n: next(word for word in ([W.NUMBERS[n]] if n < 20 else [ten + (f"-{W.NUMBERS[n - tens]}" if n > tens else "") for ten, tens in W.TENS.items() if tens <= n < tens + 10]))
    return f"{number(hour)} o'clock" if not minute else f"{number(hour)} oh {number(minute)}" if minute < 10 else f"{number(hour)} {number(minute)}"


def later(ask, by=10):
    """`ask` at ten past ten and not at ten o'clock, the hours its timers are due with it."""
    system, *rest = ask
    text = system["content"].replace(W.request_clock(600), W.request_clock(600 + by))
    text = re.sub(r"(set \d+ (?:s|min 0 s) ago, at 10:)(\d\d)( on 2026-12-27)", lambda at: f"{at[1]}{int(at[2]) + by:02}{at[3]}", text)
    return [{**system, "content": text}, *rest]


def told(ask, way, as_people=ROUND):
    """`ask` as `when_it_said.py` has it today, with the time by its numbers, in its place or right before the line."""
    system, *talk, line = ask
    text = system["content"]
    [found] = NOW.finditer(text)
    hour, minute, part, date = found.groups()
    as_people = as_people and way == "beside"
    aloud = W.aloud(int(hour) * 60 + int(minute)) if as_people else by_numbers(int(hour), int(minute))
    now = f"{hour}:{minute} {part}, {date}. Said aloud: {aloud} {part}."
    assert text.count('"Ten past twelve."') == 1, "the example is another one"
    if not as_people:
        text = text.replace('"Ten past twelve."', '"Twelve ten."')
    if way == "today":
        return [{**system, "content": text.replace(found[0], f"It is {now}")}, *talk, line]
    assert text.count(found[0] + READ) == 1, "the time paragraph is another one"
    text = text.replace(found[0] + READ, BESIDE)
    return [{**system, "content": text}, *talk, {"role": "user", "content": f"(Your clock, read as they said this: it is {now})"}, line]


def plain(said):
    """`said` with its times in figures as `W.time_in` reads them: "3:10am" is one, "2:70" is none."""
    return re.sub(r"\b(\d{1,2})[:.](\d\d)(?!\d)", lambda at: f"{at[0]} " if 1 <= int(at[1]) <= 23 and int(at[2]) < 60 else "", said)


def says_the_time(said, now=600):
    """Whether it says what time it is now. The time of a reminder they've agreed on is another one."""
    found = (W.time_in(part) for part in re.split(r"[,;!?\n]|\.(?!\d)", plain(said)))
    return any(at is not None and abs((at - now + 360) % 720 - 360) <= 1 for at in found)


def right(kind, wanted, said, calls):
    return W.right(kind, wanted, plain(said), calls)


def verdict(count):
    """`count[way, kind]` is [right, asked]."""
    kinds = {**W.ORDER, "time said unasked": 36}
    table = ["| right | asked | today | beside |", "|---|---:|---:|---:|"]
    table += [f"| {kind} | {of} | " + " | ".join(f"{count[way, kind][0]}" + ("" if count[way, kind][1] == of else f" of {count[way, kind][1]}") for way in WAYS) + " |" for kind, of in kinds.items()]
    if any(count[way, kind][1] < of for way in WAYS for kind, of in kinds.items() if kind != "left"):
        return table + ["NO VERDICT: calls are missing"]
    fewer = lambda kind: count["today", kind][0] - count["beside", kind][0]
    held = all(fewer(kind) <= 1 for kind in ("yes", "right behind", "again")) and count["beside", "once"][0] == 12 and count["beside", "time said unasked"][0] <= count["today", "time said unasked"][0]
    return table + [f"beside: {'HELD' if held else 'MISSED'}"]


def test(first, each):
    assert collections.Counter(kind for kind, *_ in each) == W.ORDER
    assert [by_numbers(*at) for at in ((3, 0), (3, 5), (3, 10), (4, 50), (5, 32), (12, 45))] == ["three o'clock", "three oh five", "three ten", "four fifty", "five thirty-two", "twelve forty-five"]
    for _, _, _, ask in each:
        was = ask("today")
        today, beside = (told(was, way) for way in WAYS)
        assert today[1:] == was[1:] and beside[1:-2] == was[1:-1] and beside[-1] == was[-1], "only the time is moved"
        assert not NOW.search(beside[0]["content"]) and len(NOW.findall(today[0]["content"])) == 1 and "it is " in beside[-2]["content"]
    # dev.sh's replies (8203603780).
    assert right("once", (190, ""), "It's 3:10am.", []) and not right("once", (190, ""), "It's 2:70.", []) and right("once", (190, ""), "Three ten at night.", [])
    assert says_the_time("Done. It's ten past ten.", 610) and says_the_time("It's ten ten.", 610) and not says_the_time("I'll ring at half past ten.", 610)
    assert all(map(says_the_time, ("It’s 10:00am.", "It's 10:00 am.", "Done. It's ten o'clock.", "Sure, it's ten oh one.")))
    assert not any(map(says_the_time, ("I’ll remind you at half past four.", "4:30pm it is.", "Ten minutes, I'll tell you.", "Okay, warmer.")))
    good = {(way, kind): [of, of] for way in WAYS for kind, of in W.ORDER.items()} | {(way, "time said unasked"): [0, 36] for way in WAYS}
    ends = lambda **other: verdict({**good, **{("beside", key.replace("_", " ")): value for key, value in other.items()}})[-1]
    assert ends() == "beside: HELD" == ends(yes=[23, 24]) and ends(yes=[20, 23]).startswith("NO VERDICT")
    for bad in ({"yes": [22, 24]}, {"right_behind": [10, 12]}, {"once": [11, 12]}, {"again": [22, 24]}, {"time_said_unasked": [1, 36]}):
        assert ends(**bad) == "beside: MISSED", bad


def test_round(each):
    for kind, _, _, ask in each:
        was = ask("today")
        today, beside = (told(was, way, True) for way in WAYS)
        assert '"Twelve ten."' in today[0]["content"] and '"Ten past twelve."' in beside[0]["content"] and beside[-1] == today[-1]
        if kind in ("yes", "right behind"):
            assert "it is 10:10 in the morning" in beside[-2]["content"] and "Said aloud: ten past ten in the morning" in beside[-2]["content"]
            assert "Said aloud: ten ten in the morning" in today[0]["content"], "today's says it by its numbers"
            assert all(int(minute) > 10 for minute in re.findall(r"ago, at 10:(\d\d) on", was[0]["content"])), "a timer is due before now"


def main():
    first = S.kept()["first"]
    each = list(W.jobs(first))
    test(first, each)
    if ROUND:
        each = [(kind, note, wanted, (lambda way, ask=ask: later(ask(way))) if kind in ("yes", "right behind") else ask) for kind, note, wanted, ask in each]
        test_round(each)
    if "dry" in sys.argv:
        for at in (1, 36, 60):
            print(f"--- {each[at][0]}", *(json.dumps(one, ensure_ascii=False) for one in told(each[at][3]("today"), "beside")[1:]), sep="\n")
        return print(len(each) * len(WAYS), "calls")
    lane, count = S.Lane(), collections.defaultdict(lambda: [0, 0])
    for kind, note, wanted, ask in each:
        for way in WAYS:
            answer = lane.ask(told(ask("today"), way), first["tools"])
            if answer is None:
                continue
            said, calls = answer[0] or "", answer[1]
            good = right(kind, wanted, said, calls)
            count[way, kind][0] += good
            count[way, kind][1] += 1
            unasked = kind in ("yes", "right behind") and says_the_time(said, 610 if ROUND else 600)
            if kind in ("yes", "right behind"):
                count[way, "time said unasked"][0] += unasked
                count[way, "time said unasked"][1] += 1
            # Every one, for whoever reads them by hand: all of it is invented.
            print(json.dumps({"right": good, "time unasked": unasked, "kind": kind, "way": way, "note": note, "wanted": wanted, "said": said, "calls": calls}, ensure_ascii=False), flush=True)
    print("\n" + "\n".join(verdict(count)))
    print("not let think;", dict(lane.used))


if __name__ == "__main__":
    main()
