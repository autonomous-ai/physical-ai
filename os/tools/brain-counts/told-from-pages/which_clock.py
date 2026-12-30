#!/usr/bin/env python3
"""It told of another place by its own time: "it's night there anyway" of Lisbon at four in the afternoon, "it's on right about now" of a game nine hours off (`look48`, 30 Dec, #13270). A function for the time elsewhere, `the_time`, is offered in every
turn. Did it call it as it told the find? What did it know of the clock, here and there? From the lamp's own record; no model, nothing written.

    which_clock.py RECORD --from "2026-12-30 22:58" --to "2026-12-30 23:33" [--of Lisbon,Celtics,Liverpool]
    which_clock.py --test

**It prints words: only for played questions about public things.** For all finds: how many of their turns called `the_time`. For each question with a word of `--of` in it: every call of its turns, what it had been told of the time here, and what stands in
the pages within forty letters of a clock time.

**What follows, said before any run:**
- *it never called it, and the pages name a time with its zone:* it does the sum in its head, and is wrong. Then a page's time could be told as the time here, by the program and not by the model
- *it never called it, and the pages have no zone:* it couldn't know, and shouldn't have said "now"
- *it called it and said it wrongly all the same:* it's the model's reading, and nothing here to build"""
import argparse
import collections
import datetime
import json
import pathlib
import re
import sys
import tempfile

import forty_eight
import seconds
import with_me

THERE = "the_time"
CLOCK = re.compile(r".{0,40}\b(?:\d{1,2}[:.h]\d{2}|\d{1,2} ?(?:a|p)\.?m\b\.?).{0,40}", re.I | re.S)
HERE = re.compile(r"[^\n]*\b(?:it is|the time|clock|zone)\b[^\n]*\d[^\n]*", re.I)


def turns(record, since, until):
    """[{at, find or not, the last message, the system's text, the calls}] of each talk's turn, in order."""
    parts, rows = {}, {}
    for row in with_me.rows(record):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif since <= row.get("at_ms", 0) < until and row.get("id"):
            rows.setdefault(row["id"], []).append(row)
    out = []
    for own in rows.values():
        asked = next((row for row in own if row["what"] == "asked" and row["facts"].get("round") == 1), None)
        messages = with_me.of(asked, "words", "messages") or [] if asked else []
        if not messages:
            continue
        text = lambda one: with_me.told(one.get("content"), parts) or ""
        calls = [call for row in own if row["what"] == "answered" for call in with_me.of(row, "words", "calls") or [] if isinstance(call, dict)]
        last = text(messages[-1])
        if last.startswith(seconds.NOTE) or asked["facts"].get("cause") == "line":
            out.append({"at": asked["at_ms"], "find": last.startswith(seconds.NOTE), "last": last, "system": "\n".join(text(one) for one in messages[:-1] if one.get("role") == "system"),
                        "calls": [(call.get("name"), call.get("args") or call.get("arguments") or {}) for call in calls],
                        "said": " ".join(forty_eight.plain(with_me.of(row, "words", "text")) for row in own if row["what"] == "answered")})
    return sorted(out, key=lambda one: one["at"])


def show(found, words):
    finds, line = [one for one in found if one["find"]], None
    called = collections.Counter(any(name == THERE for name, _ in one["calls"]) for one in finds)
    print(f"{len(finds)} turns that told a find; `{THERE}` called in {called[True]}")
    for one in found:
        if not one["find"]:
            line = one
        if not line or not any(word.lower() in line["last"][-160:].lower() for word in words):
            continue
        what = "tells the find" if one["find"] else "asked: " + " ".join(one["last"].split())[-160:]
        print(f"\n## {what}\n- said: {one['said']!r}\n- called: " + (", ".join(f"{name} {json.dumps(args, ensure_ascii=False)}" for name, args in one["calls"]) or "nothing"))
        if one["find"]:
            print("- told of the time here: " + (" | ".join(dict.fromkeys(" ".join(text.split())[:200] for text in HERE.findall(one["system"]))) or "**nothing found**"))
            print("- clock times in the note:\n" + ("\n".join("  - …" + " ".join(text.split()) + "…" for text in list(dict.fromkeys(CLOCK.findall(one["last"])))[:20]) or "  - none"))
    return called


def test():
    t, out = 1_798_646_400_000, []

    def turn(name, at, content, cause, text, calls):
        out.append({"what": "asked", "id": name, "at_ms": t + at, "facts": {"round": 1, "cause": cause}, "words": {"messages": [{"role": "system", "content": "You are a lamp.\nIt is 23:20 on Wednesday here."}, {"role": "user", "content": content}]}})
        out.append({"what": "answered", "id": name, "at_ms": t + at + 500, "facts": {}, "words": {"text": text, "calls": calls}})
    turn("l1", 0, "When do the Celtics play?", "line", "", [{"name": "web_search", "args": {"query": "q"}}])
    turn("f1", 1000, seconds.NOTE + ' "q". Celtics at Bulls, tip-off 8:00 PM ET at the United Center', "moment", "On right now.", [])
    turn("l2", 9000, "Is it raining?", "line", "", [])
    turn("f2", 9900, seconds.NOTE + ' "r". Rain.', "moment", "Yes.", [{"name": THERE, "args": {"place": "Asia/Singapore"}}])
    with tempfile.TemporaryDirectory() as folder:
        (pathlib.Path(folder) / "day.1.jsonl").write_text("".join(json.dumps(row) + "\n" for row in out), encoding="utf-8")
        found = turns(folder, t - 1, t + 60_000)
    assert [one["find"] for one in found] == [False, True, False, True]
    assert HERE.findall(found[1]["system"]) == ["It is 23:20 on Wednesday here."] and "8:00 PM ET" in CLOCK.findall(found[1]["last"])[0]
    assert show(found, ["celtics"]) == {False: 1, True: 1}
    print("\nthe script's own test: green")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("record", nargs="?")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to", dest="until")
    ask.add_argument("--of", default="Lisbon,Celtics,Liverpool")
    ask.add_argument("--test", action="store_true")
    asked = ask.parse_args()
    if asked.test:
        return test()
    if not (asked.record and asked.since and asked.until):
        ask.error("RECORD, --from and --to")
    zone = datetime.timezone(datetime.timedelta(hours=7))
    since, until = (datetime.datetime.strptime(clock, "%Y-%m-%d %H:%M").replace(tzinfo=zone).timestamp() * 1000 for clock in (asked.since, asked.until))
    show(turns(asked.record, since, until), asked.of.split(","))


if __name__ == "__main__":
    sys.exit(main())
