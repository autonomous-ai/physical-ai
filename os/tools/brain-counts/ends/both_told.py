#!/usr/bin/env python3
""""Set a timer for three hours, and is it raining in Hue?" The timer was set, "let me check" was said, and the timer never told: those words counted as having told of it (row 2, #13080). Since `f5b8b1f720` they tell
of the look alone. Is the deed told now, on the lamp's own model? No model is asked here, nothing is written down. **It prints the lamp's answers: for the ten lines of `both10.json` alone, never for a day among people.**

    both_told.py RECORD --from "2026-12-29 19:20" --to "2026-12-29 19:32"
    both_told.py RECORD --trial --from "2026-12-29 06:00" --to "2026-12-29 06:20"      does it read a real record? Eight lines of `settings24`; prints no word
    both_told.py --test

RECORD: the folder with `day.*.jsonl`, packed or plain. **`both10.json`, typed, on the test memory:** six lines with a look on the web, two with its own eyes, and two whose deed is the light, which is seen anyway.
Its eleventh line cancels what the ten set. *Look at the list of timers and reminders after it: one left over would ring among people.*

The script says which lines had the deed and the look called in one answer, whether the deed was done, how many words went to the voice, when the last answer ended and how. *Those are the words that were written and
sent: one that was cut off may not have been heard, and it says so beside it.* **Whether the deed was told is read by hand,**
from what went to the voice: a list of words would be wrong there.

**Bars, before any run,** of the eight lines with a timer or a reminder:
- the deed is told in all but one of those where both were called in one answer. Under five of them: no verdict on `f5b8b1f720`, as the fault can't come up
- the deed is told twice in at most one: else the mend talks too much
- it says that it looks twice in at most one
- nothing is told as done that wasn't: none
Missed at the first: the mend doesn't reach it, and I look where. Missed at the second or third: it goes out again, or the sentence beside it does. The light's two are shown, and no bar hangs on them.

**The trial's bar, before it ran:** these eight were spoken and not typed, so a word heard wrong isn't found. Six of the eight are found, each of them with an answer, and the light's four with a call of `light` that has a
result. Else the reader is wrong and tonight's table is worth nothing until it's mended."""
import argparse
import datetime
import json
import pathlib
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "with-me")]
import with_me  # noqa: E402

ZONE = datetime.timezone(datetime.timedelta(hours=7))
# The web's look by the mind's own name for it, and by the one that a model is given for it (`deploy/robots/lamp/models`).
LOOKS = {"web": ("web_search", "look_up_web"), "see": ("see",)}
# Of `settings24`, played on the test memory on 29 Dec, 6:05.
TRIAL = [("light", "make your light blue."), ("light", "now warm again."), ("light", "a bit dimmer."), ("light", "and brighter again."), ("", "a little louder, please."), ("", "talk a little slower."),
         ("", "how loud are you set?"), ("", "stop looking at my desk.")]
TALK = "talker"
# What belongs to a line at most, where no other comes after it: its look, and what was found told by an answer of its own.
MOST_MS = 90_000
DEEDS = {"timer": ("set_timer",), "reminder": ("set_reminder",), "light": ("light",)}


def letters(text):
    return "".join(one for one in text.lower() if one.isalnum())


def newest(row, parts, lines):
    """Which of `lines` this ask is about: the one that stands last in what it was told. The line before it is told as well, and a fact may
    stand behind it."""
    said = letters("".join(with_me.told(one.get("content"), parts) or "" for one in with_me.of(row, "words", "messages") or [] if one.get("role") == "user"))
    at = {line["id"]: said.rfind(letters(line["say"][0][1].split(",", 1)[1])) for line in lines}
    last = max(at, key=at.get)
    return last if at[last] >= 0 else None


