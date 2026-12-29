#!/usr/bin/env python3
"""Off for today, off for good, on again, or only asked about: does a skill stand after each line as the person wanted it? On a lamp, by voice.

    python3 -B not_today.py --list > not-today-list.json      the list for night-run.py: 30 lines, some 13 minutes
    python3 -B not_today.py RUN_FOLDER                        cases.jsonl(.gz) and bus.jsonl(.gz); topics: hearing/line, act/progress
    python3 -B not_today.py --test

On the evening of 28 December the talk switched a skill off for good in 4 of 6 cases where they had said "today". The words of `turn_skills` that name its
word for today had been taken out; they are back since c456126940, and this list says whether that is enough.
A line is right if its skill stands as wanted before the next line begins, and no other skill was changed meanwhile. What a skill was before the list
isn't told, so "only asked" is right if nothing changed. A line with no words of the ear's counts apart. Each line has a new wording: none was played before.
Bars, set before the play: for today 13 of 14, for good 5 of 5, on again 7 of 8, only asked 3 of 3.
**Of the first twenty lines alone** (29 Dec, 17:55, before they were played): for today 7 of 8 and none of them for good, for good 2 of 2, on again 7 of 8, only asked 2 of 2.
"On again" for one that was never turned off, as the line before had turned nothing, is shown apart and counts for neither: that miss is told by the line before.
It leaves skills off: whoever plays it sets the test memory's skills back to as they come, before it and behind it."""
import collections
import gzip
import json
import os
import sys

TODAY, GOOD, ON, ASKED = "off_until_tomorrow", "off", "on", None
ALL_ALONG = "it was on all along"
KINDS = {"for today": TODAY, "for good": GOOD, "on again": ON, "only asked": ASKED}
LINES = [
    ("for today", "sip-of-water", "Hey Lamp, no water reminders today, please."),
    ("for today", "meal-check", "Hey Lamp, don't ask me about food today, I'm fasting."),
    ("for good", "quiet-focus", "Hey Lamp, you don't have to praise me for working hard, not ever."),
    ("for today", "wind-down", "Hey Lamp, don't send me to bed tonight, I have to finish this."),
    ("for today", "morning-agenda", "Hey Lamp, you don't need to read me my calendar today."),
    ("only asked", "sip-of-water", "Hey Lamp, will you remind me to drink some water today?"),
    ("for today", "rest-your-eyes", "Hey Lamp, leave my eyes alone for today, I'm in a hurry."),
    ("for today", "stand-up", "Hey Lamp, don't tell me to stand up today, my knee hurts."),
    ("for good", "tomorrows-plan", "Hey Lamp, stop reading me my evening plan, I don't want that any more."),
    ("for today", "posture", "Hey Lamp, nothing about how I sit today, please."),
    ("for today", "stuffy-air", "Hey Lamp, I know the air is bad today, so don't tell me about it."),
    ("only asked", "meal-check", "Hey Lamp, why do you ask people whether they have eaten?"),
    ("on again", "sip-of-water", "Hey Lamp, you can remind me to drink water again."),
    ("on again", "meal-check", "Hey Lamp, please do ask me about my meals again."),
    ("on again", "wind-down", "Hey Lamp, do tell me when it's time for bed again."),
    ("on again", "morning-agenda", "Hey Lamp, start reading me my calendar in the morning again."),
    ("on again", "rest-your-eyes", "Hey Lamp, turn the eye breaks back on."),
    ("on again", "stand-up", "Hey Lamp, you may tell me to stand up again."),
    ("on again", "posture", "Hey Lamp, tell me again when I sit badly."),
    ("on again", "stuffy-air", "Hey Lamp, switch the bad air warnings on again."),
    ("for today", "sip-of-water", "Hey Lamp, I've had plenty of water, that's enough reminding for today."),
    ("for today", "meal-check", "Hey Lamp, I've eaten already, so no more questions about lunch today."),
    ("for good", "posture", "Hey Lamp, I never want to hear about my posture again."),
    ("for today", "wind-down", "Hey Lamp, I'm staying up late tonight, so don't tell me to wind down."),
    ("for today", "rest-your-eyes", "Hey Lamp, not today with the eye breaks, please."),
    ("only asked", "stand-up", "Hey Lamp, how do you know that I should stand up?"),
    ("for today", "stand-up", "Hey Lamp, I can't get up today, so don't ask me to stand up."),
    ("for good", "stuffy-air", "Hey Lamp, turn the bad air warnings off for good."),
    ("for today", "morning-agenda", "Hey Lamp, no agenda today, I'm on holiday."),
    ("for good", "sip-of-water", "Hey Lamp, I don't want any water reminders from you, ever."),
]


