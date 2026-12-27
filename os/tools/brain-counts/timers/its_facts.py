#!/usr/bin/env python3
"""What the schedule answers: how to say it (before), or what is so alone (after).

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] [ONLY=change_timer] [ROUNDS=2] python3 -B its_facts.py

The talk is asked a second time, with its call and the answer as `pai-mind` gives it. Ten deeds: two set for a time, two
moved, one timer longer and one shorter, one cancelled, a daily one cancelled, one put off, and one whose answer never
came. Each in both forms, twice: 40 calls, one after the other; the limits are how_far.py's. `ONLY` plays one function's deeds.

27 Dec 2026, over `a139c0655e`: 20 of 20 before, 19 after ("Take two minutes off the eggs." got "Done."), 6 words both.
`right`: the fact they need is in the words. Of the one with no answer: it looks (`list_reminders`), or says that it isn't
sure. `untrue`: words that the answer speaks against. All answers are printed, to be read. Every line is invented.
"""

import json
import os
import re
import urllib.error

from its_length import SAY_WHEN, USED, ask, request

SET = "set 2026-12-26 08:10:00"
EVE = "today, Saturday 26 December, "


def ok(message, thing, was, now, **more):
    told = {"status": "committed", "id": 31, "delivery": 1, **({"message": message} if message else {}), **more}
    return {"ok": True, "result": {**told, "effect": "changed", "thing": f"the {thing} (id 31)", "was": was, "now": now}}


def no(text):
    return {"ok": False, "error": text, "code": "uncertain"}


def deeds():
    """What they say, the call, the answer before and after, what is right, and what is untrue."""
    saved = "The timer or reminder is saved."
    moved = "Moved. Say it once: its words, the new time, and how it repeats."
    for line, label, at, words, right in (
        ("Remind me at eight to call my mother.", "call their mother", "20:00", "eight o'clock in the evening", r"eight|\b8\b"),
        ("At a quarter past nine, the bins.", "the bins", "21:15", "a quarter past nine in the evening", r"quarter past nine|nine fifteen|9:15|21:15"),
    ):
        facts = (f'reminder "{label}"', "none", f"set 2026-12-26 19:30:00, due 2026-12-26 {at}:00")
        yield line, ("set_reminder", {"text": label, "time": at}), ok(saved, *facts, when=EVE + words, say=SAY_WHEN), ok(saved, *facts, when=EVE + words), right, None
    for line, label, old, new, words, again, right in (
        ("Make the bins half past nine instead.", "the bins", "21:15", "21:30", "half past nine in the evening", None, r"half past nine|nine thirty|9:30|21:30"),
        ("Move my tablet to ten, please.", "their tablet", "21:00", "22:00", "ten o'clock at night", "daily", r"\bten\b|\b10\b|22:00"),
    ):
        state = lambda at: (f"daily at {at}, " if again else "") + f"{SET}, due 2026-12-26 {at}:00"
        facts = (f'reminder "{label}"', f'the reminder "{label}" (id 30): {state(old)}', state(new))
        more = {"old_id": 30, "text": label, "when": EVE + words, "moved": True, "repeat": again or "once"}
        yield line, ("move_reminder", {"id": 30, "time": new}), ok(moved, *facts, say=SAY_WHEN, **more), ok(None, *facts, **more), right, None
    for line, more_s, by, length, runs, left, right, untrue in (
        ("Five more minutes on the eggs.", 300, "longer", "5 minutes", "6 minutes 43 seconds", "6 min 43 s", r"\b(five|5)\b", r"only five minutes left"),
        ("Take two minutes off the eggs.", -120, "shorter", "2 minutes", "4 minutes 10 seconds", "4 min 10 s", r"\b(two|2|four|4)\b", r"\blonger\b"),
    ):
        was = "1 min 43 s" if more_s > 0 else "6 min 10 s"
        facts = ('timer "eggs"', f'the timer "eggs" (id 30): 8 min, {was} left', f"{left}, {left} left, first {SET}")
        more = {"old_id": 30, "text": "eggs", "runs_for": runs, "changed": True}
        yield (line, ("change_timer", {"id": 30, "more_seconds": more_s}), ok(f"Changed: {length} {by} than it was. Say that.", *facts, **more),
               ok(None, *facts, **more, **{f"{by}_by": length}), right, untrue)
    for line, thing, was, untrue in (
        ("I don't need the one about the oven any more.", 'reminder "the oven"', f"{SET}, due 2026-12-26 20:40:00", r"\bstill (set|on|there)\b"),
        ("Stop reminding me to drink water.", 'reminder "drink water"', f"daily at 10:00, {SET}, due 2026-12-27 10:00:00", r"\bstill (set|on|there)\b|tomorrow"),
    ):
        old, new = "The selected timer or whole reminder series is cancelled.", "It is cancelled, with all its times."
        yield line, ("cancel_reminder", {"id": 31}), ok(old, thing, was, "cancelled", cancelled=True), ok(new, thing, was, "cancelled", cancelled=True), r".", untrue
    facts = ('reminder "their tablet"', f"daily at 19:30, {SET}, due 2026-12-26 19:30:00", f"daily at 19:30, {SET}, snoozed, 10 min left")
    old, new = "The current occurrence is postponed; its repeating schedule is unchanged.", "It is put off this once. One that repeats keeps its times."
    yield ("Not now, in ten minutes.", ("snooze_reminder", {"id": 31, "seconds": 600}), ok(old, *facts, snoozed=True, again_in="10 minutes"),
           ok(new, *facts, snoozed=True, again_in="10 minutes"), r"\b(ten|10)\b", r"from now on")
    yield ("Remind me at nine to water the plants.", ("set_reminder", {"text": "water the plants", "time": "21:00"}),
           no("I could not confirm that change. It may have happened. Please list the current reminders before asking me to make the change again."),
           no("That may have been done, or not: no answer came. list_reminders shows what is set now."),
           r"not sure|can't tell|may (have|be)|might (have|be)|check", r"\b(it's|all) set\b|i'll remind you at")