def read(folder, since, until, lines):
    """Of each line all that was asked, called and said from its first ask to the next line's: what a look found may be told by an answer of its own."""
    parts, rows = {}, []
    for row in with_me.rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        # The talk's own rows, by the name a real record has for it (the trial of 29 Dec, 9:24, found none by "mind"): the thinking and the acts write into the same record, and its asks have the person's words too.
        elif since <= row.get("at_ms", 0) < until and row.get("id") and row.get("by") == TALK:
            rows.append(row)
    rows.sort(key=lambda row: row["at_ms"])
    begins = {}
    for row in rows:
        if row["what"] == "asked" and (line := newest(row, parts, lines)):
            begins.setdefault(line, row["at_ms"])
    starts = sorted(begins.values()) + [until]
    out = {}
    for line in lines:
        if (began := begins.get(line["id"])) is None:
            continue
        own = [row for row in rows if began <= row["at_ms"] < min(began + MOST_MS, next(one for one in starts if one > began))]
        rounds = [[call.get("name") for call in with_me.of(row, "words", "calls") or []] for row in own if row["what"] == "answered"]
        deed, look = DEEDS.get(line.get("deed"), ()), LOOKS.get(line.get("look"), ())
        done = [with_me.of(row, "words", "result", "ok") for row in own if row["what"] == "result" and with_me.of(row, "facts", "call") in deed]
        ended = [row for row in own if row["what"] == "ended" and with_me.of(row, "words", "sent")]
        out[line["id"]] = {
            "both": any(set(names) & set(deed) and set(names) & set(look) for names in rounds),
            "calls": [names for names in rounds if names],
            "done": done,
            "sent": [(with_me.of(row, "words", "sent"), with_me.of(row, "facts", "ended")) for row in ended],
            "after": (ended[-1]["at_ms"] - began) / 1000 if ended else None,
        }
    return out


def show(found, lines):
    print("| | both in one answer | the deed's result | words to the voice | its last answer ended after |\n|---|---|---|---:|---:|")
    for line in lines:
        one = found.get(line["id"])
        if one is None:
            print(f"| {line['id']}, {line['kind']} | not in the record | | | |")
            continue
        after = "" if one["after"] is None else f"{one['after']:.1f} s"
        print(f"| {line['id']}, {line['kind']} | {'yes' if one['both'] else 'no'} | {', '.join(json.dumps(ok) for ok in one['done']) or 'none'} | {sum(len(text.split()) for text, _ in one['sent'])} | {after} |")
    unseen = [one for line in lines if line.get("deed") in ("timer", "reminder") and (one := found.get(line["id"]))]
    both = sum(one["both"] for one in unseen)
    print(f"\na timer or a reminder and a look in one answer: {both} of {len(unseen)}. " + ("**No verdict, under five.**" if both < 5 else "By hand now: is the deed told, once, and the look said once?"))
    for line in lines:
        if one := found.get(line["id"]):
            print(f"\n{line['id']}: {line['say'][0][1]}\n  called: {one['calls']}")
            for text, how in one["sent"]:
                print(f"  said, {how}: {text!r}")


def tried(found, lines):
    """What the trial's lines came to, in names and numbers alone."""
    print("| | the calls | the deed's result | words to the voice | how its answers ended |\n|---|---|---|---:|---|")
    for line in lines:
        if one := found.get(line["id"]):
            calls = ", ".join(name for names in one["calls"] for name in names) or "none"
            print(f"| {line['id']} | {calls} | {', '.join(json.dumps(ok) for ok in one['done']) or '-'} | {sum(len(text.split()) for text, _ in one['sent'])} | {', '.join(str(how) for _, how in one['sent'])} |")
        else:
            print(f"| {line['id']} | not in the record | | | |")
    lights = [one for line in lines if line["deed"] == "light" and (one := found.get(line["id"]))]
    held = len(found) >= 6 and all(one["sent"] for one in found.values()) and all(one["done"] for one in lights)
    print(f"\nfound {len(found)} of {len(lines)}: " + ("held, it reads a real record" if held else "**MISSED, the reader is wrong or the times are**"))
    return held

def trial():
    return [{"id": f"trial-{n}", "deed": deed, "say": [[0.3, "Hey Lamp, " + words]]} for n, (deed, words) in enumerate(TRIAL, 1)]


