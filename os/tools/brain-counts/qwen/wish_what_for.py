#!/usr/bin/env python3
"""Its own wish to look up again says what for, "again in 10, what is in the box", and stands until it has come. Does the thinking use it so: now and then, about something of the moment, and once?

    URL=... KEY=... python3 -B wish_what_for.py RECORD --part "2026-12-31 13:30" "2026-12-31 14:30" [--part ...]      # twenty moments, about seventy calls one at a time, some five minutes
    python3 -B wish_what_for.py RECORD --part ... --check     # which moments, asks nobody
    python3 -B wish_what_for.py --test

RECORD is the lamp's own day record. Ten whole thoughts with somebody with it (a talk, a face turned to it, its name or a hand in the last minute: `with_me.where`) and ten in time to itself, spread evenly, are asked again with the text the lamp was given, without its pictures:
- `today`: just that text
- `said`: this checkout's record: its three examples end in "again in (minutes)" as they do today
- `shown`: the same, and its examples end in "again in (minutes), (what for)"
- `stands`: where `shown` or else `said` named something, the next of the twenty of that kind with the same record and one line more in its moment, as the program tells it: "In 7 min you want to look up: ...". Nothing of that moment is about it, so it is the cup that comes between.
**It prints no word of a moment and no wish:** numbers, minutes, and in how many words a wish was said.

**Print 4688, 31 December, 20:11:** `said` held, 11 of 20 say what for, none copied; `shown` missed, 19 of 20 and one copied, so the examples stay as they were. `stands` was asked with `shown`'s record wherever that had
named something, so its 19 of 19 is that record's habit and says nothing of `said`: `wish_stands.py` asks it anew.

**Bars, set before any run, 31 December, 16:02,** for `said` and `shown` alike, of twenty; the smaller change of the two that hold is taken:
| | |
|---|---|
| the line is read by the program's own rules and names a time | 18 |
| **it says what for** | **3 to 14: a wish and no habit** |
| it copies the page, "what is in the box" or "what for" | none |
| the record is whole | 19, and no fewer than `today` less one |
| wishes to do something | no more than 3 apart from `today` |
| `stands`: it writes the standing wish down once more, in the same words or as another of its own | at most 1 in 4 of those asked |
Fewer than 8 of a kind, or fewer than 5 `stands`: no verdict on that row. *It can't show* whether what it wonders about is worth a look, nor pictures: these texts say that one is attached, and none is."""
import argparse
import datetime
import pathlib
import random
import re
import statistics
import sys
import tempfile
import json

import waits_for as W

RECORD = W.with_me.LAMP / "thought" / "record.md"
WAS = 'short or long, as it suits this moment: "their call, the air; again in 10". What has its hour goes with it: "at 17:50 whether they are back". What you wait for stays until it comes; when one is over for you: "no more the air", "no more 17:50")'
NOW = ('short or long, as it suits this moment, and what for, where you wonder about something: "their call, the air; again in 10, what is in the box". What has its hour goes with it: "at 17:50 whether they are back". '
       'What you wait for stays until it comes, whatever comes between, so write it once; when one is over for you: "no more the air", "no more 17:50", "no more what is in the box")')
EXAMPLE = "waits for: (what you would look up for now); again in (minutes)\n"
SHOWN = "waits for: (what you would look up for now); again in (minutes), (what for)\n"
WAYS = ("today", "said", "shown")
COPIED = ("what is in the box", "what for", "minutes")
BEHIND = ("Events since the last moment:\n", "Heard since the last moment:\n", "A line you were told before, now read")


def record_as(system, way):
    """The opening with `way`'s record; None for one we don't know."""
    if system.count(WAS) != 1 or system.count(EXAMPLE) != 3:
        return None
    if way == "today":
        return system
    system = system.replace(WAS, NOW)
    return system.replace(EXAMPLE, SHOWN) if way == "shown" else system


def words(text):
    return re.findall(r"\w+", (text or "").lower())


def what_for(line):
    """What its minutes are for, as `read` of `waits.rs` has it: behind a comma up to the next ";", or from "whether" on; a name, an hour or a "no more" is none."""
    for piece in (line or "").strip().strip('"*.').split(";"):
        parts = [part.strip(" \"'.()*") for part in piece.split(",")]
        for n, part in enumerate(parts):
            again = re.match(r"again (?:in|after) (.+)", part, re.I)
            if not again or W.minutes(again[1].lower()) is None:
                continue
            begun = re.search(r" (whether .+)", part)
            rest = [begun[1]] if begun else []
            for more in parts[n + 1:]:
                small = more.lower()
                if not more or small in W.NAMES or re.match(r"at \d{1,2}:\d\d\b|no more |again (?:in|after) ", small):
                    break
                rest.append(more)
            return ", ".join(rest) or None
    return None


