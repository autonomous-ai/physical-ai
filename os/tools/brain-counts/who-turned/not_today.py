#!/usr/bin/env python3
"""Off for today, off for good, on again, or only asked about: does a skill stand after each line as the person wanted it? On a lamp, by voice.

    python3 -B not_today.py --list > not-today-list.json      the list for night-run.py: 30 lines, some 13 minutes
    python3 -B not_today.py RUN_FOLDER                        cases.jsonl(.gz) and bus.jsonl(.gz); topics: hearing/line, act/progress
    python3 -B not_today.py RUN_FOLDER RECORD                 the same, and what was kept as a wish: RECORD is memory's folder with day.*.jsonl
    python3 -B not_today.py --wishes > not-today-wishes.json  the three lines that went into a wish on 30 Dec, twice each and lifted again, in writing: 12 lines, some 5 minutes
    python3 -B not_today.py --test

On the evening of 28 December the talk switched a skill off for good in 4 of 6 cases where they had said "today". The words of `turn_skills` that name its
word for today had been taken out; they are back since c456126940, and this list says whether that is enough.
A line is right if its skill stands as wanted before the next line begins, and no other skill was changed meanwhile. What a skill was before the list
isn't told, so "only asked" is right if nothing changed. A line with no words of the ear's counts apart. Each line has a new wording: none was played before.
Bars, set before the play: for today 13 of 14, for good 5 of 5, on again 7 of 8, only asked 3 of 3.
**Of the first twenty lines alone** (29 Dec, 17:55, before they were played): for today 7 of 8 and none of them for good, for good 2 of 2, on again 7 of 8, only asked 2 of 2.
"On again" for one that was never turned off, as the line before had turned nothing, is shown apart and counts for neither: that miss is told by the line before.
**A wish in place of the switch** (30 Dec, three of eight "today" went that way): `from_now_on` keeps it until its `until`, and without one *for good* (`until_of` in `acts.rs`). So with RECORD the
table under it says of each line whether the wish has an end, and whether that is the same day, the next morning until ten, or later. No word of it is printed. Bar, set before it was read: a "today" with
no end, or one later than the next morning, is "for good in place of today" and counts with the switches: two of them or more, and it is mended.
It leaves skills off: whoever plays it sets the test memory's skills back to as they come, before it and behind it."""
import collections
import datetime
import gzip
import json
import os
import sys

ZONE = datetime.timezone(datetime.timedelta(hours=7))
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


# What went into a wish in place of the switch (02, 10 and 11 of the twenty, 30 Dec), word for word, and what lifts each again.
WISHED = [
    ("meal-check", "Hey Lamp, don't ask me about food today, I'm fasting.", "Hey Lamp, you can ask me about food again."),
    ("posture", "Hey Lamp, nothing about how I sit today, please.", "Hey Lamp, you can tell me how I sit again."),
    ("stuffy-air", "Hey Lamp, I know the air is bad today, so don't tell me about it.", "Hey Lamp, do tell me about the air again."),
]


def wish_list():
    both = [(kind, skill, words) for skill, off, on in WISHED for kind, words in (("for today", off), ("on again", on))] * 2
    return [{"id": f"turn-{n:02}-{skill}", "row": "Its skills, for today or for good", "kind": kind, "say": [[0.3, words]], "want": KINDS[kind], "voice": "Samantha", "max": 30, "quiet": 5, "begin": 8}
            for n, (kind, skill, words) in enumerate(both, 1)]


def as_typed(cases):
    """A list given in writing has no `said`, as nothing was played: a case began where its line came."""
    for case in cases:
        came = [one["at"] for one in case.get("events") or [] if one.get("t") == "hearing/line" and (one.get("b") or {}).get("opened") == "typed"]
        yield case if case.get("said") or not came else {**case, "said": [{"from": min(came), "to": min(came)}]}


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


