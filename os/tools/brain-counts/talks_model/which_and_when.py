#!/usr/bin/env python3
"""Which model answered each ask of the talk, how soon it began, how it ended and what it called? From the lamp's own record; no model is asked, no word is printed, nothing written.

    python3 -B which_and_when.py RECORD...        each a folder with `day.*.jsonl`, packed or plain, or one such file
    python3 -B which_and_when.py --test

Read: the talk's rows (`mind/src/record.rs`: `answered`, by the talker, with `model`, `first_ms`, `ended`, `calls`). `first_ms` counts from the moment the talk takes the
answer up. **In round 1 that isn't the model's own time:** an answer begun early has come in part or whole by then, and 0 ms means that it was ready (the middle of 131 on
29 December). Rounds 2 and 3 are asked there and then, so theirs is. For all asks take `slow_answers/second_round.py`, which reads the service's own journal.
**Bar, set before the run:** begun within 500 ms, 9 of 10, as the row's "A 10 is" has it. An ask let go before its first piece (`cut`) says nothing of the model and stands apart.
Every row that finds no place is counted and printed. *Whether a call was the right one isn't in the record:* that is for lists that say what is wanted."""
import collections
import json
import os
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "with-me"))
from with_me import lines  # noqa: E402

KINDS = {"timers and reminders": ("set_timer", "set_reminder", "repeat_reminder", "cancel_reminder", "change_reminder", "remind_when"), "settings": ("set_setting",), "skills": ("turn_skills", "run_skill"),
         "acts and light": ("act", "move", "light", "look", "stand", "sleep", "stop"), "looks up": ("web_search",), "sees": ("see",)}


def rows(places):
    for place in places:
        files = [os.path.join(place, name) for name in sorted(os.listdir(place)) if name.startswith("day.") and ".jsonl" in name] if os.path.isdir(place) else [place]
        for file in files:
            for text in lines(file):
                try:
                    yield json.loads(text)
                except ValueError:
                    continue


def kind_of(calls):
    names = [(call.get("name") or (call.get("function") or {}).get("name") or "?") for call in calls]
    if not names:
        return "words alone", names
    return next((kind for kind, its in KINDS.items() if names[0] in its), "another function"), names


def read(all_rows):
    found, seen = [], collections.Counter()
    for row in all_rows:
        if row.get("by") != "talker":
            continue
        seen[row.get("what")] += 1
        if row.get("what") != "answered":
            continue
        facts = row.get("facts") or {}
        kind, names = kind_of((row.get("words") or {}).get("calls") or [])
        found.append({"model": facts.get("model") or "not told", "ms": facts.get("first_ms"), "ended": facts.get("ended"), "round": facts.get("round"), "cause": facts.get("cause") or "none told", "kind": kind, "names": names})
    return found, seen


def table(title, groups):
    print(f"\n| {title} | asks | with a first piece | begun within 500 ms | the middle, ms | nine in ten |\n|---|---:|---:|---:|---:|---:|")
    for name, its in sorted(groups.items(), key=lambda one: -len(one[1])):
        ms = sorted(one["ms"] for one in its if one["ms"] is not None)
        if ms:
            print(f"| {name} | {len(its)} | {len(ms)} | {sum(one <= 500 for one in ms)} ({100 * sum(one <= 500 for one in ms) / len(ms):.0f} of 100) | {ms[len(ms) // 2]} | {ms[len(ms) * 9 // 10]} |")
        else:
            print(f"| {name} | {len(its)} | 0 | – | – | – |")


def show(found, seen):
    print(f"The talk's rows: {', '.join(f'{what} {n}' for what, n in seen.most_common())}. Answers read: {len(found)}.")
    by = lambda key, its=found: {name: [one for one in its if one[key] == name] for name in {one[key] for one in its}}
    table("by model", by("model"))
    table("by what it called first", by("kind"))
    table("by round", {f"round {name}": its for name, its in by("round").items()})
    table("by what began it", by("cause"))
    print("\nEnded: " + ", ".join(f"{how} {n}" for how, n in collections.Counter(str(one["ended"]) for one in found).most_common()))
    print("Called: " + ", ".join(f"{name} {n}" for name, n in collections.Counter(name for one in found for name in one["names"]).most_common()))


def test():
    answered = lambda model, ms, ended, *calls: {"by": "talker", "what": "answered", "facts": {"model": model, "first_ms": ms, "ended": ended, "round": 1, "cause": "line"}, "words": {"text": "x", "calls": [{"name": name} for name in calls]}}
    found, seen = read([answered("a", 400, "whole"), answered("a", 900, "whole", "set_timer"), answered("b", None, "cut"), answered(None, 700, "whole", "brand_new"), {"by": "talker", "what": "asked"}, {"by": "stream", "what": "answered"}])
    assert [one["kind"] for one in found] == ["words alone", "timers and reminders", "words alone", "another function"] and seen == {"answered": 4, "asked": 1}, (found, seen)
    assert found[3]["model"] == "not told"
    show(found, seen)


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) > 1:
        show(*read(rows(sys.argv[1:])))
    else:
        sys.exit(__doc__)