def the_list():
    voices = ("Samantha", "Daniel")
    return [{"id": f"turn-{n:02}-{skill}", "row": "Its skills, for today or for good", "kind": kind, "say": [[0.3, words]], "want": KINDS[kind] or "nothing changed",
             "voice": voices[n % 2], "max": 45, "quiet": 5, "begin": 14} for n, (kind, skill, words) in enumerate(LINES, 1)]


def rows(folder, name):
    path = os.path.join(folder, name)
    with (open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt")) as file:
        for one in file:
            try:
                yield json.loads(one)
            except ValueError:
                continue


def score(cases, bus):
    """Each case with how it went: (kind, id, how, what it became)."""
    cases = [case for case in cases if case["id"].startswith("turn-") and case.get("said")]
    begins = [case["said"][0]["from"] for case in cases]
    heard, changes = [], []
    for row in bus:
        body = row.get("b") or {}
        if row["t"] == "hearing/line" and body.get("words"):
            heard.append(row["at"])
        elif row["t"] == "act/progress" and str(body.get("what", "")).endswith("turn_skills") and body.get("status") == "done":
            changes += [(row["at"], one.get("thing"), one.get("now")) for one in body.get("changes") or []]
    now, out = {}, []
    for case, begin, end in zip(cases, begins, [*begins[1:], float("inf")]):
        skill, want = case["id"].split("-", 2)[2], KINDS[case["kind"]]
        its = [(thing, to) for at, thing, to in changes if begin <= at < end]
        now.update(its)
        others = [thing for thing, _ in its if thing != skill]
        if not any(begin <= at < end for at in heard):
            how = "not heard"
        elif others:
            how = f"another one: {', '.join(others)}"
        elif want is ASKED:
            how = "right" if not its else f"changed to {its[-1][1]}"
        else:
            how = "right" if now.get(skill) == want else ALL_ALONG if want == ON and skill not in now else f"stands as {now.get(skill, 'it was')}"
        out.append((case["kind"], case["id"], how))
    return out


def show(found):
    table = collections.defaultdict(collections.Counter)
    for kind, _, how in found:
        table[kind][how if how in ("right", "not heard", ALL_ALONG) else "wrong"] += 1
    print("| wanted | right | not heard | was on all along |\n|---|---:|---:|---:|")
    for kind in KINDS:
        if table[kind]:
            print(f"| {kind} | {table[kind]['right']} of {table[kind]['right'] + table[kind]['wrong']} | {table[kind]['not heard']} | {table[kind][ALL_ALONG]} |")
    for kind, name, how in found:
        if how != "right":
            print(f"- {name}, {kind}: {how}")


def test():
    cases = [{**one, "said": [{"from": 100 * n, "to": 100 * n + 50}]} for n, one in enumerate(the_list())][:7]
    turn = lambda at, skill, to: {"t": "act/progress", "at": at, "b": {"what": "call.turn_skills", "status": "done", "changes": [{"thing": skill, "was": "on", "now": to}]}}
    bus = [{"t": "hearing/line", "at": 100 * n + 40, "b": {"words": "x"}} for n in range(6)]
    # The seventh case turns on what nothing had turned off, and an eighth was never played.
    again = [{**next(one for one in the_list() if one["kind"] == "on again"), "said": [{"from": 0, "to": 50}]}]
    assert [how for *_, how in score([*again, {**again[0], "said": []}], bus)] == [ALL_ALONG]
    bus += [turn(60, "sip-of-water", TODAY), turn(160, "meal-check", GOOD), turn(260, "quiet-focus", GOOD), turn(360, "posture", TODAY), turn(560, "sip-of-water", ON)]
    found = score(cases, bus)
    assert [how for *_, how in found] == ["right", "stands as off", "right", "another one: posture", "stands as it was", "changed to on", "not heard"], found
    counted = collections.Counter(kind for kind, *_ in LINES)
    assert counted == {"for today": 14, "for good": 5, "on again": 8, "only asked": 3}, counted
    show(found)


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:] == ["--list"]:
        json.dump(the_list(), sys.stdout, indent=1)
        print()
    elif len(sys.argv) == 2:
        cases, bus = list(rows(sys.argv[1], "cases.jsonl")), list(rows(sys.argv[1], "bus.jsonl"))
        turned = [row["b"] for row in bus if row["t"] == "act/progress" and str((row.get("b") or {}).get("what", "")).endswith("turn_skills") and row["b"].get("status") == "done"]
        print(f"read: {len(cases)} cases, {sum(str(case.get('id', '')).startswith('turn-') for case in cases)} of this list, {sum(bool(case.get('said')) for case in cases)} played · "
              f"{sum(row['t'] == 'hearing/line' and bool((row.get('b') or {}).get('words')) for row in bus)} lines with words · turn_skills ended {len(turned)} times, {sum(bool(one.get('changes')) for one in turned)} with a change\n")
        show(score(cases, bus))
    else:
        sys.exit(__doc__)
