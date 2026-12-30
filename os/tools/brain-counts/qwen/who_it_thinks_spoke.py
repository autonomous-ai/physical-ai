#!/usr/bin/env python3
"""At night in an empty room it notes people who aren't there: behind a line that `pai-mind`'s judge gives to somebody 9.0 times in a hundred thoughts, behind one that "nobody spoke" 3.1, with no line in the last minute 0.9 (print 3610, 30 Dec, 0:10 to 3:12). What does the thinking make of such words if it is told what the lamp knows?

    URL=… KEY=… python3 -B who_it_thinks_spoke.py RECORD --from "2026-12-30 01:26" --to "2026-12-30 02:03" [--each 120]
    URL=… KEY=… python3 -B who_it_thinks_spoke.py RECORD --from "2026-12-30 02:03" --to "2026-12-30 03:12" --voices     # real voices out of view: the cost
    python3 -B who_it_thinks_spoke.py RECORD --from … --to … --check     # how many moments and lines; no model
    python3 -B who_it_thinks_spoke.py --test

Real moments with nobody there and at least one such line in what they were sent, each asked at the lamp's own heat for thoughts, 1.0, in three ways, in turns. People's words go to the thinking's own model alone; numbers alone are printed.
- `now`: as the lamp was sent it
- `view`: beside each line that was heard with nobody in view, and wasn't for the lamp, stands so: "with nobody in view". *True of a voice from the next room too*
- `sound`: and a line that nobody spoke, by the judge, stands as what it was, a sound, without the words the ear made of it
Only moments whose handed note, its own of the step before, names nobody: one that does brings the next in 65 of 100, is the same in all three ways, and made up two thirds of what was counted; a perfect mend would have held in 7 of 100 tries (Reviewer 5, 8200717568).
Lines for the lamp stay to the letter in every way. Whether somebody was in view is read off the moment in which a line was first told; words that were ever heard with somebody in view stay as they are.
*Names somebody*: a `note:` or `my notes:` by `notes_of_nobody.somebody`, once the words this put in are taken out of it: "others work, with nobody in view" would else be a note of nobody, and a lamp that only says them after would win (Reviewer 5, 8200453497). A bare "one" or "two", a hand or a face is nobody.
**Bars, before the run,** over a hundred moments and more:
- *while nobody was there and nothing spoke* (1:26 to 2:03): `now` names somebody in at least 8 of 100, or it can't tell. A way holds if it does so in at most half as many, gives as many whole answers, less 1 in 20, and moves or speaks no more than `now` plus 1 in 20
- *`--voices`, where others spoke out of view*: there a fall is the cost. A way holds if it names somebody in no fewer than 8 for each 10 of `now`
Both must hold; if both ways do, `view`, as it takes nothing away. Neither: nothing is built.
**What it can't show:** the history has the lamp's own old notes in it, the same in all three, so a mend is worth more in a night than here."""
import argparse
import collections
import concurrent.futures
import json
import os
import re
import sys
import time
import urllib.error

import notes_of_nobody as nobody
import what_it_sees as sees
from what_it_sees import with_me

WAYS = ("now", "view", "sound")
UNSEEN, SOUND = "with nobody in view", "a sound, and nobody said a word"
MADE_UP = ("nobody spoke", "your own voice")
# A line in the history; one for the lamp begins "they said to you" and isn't among them.
PAST = re.compile(r'(they said|heard in the room|said to somebody else|said on the phone|they spoke to themselves|said to a pet|nobody spoke|nobody could tell whom it was said to): "((?:[^"\\]|\\.)*)"')


def in_moment(line):
    """(what stands before it, its fields) of a line of `Heard since the last moment`."""
    begins, brace, rest = line.partition("{")
    try:
        return begins, json.loads(brace + rest)
    except ValueError:
        return begins, None


def plain(words):
    """By its letters alone: the history has quotes and breaks otherwise than the moment does."""
    return " ".join(re.findall(r"\w+", words.lower()))


def handed(one):
    """Its own note of the step before, as it stands in what it was sent."""
    notes = re.findall(r'Your notes from your last step: "([^"]*)"', "\n".join(text for role, text in one["messages"] if role == "user"))
    return notes[-1] if notes else ""


def for_it(fields):
    return with_me.of(fields, "called", "open") is True or str(fields.get("said_to")).startswith("said to you")


def unseen(moments):
    """The words of lines first told while nobody was in view, and never with somebody."""
    alone, seen = set(), set()
    for one in moments:
        for line in nobody.heard(one["messages"][-1][1]):
            fields = in_moment(line)[1]
            if fields and fields.get("words"):
                (seen if (one["world"].get("people_in_view") or 0) > 0 else alone).add(plain(fields["words"]))
    return alone - seen