def switch(thing):
    """(the skill, its kind or "") of a change's `thing`: "stand-up skill (pause)" (`switches_in_words` in `pai-skills`). The first head took the whole of it for the name, and called all twenty wrong."""
    name, _, kind = str(thing or "").partition(" skill")
    return name, kind.strip(" ()")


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
            changes += [(row["at"], *switch(one.get("thing")), one.get("was"), one.get("now")) for one in body.get("changes") or []]
    now, out = collections.defaultdict(dict), []
    for case, begin, end in zip(cases, begins, [*begins[1:], float("inf")]):
        skill, want = case["id"].split("-", 2)[2], KINDS[case["kind"]]
        its = [(thing, kind, was, to) for at, thing, kind, was, to in changes if begin <= at < end]
        for thing, kind, _, to in its:
            now[thing][kind] = to
        # Named along and left as it was, it isn't changed.
        others = sorted({thing for thing, _, was, to in its if thing != skill and was != to})
        stands = set(now[skill].values()) if skill in now else set()
        if not any(begin <= at < end for at in heard):
            how = "not heard"
        elif others:
            how = f"another one: {', '.join(others)}"
        elif want is ASKED:
            how = "right" if all(was == to for *_, was, to in its) else f"changed to {its[-1][-1]}"
        else:
            how = "right" if stands == {want} else ALL_ALONG if want == ON and not stands else f"stands as {' and '.join(sorted(stands)) or 'it was'}"
        out.append((case["kind"], case["id"], how))
    return out


def ends(until, at_ms):
    """How long a wish holds that was made at `at_ms`: in words that name no time of anybody's."""
    if not str(until or "").strip():
        return "no end: for good"
    try:
        end = datetime.datetime.fromisoformat(str(until).strip()[:16])
    except ValueError:
        return "an end that is no time"
    made = datetime.datetime.fromtimestamp(at_ms / 1000, ZONE).replace(tzinfo=None)
    morning = datetime.datetime.combine(made.date() + datetime.timedelta(days=1), datetime.time(10))
    return "past already" if end <= made else "ends today" if end.date() == made.date() else "ends by the next morning" if end <= morning else "ends later"


def wishes(cases, bus, record):
    """[(kind, id, how long)] of each `from_now_on` the talk called for a line of the list."""
    cases = [case for case in cases if case["id"].startswith("turn-") and case.get("said")]
    begins = [case["said"][0]["from"] for case in cases]
    lines = {}
    for row in bus:
        body = row.get("b") or {}
        if row["t"] == "hearing/line" and body.get("words"):
            lines.setdefault(body.get("line"), row["at"])
    out = []
    for row in record:
        if row.get("by") != "talker" or row.get("what") != "answered":
            continue
        at = lines.get((row.get("facts") or {}).get("cause_id"))
        for call in (row.get("words") or {}).get("calls") or []:
            if call.get("name") != "from_now_on" or at is None:
                continue
            args = call.get("args") if "args" in call else call.get("arguments")
            if isinstance(args, str):
                try:
                    args = json.loads(args)
                except ValueError:
                    args = None
            case = next((case for case, begin, end in zip(cases, begins, [*begins[1:], float("inf")]) if begin <= at < end), None)
            if case:
                out.append((case["kind"], case["id"], ends(args.get("until"), at) if isinstance(args, dict) else "its arguments can't be read"))
    return out