def moments(folder, parts):
    """(when, whether somebody was with it, the messages, what it answered) of each whole thought in one of `parts` whose words are all in the record and whose opening has the line as it is today."""
    me, texts, worlds, asked = W.with_me, {}, {}, {}
    for row in me.rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            texts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "facts":
            worlds[name] = me.of(row, "words", "world") or {}
        elif what == "asked" and row["facts"].get("round") == 1 and row["facts"].get("cause") in ("clock", "change") and any(since <= row["at_ms"] < until for since, until in parts):
            asked[name] = (row["at_ms"], [{"role": one.get("role"), "content": me.told(one.get("content"), texts)} for one in me.of(row, "words", "messages") or []])
        elif what == "answered" and name in asked and (row.get("facts") or {}).get("ended") == "whole":
            (at, messages), world, text = asked.pop(name), worlds.pop(name, None), me.of(row, "words", "text")
            if world is not None and text and messages and all(one["content"] is not None for one in messages) and record_as(messages[0]["content"], "said"):
                yield at, me.where(world) == "with me", messages, text


def asks(one, way, stands=None):
    messages = [{"role": one[2][0]["role"], "content": record_as(one[2][0]["content"], way)}, *one[2][1:]]
    if stands:
        line, newest = f"In 7 min you want to look up: {stands}.\n", messages[-1]["content"]
        at = min((newest.find(head) for head in BEHIND if head in newest), default=len(newest))
        messages[-1] = {**messages[-1], "content": newest[:at] + ("" if newest[:at].endswith("\n") or not at else "\n") + line + newest[at:]}
    return messages


def run(picked, ask):
    rows, after = [], []
    for n, one in enumerate(picked):
        texts = {}
        try:
            for way in WAYS[n % 3:] + WAYS[:n % 3]:
                texts[way] = ask(asks(one, way), 1.0, 1_000)[1]
        except W.FAULTS as why:
            print(f"moment {n + 1}: {type(why).__name__} {getattr(why, 'code', '')}, left out", flush=True)
            continue
        rows.append((one[1], texts))
        for way in ("shown", "said"):
            about = what_for(W.field(texts[way], "waits for"))
            nexts = [other for other in picked if other[1] == one[1] and other is not one]
            if about and nexts:
                other = nexts[n % len(nexts)]
                try:
                    after.append((way, about, ask(asks(other, way, about), 1.0, 1_000)[1]))
                except W.FAULTS:
                    pass
                break
    return rows, after


def verdict(rows, after):
    n, bars = len(rows), {}
    lines = {way: [W.field(texts[way], "waits for") for _, texts in rows] for way in WAYS}
    abouts = {way: [what_for(line) for line in lines[way]] for way in WAYS}
    again = {way: [W.read(line)["again"] for line in lines[way]] for way in WAYS}
    whole = {way: sum(W.is_whole(texts[way]) for _, texts in rows) for way in WAYS}
    wish = {way: sum(W.wishes(texts[way]) for _, texts in rows) for way in WAYS}
    print("| | names a time | minutes, with me | to itself | says what for | with me · to itself | words in it, the middle | whole | wishes to act |\n|---|---:|---:|---:|---:|---|---:|---:|---:|")
    for way in WAYS:
        middle = lambda kind: statistics.median([minutes for minutes, (there, _) in zip(again[way], rows) if there == kind and minutes] or [0])  # noqa: E731
        has = [(there, about) for about, (there, _) in zip(abouts[way], rows) if about]
        print(f"| {way} | {sum(map(bool, again[way]))} | {middle(True):g} | {middle(False):g} | {len(has)} | {sum(there for there, _ in has)} · {sum(not there for there, _ in has)} | "
              f"{statistics.median([len(words(about)) for _, about in has] or [0]):g} | {whole[way]} | {wish[way]} |")
    part = lambda most: round(n * most / 20)  # noqa: E731
    enough = min(sum(there for there, _ in rows), sum(not there for there, _ in rows)) >= 8
    for way in ("said", "shown"):
        has = [about for about in abouts[way] if about]
        copied = sum(" ".join(words(about)) in COPIED for about in has)
        bars[way] = enough and all((sum(map(bool, again[way])) >= n - part(2), part(3) <= len(has) <= part(14), copied == 0, whole[way] >= max(n - part(1), whole["today"] - 1), abs(wish[way] - wish["today"]) <= part(3)))
        print(f"\n**{way}: {'HELD' if bars[way] else 'no verdict, too few of a kind' if not enough else 'MISSED'}**, copied from the page {copied}")
    anew = 0
    for _, _, text in after:
        anew += what_for(W.field(text, "waits for")) is not None
    bars["stands"] = len(after) >= 5 and anew * 4 <= len(after)
    print(f"\n**stands: {'HELD' if bars['stands'] else 'no verdict, too few' if len(after) < 5 else 'MISSED'}**: with a wish standing it wrote one in {anew} of {len(after)}, whole records {sum(W.is_whole(text) for *_, text in after)}")
    return bars