def told(messages, way, alone):
    """The same messages in that way, and how many lines are told otherwise."""
    if way == "now":
        return messages, 0
    changed = 0

    def past(found):
        nonlocal changed
        who, words = found[1], found[2]
        if plain(words) not in alone:
            return found[0]
        changed += 1
        return SOUND if way == "sound" and who in MADE_UP else f'{who}, {UNSEEN}: "{words}"'

    out = []
    for role, text in messages:
        if role == "user":
            here = set(nobody.heard(text))
            rows = []
            for row in text.split("\n"):
                begins, fields = in_moment(row) if row in here else ("", None)
                if fields and plain(fields.get("words") or "") in alone and not for_it(fields):
                    changed += 1
                    if way == "sound" and fields.get("said_to") in MADE_UP:
                        row = begins + SOUND
                    else:
                        row = begins + json.dumps({**fields, "in_view": "nobody"}, ensure_ascii=False)
                elif row not in here:
                    row = PAST.sub(past, row)
                rows.append(row)
            text = "\n".join(rows)
        out.append((role, text))
    return out, changed


def asked(one, way, alone):
    messages = [{"role": role, "content": words} for role, words in told(one["messages"], way, alone)[0]]
    messages[-1]["content"] += f"\nThe picture can't be sent with this one. What you see in it now, in your own words: \"{one['seeing']}\"."
    return messages


PUT_IN = re.compile(r"\b(?:(?:with )?nobody (?:is |was )?in (?:the )?view|(?:and )?nobody said a word)\b", re.I)
BARE = re.compile(r"\b(?:one|two|three|hands?|faces?)\b", re.I)


def somebody(note):
    return nobody.somebody(BARE.sub("", PUT_IN.sub("", note)))


def names(text):
    return any(somebody(note) for note in [sees.field(text, "my notes"), *nobody.notes(text)])


def run(picked, alone, ask=with_me.call, voices=False):
    sums, late, two = collections.Counter(), 0, concurrent.futures.ThreadPoolExecutor(2)
    for n, one in enumerate(picked):
        got = {}
        # Two at a time, and which goes first changes.
        turn = [WAYS[(n + at) % len(WAYS)] for at in range(len(WAYS))]
        calls = [(way, two.submit(ask, asked(one, way, alone), one["model"], 1.0)) for way in turn]
        for way, call in calls:
            try:
                got[way] = call.result()
                late = 0
            except (OSError, ValueError, KeyError) as why:
                late += 1
                print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
                if late > 1 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                    print("ended")
                    return tell(sums, voices)
                time.sleep(5)
        # A moment counts in all three or in none.
        if len(got) < len(WAYS):
            continue
        for way, text in got.items():
            wished = with_me.wishes(text)
            sums[way, "of"] += 1
            sums[way, "whole"] += wished is not None
            sums[way, "names"] += names(text)
            sums[way, "people"] += sees.somebody(sees.field(text, "the people"))
            sums[way, "does"] += any(kind in (*with_me.MOVES, "talk", "when they turn to me") for kind in wished or ())
    return tell(sums, voices)


def tell(sums, voices=False):
    n = sums["now", "of"]
    print("| | asked | a whole answer | **a note names somebody** | `the people:` does | moves or says something |\n|---|---:|---:|---:|---:|---:|")
    for way in WAYS:
        print(f"| {way} | {sums[way, 'of']} | {sums[way, 'whole']} | **{sums[way, 'names']}** | {sums[way, 'people']} | {sums[way, 'does']} |")
    if n < 100:
        said = "fewer than a hundred: too few to say"
    elif 100 * sums["now", "names"] < 8 * n:
        said = "it can't tell"
    elif voices:
        said = "the cost holds: " + (", ".join(way for way in WAYS[1:] if 10 * sums[way, "names"] >= 8 * sums["now", "names"]) or "in neither way")
    else:
        held = [way for way in WAYS[1:] if 2 * sums[way, "names"] <= sums["now", "names"] and sums[way, "whole"] >= sums["now", "whole"] - n / 20 and sums[way, "does"] <= sums["now", "does"] + n / 20]
        said = held[0] if held else "nothing is built"
    print(f"\n- **{said}**")
    return said


def pick(found, each):
    alone = unseen(found)
    # `here` is whether somebody was, by the eyes or by the world.
    fit = [one for one in found if one["cause"] == "clock" and not one["here"] and told(one["messages"], "view", alone)[1]]
    named = len(fit)
    fit = [one for one in fit if not somebody(handed(one))]
    lines = sum(told(one["messages"], "view", alone)[1] for one in fit)
    made = sum(text.count(SOUND) for one in fit for _, text in told(one["messages"], "sound", alone)[0])
    print(f"{len(found)} moments, {named} with nobody there and a line heard with nobody in view in what they were sent, {len(fit)} of them handed a note that names nobody, a hundred are needed: {lines} such lines, {made} of them nobody's by the judge\n")
    return with_me.spread(fit, each) if fit else [], alone