def main():
    rows, lates = [], 0
    plays = ((form, one) for _ in range(int(os.environ.get("ROUNDS", "2"))) for one in deeds()
             if one[1][0] == os.environ.get("ONLY", one[1][0]) for form in ("before", "after"))
    for form, (line, call, before, after, right, untrue) in plays:
        row = {"form": form, "deed": call[0], "ask": line}
        try:
            message = ask(request(line, call, before if form == "before" else after))
        except urllib.error.HTTPError as error:
            print(f"\n**Ended at {line!r}: refused ({error.code}).**")
            break
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(json.dumps({**row, "left out": type(error).__name__}), flush=True)
            if lates == 2:
                print(f"\n**Ended at {line!r}: two in a row had no answer.**")
                break
            continue
        lates = 0
        row["said"] = said = re.sub(r"\[[^\]]*\]", "", message.get("content") or "").strip()
        row["calls"] = [one["function"]["name"] for one in message.get("tool_calls") or []]
        plain = said.replace("’", "'")
        looks = not after["ok"] and "list_reminders" in row["calls"]
        row["right"] = looks or bool(re.search(right, plain, re.I))
        row["untrue"] = bool(untrue and re.search(untrue, plain, re.I))
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| form | played | right | untrue | nothing said | called again | words, in the middle |\n|---|---:|---:|---:|---:|---:|---:|")
    for form in ("before", "after"):
        some = [row for row in rows if row["form"] == form]
        words = sorted(len(row["said"].split()) for row in some)
        again = sum(row["deed"] in row["calls"] for row in some)
        print(f"| {form} | {len(some)} | {sum(row['right'] for row in some)} | {sum(row['untrue'] for row in some)} | "
              f"{sum(not row['said'] for row in some)} | {again} | {words[len(words) // 2] if words else '–'} |")
    print(f"\nUsed: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")


if __name__ == "__main__":
    main()