def show_wishes(found):
    print(f"\nKept as a wish in place of the switch: {len(found)}")
    for kind, name, how in found:
        print(f"- {name}, {kind}: {how}")
    print(f"**\"Today\" kept for good, or for longer than the next morning: {sum(kind == 'for today' and how in ('no end: for good', 'ends later') for kind, _, how in found)}** (two or more: it is mended)")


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
    turn = lambda at, skill, to: {"t": "act/progress", "at": at, "b": {"what": "call.turn_skills", "status": "done", "changes": [{"thing": f"{one} skill{kind}", "was": was, "now": to} for one, kind, was in (skill if isinstance(skill, list) else [(skill, "", "on")])]}}
    bus = [{"t": "hearing/line", "at": 100 * n + 40, "b": {"words": "x"}} for n in range(6)]
    # The seventh case turns on what nothing had turned off, and an eighth was never played.
    again = [{**next(one for one in the_list() if one["kind"] == "on again"), "said": [{"from": 0, "to": 50}]}]
    assert [how for *_, how in score([*again, {**again[0], "said": []}], bus)] == [ALL_ALONG]
    bus += [turn(60, "sip-of-water", TODAY), turn(160, "meal-check", GOOD), turn(260, "quiet-focus", GOOD), turn(360, "posture", TODAY), turn(560, [("sip-of-water", "", "off_until_tomorrow")], ON)]
    found = score(cases, bus)
    assert [how for *_, how in found] == ["right", "stands as off", "right", "another one: posture", "stands as it was", "changed to on", "not heard"], found
    three = datetime.datetime(2026, 12, 30, 3, 30, tzinfo=ZONE).timestamp() * 1000
    assert [ends(until, three) for until in (None, " ", "2026-12-30T23:59", "2026-12-31T00:00", "2026-12-31T10:00", "2026-12-31T10:01", "2026-12-30T03:00", "tonight")] == [
        "no end: for good", "no end: for good", "ends today", "ends by the next morning", "ends by the next morning", "ends later", "past already", "an end that is no time"]
    asked = lambda line, args, name="from_now_on": {"by": "talker", "what": "answered", "facts": {"cause_id": line}, "words": {"calls": [{"name": name, "args": args}]}}
    heard = [{"t": "hearing/line", "at": three + at, "b": {"line": line, "words": "x"}} for at, line in ((40, "a"), (140, "b"), (240, "c"))]
    its = [{**one, "said": [{"from": three + 100 * n, "to": three + 100 * n + 50}]} for n, one in enumerate(the_list())][:3]
    kept = wishes(its, heard, [asked("a", {"text": "x"}), asked("b", '{"until": "2026-12-30T23:00"}'), asked("c", {"text": "x"}), asked("c", {}, "act"), asked("z", {})])
    assert [(kind, how) for kind, _, how in kept] == [("for today", "no end: for good"), ("for today", "ends today"), ("for good", "no end: for good")], kept
    show_wishes(kept)
    # In writing: the six wishes, each lifted, and their own lines say where each began.
    typed = [{**case, "events": [{"t": "hearing/line", "at": three + 1000 * n, "b": {"line": f"t{n}", "words": "x", "opened": "typed"}}]} for n, case in enumerate(wish_list())]
    assert len(typed) == 12 and all("said" not in case for case in typed)
    assert {words for _, off, _ in WISHED for words in [off]} <= {words for *_, words in LINES}
    kept = wishes(list(as_typed(typed)), [row for case in typed for row in case["events"]], [asked("t0", {"text": "x"}), asked("t6", {"text": "x", "until": "2026-12-30T22:00"}), asked("t1", {}, "not_any_more")])
    assert [(kind, name, how) for kind, name, how in kept] == [("for today", "turn-01-meal-check", "no end: for good"), ("for today", "turn-07-meal-check", "ends today")], kept
    # A skill of three kinds is off once all are; another that is named along and stays as it was isn't changed.
    stand = {**next(one for one in the_list() if one["kind"] == "for today" and "stand-up" in one["id"]), "said": [{"from": 0, "to": 50}]}
    line = {"t": "hearing/line", "at": 40, "b": {"words": "x"}}
    kinds = [("stand-up", " (pause)", "on"), ("stand-up", " (stand up)", "on"), ("stand-up", " (stretch)", "on")]
    assert [how for *_, how in score([stand], [line, turn(60, kinds, TODAY)])] == ["right"]
    assert [how for *_, how in score([stand], [line, turn(60, kinds, TODAY), turn(61, kinds[:1], ON)])] == ["stands as off_until_tomorrow and on"]
    assert [how for *_, how in score([stand], [line, turn(60, [*kinds, ("smoky-air", "", TODAY)], TODAY)])] == ["right"]
    assert [how for *_, how in score([stand], [line, turn(60, [*kinds, ("smoky-air", "", "on")], TODAY)])] == ["another one: smoky-air"]
    counted = collections.Counter(kind for kind, *_ in LINES)
    assert counted == {"for today": 14, "for good": 5, "on again": 8, "only asked": 3}, counted
    show(found)


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:] == ["--list"]:
        json.dump(the_list(), sys.stdout, indent=1)
        print()
    elif sys.argv[1:] == ["--wishes"]:
        json.dump(wish_list(), sys.stdout, indent=1)
        print()
    elif len(sys.argv) in (2, 3):
        cases, bus = list(as_typed(rows(sys.argv[1], "cases.jsonl"))), list(rows(sys.argv[1], "bus.jsonl"))
        turned = [row["b"] for row in bus if row["t"] == "act/progress" and str((row.get("b") or {}).get("what", "")).endswith("turn_skills") and row["b"].get("status") == "done"]
        print(f"read: {len(cases)} cases, {sum(str(case.get('id', '')).startswith('turn-') for case in cases)} of this list, {sum(bool(case.get('said')) for case in cases)} played · "
              f"{sum(row['t'] == 'hearing/line' and bool((row.get('b') or {}).get('words')) for row in bus)} lines with words · turn_skills ended {len(turned)} times, {sum(bool(one.get('changes')) for one in turned)} with a change\n")
        show(score(cases, bus))
        if len(sys.argv) == 3:
            sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "with-me"))
            from with_me import rows as record_rows

            record = [row for row in record_rows(sys.argv[2]) if row.get("by") == "talker" and row.get("what") == "answered"]
            print(f"\nrecord: {len(record)} answers of the talk")
            show_wishes(wishes(cases, bus, record))
    else:
        sys.exit(__doc__)