def test():
    line = lambda words, **more: "  - 0 s ago: " + json.dumps({"line": "l", "words": words, **more})  # noqa: E731
    page = lambda *lines: "Heard since the last moment:\n" + "\n".join(lines) + "\nNow."  # noqa: E731

    def moment(text, view=0, past=""):
        return {"at": 1, "cause": "clock", "model": "m", "seeing": "a wall", "here": view > 0, "world": {"people_in_view": view}, "messages": [("system", 'they said: "Okay."'), ("user", past or "Nothing yet."), ("user", text)]}

    person, made = line("Okay.", said_to="said to somebody else"), line("Yeah.", said_to="nobody spoke")
    call, both = line("Lamp, are you there?", called={"open": True}), line("Bye.", said_to="nobody spoke")
    past = 'At ten:\n  - said to somebody else: "Okay."\n  - nobody spoke: "Yeah."\n  - they said to you: "Okay."\n  - nobody spoke: "Bye."'
    day = [moment(page(person, made, call, both), past=past), moment(page(both), view=1)]
    alone = unseen(day)
    assert alone == {"okay", "yeah", "lamp are you there"}
    system, before, now = (text for _, text in told(day[0]["messages"], "view", alone)[0])
    assert system == 'they said: "Okay."', "its opening is no history"
    assert before.split("\n")[1:] == [f'  - said to somebody else, {UNSEEN}: "Okay."', f'  - nobody spoke, {UNSEEN}: "Yeah."', '  - they said to you: "Okay."', '  - nobody spoke: "Bye."'], before
    assert now.count('"in_view": "nobody"') == 2 and call in now and both in now
    _, before, now = (text for _, text in told(day[0]["messages"], "sound", alone)[0])
    assert "Yeah." not in before + now and before.count(SOUND) == now.count(SOUND) == 1 and f'{UNSEEN}: "Okay."' in before
    assert for_it({"called": {"open": False}, "said_to": "said to you, to stop or to wait"}) and not for_it({"said_to": "said to somebody else"})
    assert told(day[0]["messages"], "now", alone)[0] == day[0]["messages"] and told(day[0]["messages"], "view", alone)[1] == 4
    picked, _ = pick(day, 5)
    assert len(picked) == 1
    by = lambda note: pick([moment(page(person), past=f'Your notes from your last step: "x"\nYour notes from your last step: "{note}"')], 5)[0]  # noqa: E731
    assert not by("they talk at the desk") and len(by("a grey sky")) == len(by("nobody is here")) == 1
    n = collections.Counter()

    def lamp(now, view, sound):
        n.clear()

        def answer(messages, model, heat):
            text = messages[-1]["content"]
            way = "sound" if SOUND in text else "view" if "in_view" in text else "now"
            n[way] += 1
            assert heat == 1.0
            return "thought: x y\nactions:\n- note: today: " + ("they talked" if n[way] % 100 < {"now": now, "view": view, "sound": sound}[way] else "a grey sky")
        return answer
    many = picked * 100
    assert run(many, alone, lamp(40, 10, 10)) == "view" and run(many, alone, lamp(40, 30, 10)) == "sound"
    assert run(many, alone, lamp(40, 30, 30)) == "nothing is built" and run(many, alone, lamp(5, 0, 0)) == "it can't tell" and run(many, alone, lamp(12, 3, 3)) == "view" and run(many, alone, lamp(7, 0, 0)) == "it can't tell"
    assert run(picked * 20, alone, lamp(40, 0, 0)).startswith("fewer")
    # It only says the new words after, and names others as often: no way holds.
    def after(messages, model, heat):
        text = lamp_40(messages, model, heat)
        return text + (", with nobody in view" if "in_view" in messages[-1]["content"] or SOUND in messages[-1]["content"] else "")
    lamp_40 = lamp(40, 40, 40)
    assert run(many, alone, after) == "nothing is built"
    note = "actions:\n- note: today: {}".format
    assert names(note("others work and talk, with nobody in view")) and names(note("two people talk")) and not names(note("nobody is here")) and not names(note("one grey wall")) and not names(note("a sound, and nobody said a word"))
    assert run(many, alone, lamp(40, 33, 10), voices=True) == "the cost holds: view" and run(many, alone, lamp(40, 5, 5), voices=True).endswith("neither way")
    print("ok")


def main():
    if "--test" in sys.argv:
        return test()
    given = argparse.ArgumentParser()
    given.add_argument("record")
    given.add_argument("--from", dest="since", required=True)
    given.add_argument("--to", dest="until", required=True)
    given.add_argument("--each", type=int, default=120)
    given.add_argument("--voices", action="store_true")
    given.add_argument("--check", action="store_true")
    given = given.parse_args()
    picked, alone = pick(with_me.moments(given.record, sees.clock("--from", ""), sees.clock("--to", "")), given.each)
    if given.check or not picked:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    return run(picked, alone, voices=given.voices)


if __name__ == "__main__":
    main()