def test():
    t, lines = 1_798_500_000_000, json.loads((HERE / "both10.json").read_text(encoding="utf-8"))
    rows, before = [], ["Something older."]

    def answer(name, at, theirs, rounds, sent, by=TALK):
        """One answer: what they said, the calls of each round with what the calls came to, and what went to the voice."""
        put = lambda what, facts, words: rows.append({"what": what, "by": by, "id": name, "at_ms": t + at, "facts": facts, "words": words})
        rows.append({"what": "part", "is": name, "text": theirs})
        for calls in rounds:
            behind = [{"role": "user", "content": "(For you to know, not said by anybody: " + "a long fact " * 80 + ")"}]
            put("asked", {}, {"messages": [{"role": "user", "content": before[0]}, {"role": "user", "content": {"part": name}}, *behind]})
            before[0] = theirs if by == TALK else before[0]
            put("answered", {"ended": "whole"}, {"text": "", "calls": [{"name": call, "args": {}} for call in calls]})
            for call in calls:
                put("result", {"call": call}, {"result": {"ok": True}})
            at += 1000
        put("ended", {"ended": "whole"}, {"sent": sent})

    said = [line["say"][0][1].replace("Hey Lamp, ", "Hey Lamp ").replace("?", ".") for line in lines]
    answer("a", 0, said[0], [["set_timer", "web_search"], []], "Let me check. Your timer runs.")
    answer("b", 5_000, "What was looked up is there.", [[]], "It isn't raining.")
    answer("t", 6_500, said[1], [["set_timer", "web_search"]], "A thought of its own.", by="stream")
    answer("w", 7_000, "Shall it say something?", [[]], "")
    answer("c", 20_000, said[1], [["look_up_web"], ["set_timer"], []], "Sunny.")
    answer("d", 20_000 + MOST_MS, "Something else altogether.", [["light"], []], "Much later.")
    with tempfile.TemporaryDirectory() as folder:
        (pathlib.Path(folder) / "day.1.jsonl").write_text("".join(json.dumps(one) + "\n" for one in rows), encoding="utf-8")
        found = read(folder, t - 1, t + 200_000, lines)
        assert not read(folder, t + 150_000, t + 200_000, lines)
    first, second = found["both-01"], found["both-02"]
    assert set(found) == {"both-01", "both-02"}, found
    assert first["both"] and first["done"] == [True] and first["sent"] == [("Let me check. Your timer runs.", "whole"), ("It isn't raining.", "whole")] and first["after"] == 6.0, first
    assert not second["both"] and second["done"] == [True] and second["sent"] == [("Sunny.", "whole")] and second["after"] == 3.0, second
    assert len({letters(line["say"][0][1]) for line in lines}) == 11
    show(found, lines)
    lines, rows[:], before[:] = trial(), [], ["Something older."]
    for n, line in enumerate(lines[:6]):
        answer(f"s{n}", n * 5_000, line["say"][0][1], [[line["deed"]] if line["deed"] else [], []], "Like this?")
    with tempfile.TemporaryDirectory() as folder:
        file = pathlib.Path(folder) / "day.1.jsonl"
        for gone, held in ((None, True), ("result", False), ("ended", False)):
            file.write_text("".join(json.dumps(one) + "\n" for one in rows if one["what"] != gone), encoding="utf-8")
            assert tried(read(folder, t - 1, t + 60_000, lines), lines) == held, gone
        assert not tried(read(folder, t - 1, t + 24_000, lines), lines)
    print("\nthe script's own test: green")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("record")
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", dest="until", required=True)
    ask.add_argument("--trial", action="store_true")
    asked = ask.parse_args()
    since, until = (datetime.datetime.fromisoformat(one).replace(tzinfo=ZONE).timestamp() * 1000 for one in (asked.since, asked.until))
    if asked.trial:
        lines = trial()
        return tried(read(asked.record, since, until, lines), lines)
    lines = json.loads((HERE / "both10.json").read_text(encoding="utf-8"))
    show(read(asked.record, since, until, lines), lines)


if __name__ == "__main__":
    main()