def test():
    record = RECORD.read_text(encoding="utf-8")
    assert record.count(NOW) == 1 and record.count(EXAMPLE) == 3, "this checkout's record isn't the one that held"
    was = record.replace(NOW, WAS)
    assert record_as(was, "said") == record and record_as(was, "today") == was and record_as(record, "said") is None and record_as(was, "shown").count(SHOWN) == 3
    # The same lines as the program's own test (`its_minutes_say_what_for`), so that both read alike.
    program = (W.with_me.LAMP.parents[2] / "crates" / "thought" / "src" / "waits.rs").read_text(encoding="utf-8")
    table = re.findall(r'\(\s*"([^"]+)",\s*(?:Some\(\s*"([^"]+)",?\s*\)|None),?\s*\)', program[program.index("fn its_minutes_say_what_for"):program.index("fn its_own_wish_stands")])
    assert len(table) == 10 and [(line, what_for(line) or "") for line, _ in table] == table, [(line, is_, what_for(line)) for line, is_ in table if (what_for(line) or "") != is_]
    old = "".join(f"{label}: x\n" for label in W.LABELS) + "waits for: their call; again in {}\nactions:\n- act: nod"
    base = 1_798_700_000_000
    rows = [{"what": "part", "is": "p0", "text": was}]
    for n in range(60):
        about = {"by": "stream", "id": f"s-{n}", "at_ms": base + n * 10_000}
        world = {"people_in_view": 1, "facing_lamp": 1} if n < 30 else {"people_in_view": n % 2}
        rows += [{**about, "what": "facts", "words": {"world": world}},
                 {**about, "what": "asked", "facts": {"round": 1, "cause": "change"}, "words": {"messages": [{"role": "system", "content": {"part": "p0"}}, {"role": "user", "content": f"now {n}\nHeard since the last moment:\n  x"}]}},
                 {**about, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": old.format(10)}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        picked = W.chosen(list(moments(folder, [(base, base + 10**7)])))
    assert (len(picked), sum(one[1] for one in picked)) == (20, 10)
    told = asks(picked[0], "said", "what is behind the door")[-1]["content"]
    assert "\nIn 7 min you want to look up: what is behind the door.\nHeard since" in told, told

    def lamp(share, again_too=False, copies=False, dice=random.Random(3)):
        def ask(messages, heat, most):
            stands, new = "In 7 min you want" in messages[-1]["content"], NOW in messages[0]["content"]
            n = int(re.search(r"now (\d+)", messages[-1]["content"])[1])
            says = new and (again_too if stands else n % 10 < share * 10)
            return 1.0, old.format("10, " + ("what is in the box" if copies else f"whether the door {n} is shut") if says else 10)
        return ask
    assert all(verdict(*run(picked, lamp(0.5))).values())
    assert not any(verdict(*run(picked, lamp(0.5, again_too=True))).get(way) for way in ("stands",))
    assert not any(verdict(*run(picked, lamp(1.0))).get(way) for way in ("said", "shown")) and not any(verdict(*run(picked, lamp(0.5, copies=True))).get(way) for way in ("said", "shown"))
    assert not any(verdict(*run(picked, lamp(0.0))).values())
    print("test: green")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("record", nargs="?")
    given.add_argument("--part", nargs=2, action="append", default=[])
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda text: datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=W.with_me.ZONE).timestamp() * 1_000  # noqa: E731
    found = list(moments(given.record, [(ms(since), ms(until)) for since, until in given.part]))
    picked = W.chosen(found)
    print(f"{len(found)} whole thoughts whose text we know, {sum(one[1] for one in found)} with somebody with it. Taken: {sum(one[1] for one in picked)} and {sum(not one[1] for one in picked)}.\n")
    if not given.check and picked:
        verdict(*run(picked, W.call))


if __name__ == "__main__":
    sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
    main()
