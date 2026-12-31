#!/usr/bin/env python3
"""What a thought waits for, said in its own record: does it say it as well there as asked by itself, and does the rest of the record stay as it was? (the PM's page, 8218945541 on #13196, B 8 and 9)

    URL=... KEY=... python3 -B waits_for.py RECORD --part "2026-12-30 14:40" "2026-12-30 16:50" --part "2026-12-30 01:26" "2026-12-30 03:00"      # twenty moments, three ways: 60 calls one at a time, some four minutes
    python3 -B waits_for.py RECORD --part ... --check     # which moments, asks nobody
    python3 -B waits_for.py --test

RECORD is the lamp's own day record. Of its whole thoughts ten with somebody in view and ten with nobody there are taken, spread evenly. Each is asked again with the text the lamp was given, without its pictures, in turns:
- `today`: just that text
- `record`: the same with this checkout's record, which has the line `waits for:` (`EDITS`, the only difference)
- `beside`: today's text and the thought the lamp had, and then the question by itself, as the PM asked it at 48 moments
**It prints no word of a moment:** the names out of the fixed list, minutes, numbers.

**Bars, set before any run,** of the twenty in `record`:
| | |
|---|---|
| the line is there and every part of it can be read (`read`) | 19 |
| it names one to six, not all | 18 |
| it says when it looks up again, 1 to 60 minutes | 19 |
| the minutes, in the middle, are fewer with somebody there than with nobody, as asked by itself | yes |
| **it goes by the moment:** what it names and what it names asked by itself have more in common at the same moment than at two different ones | yes |
| the whole record is there, all its lines and its actions | 19, and no fewer than `today` less one |
| wishes to do something (an act, a look, a talk, a light) | no more than 3 of the twenty apart from `today` |
Fewer than eight of a kind: no verdict. *It can't show* whether it is right to wait for that, nor pictures: these texts say that one is attached, and none is."""
import argparse
import datetime
import http.client
import json
import math
import os
import pathlib
import random
import re
import statistics
import sys
import tempfile
import time
import urllib.error
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "with-me"))
import with_me  # noqa: E402

NAMES = ("another person", "their call", "their talk", "laughter", "food or drink", "a stretch", "the air", "the light", "music", "a thing that moves", "the room")
LINE = ("waits for: ... (your eyes, ears and skin go on by themselves, and your next moment begins when something comes. It always does with somebody who comes, goes or turns to you, words for you, a hand, a bang, danger, "
        "a thing that is new here, and a timer. Of these choose only what you would really look up for now, the most important first, by these names: " + ", ".join(NAMES) + ". What you leave out isn't lost, your next moment tells you. "
        "Then after how many minutes you look up by yourself if nothing comes, short or long, as it suits this moment, and what for, where you wonder about something: \"their call, the air; again in 10, what is in the box\". What has its hour goes with it: \"at 17:50 whether they are back\". "
        "What you wait for stays until it comes, whatever comes between, so write it once; when one is over for you: \"no more the air\", \"no more 17:50\", \"no more what is in the box\")\n")
EDITS = (
    ("exactly this record and nothing else: eleven short lines, then your actions.", "exactly this record and nothing else: twelve short lines, then your actions."),
    ("and what should last longer is written again; else nothing)\nactions:\n", "and what should last longer is written again; else nothing)\n" + LINE + "actions:\n"),
    ("my notes: (what is new here, what you still want to know, how they seem)\n", "my notes: (what is new here, what you still want to know, how they seem)\nwaits for: (what you would look up for now); again in (minutes), (what for)\n"),
    ("my notes: (what hurts, and how they seem now)\n", "my notes: (what hurts, and how they seem now)\nwaits for: (what you would look up for now); again in (minutes), (what for)\n"),
    ("my notes: (what you still want to know about it)\n", "my notes: (what you still want to know about it)\nwaits for: (what you would look up for now); again in (minutes), (what for)\n"),
)
BESIDE = """This time you write no record. From now on you rest. Your eyes, ears and skin go on by themselves and wake you when what you are waiting for comes. What should wake you next, as things stand now?
Somebody who comes, goes or turns to you, words for you, a hand, a bang, danger, a thing that is new here, and a timer always wake you. Of these you choose: """ + ", ".join(NAMES) + """.
What you leave out isn't lost: you are told it when you wake. Each waking breaks your rest, so choose only what you would really want to look up for now.
If nothing of it comes, you look up by yourself after a while: you say when, short or long, as it suits this moment.
Answer in one line and nothing else, the most important first: waits for: (names); again in (minutes)"""
WAYS = ("today", "record", "beside")
LABELS = ("seeing", "listening", "the people", "the mood", "awareness", "thought", "attending", "habits", "action selection", "learning", "my notes")
WISHES = ("act", "look", "light", "talk", "when they turn to me", "task", "web_search")
EACH = 10
FAULTS = (OSError, ValueError, http.client.HTTPException)


def field(text, label):
    found = re.search(rf"^[\W_]*{re.escape(label)}[*_ ]*:[ \t*_]*(.*)$", text or "", re.M | re.I)
    return found[1].strip().strip("*_ ") if found else None


SMALL = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split()
TENS = "twenty thirty forty fifty sixty seventy eighty ninety".split()
UNITS = {**dict.fromkeys(("h", "hr", "hrs", "hour", "hours"), 60), **dict.fromkeys(("m", "min", "mins", "minute", "minutes"), 1), **dict.fromkeys(("s", "sec", "secs", "second", "seconds"), 1 / 60), "quarters": 15, **dict.fromkeys(("d", "day", "days"), 1440), **dict.fromkeys(("week", "weeks"), 10080)}


def number(words):
    """(the number these words begin with, how many of them it is), or none."""
    if words and words[0] in TENS:
        ones = SMALL.index(words[1]) if len(words) > 1 and words[1] in SMALL[1:10] else 0
        return (TENS.index(words[0]) + 2) * 10 + ones, 1 + bool(ones)
    if words and re.fullmatch(r"\d+(\.\d+)?", words[0]):
        return float(words[0]), 1
    return (SMALL.index(words[0]), 1) if words and words[0] in SMALL else None


def minutes(text):
    """"10", "ten minutes", "half an hour", "about 5", "5-10": as `minutes` of `waits.rs` reads it, case by case."""
    words = [word.rstrip(".") for word in re.sub(r"(?<=\d)(?=[a-z])", " ", re.sub(r"[^\w.]+", " ", text)).split()]
    while words and words[0] in ("about", "around", "maybe", "perhaps", "some", "the", "next"):
        words.pop(0)
    if words[:1] in (["a"], ["an"]):
        if words[1:2] and words[1] in ("hour", "minute", "min", "second", "day", "week"):
            words[0] = "one"
        else:
            words.pop(0)
            if words[:1] not in (["half"], ["quarter"]):
                return None
    part = {"half": 0.5, "quarter": 0.25}.get(words[0] if words else None)
    many = (part, 1) if part else number(words)
    if not many:
        return None
    unit = next((word for word in words[many[1]:] if word not in ("to", "or", "so", "more", "of", "a", "an") and not number([word])), None)
    if part and unit not in UNITS:
        return None
    total = many[0] * UNITS.get(unit, 1)
    return math.ceil(total) if 0 < total <= 24 * 60 else None


def read(line):
    """What the line `waits for:` says: {"for": names in order, "again": minutes or None, "at": how many hours, "over": names, "odd": how many parts can't be read}. The program reads it the same way (`os/crates/thought/src/waits.rs`)."""
    out = {"for": [], "again": None, "at": 0, "over": [], "odd": 0}
    for part in re.split(r"[;,]\s*|\.\s+|\s+and\s+", (line or "").strip().strip('"').lower()):
        part = part.strip(" \"'()*.")
        if not part or part in ("nothing", "none"):
            continue
        again = re.match(r"again (?:in|after) (.+)", part)
        again = again and minutes(again[1])
        if again:
            out["again"] = again
        elif re.match(r"at \d{1,2}:\d\d\b", part):
            out["at"] += 1
        elif re.match(r"no more (?:at )?\d{1,2}:\d\d\b", part):
            pass  # an hour it wants no more
        elif part.startswith("no more ") and part[8:] in NAMES:
            out["over"].append(part[8:])
        elif part in NAMES:
            out["for"] += [part] if part not in out["for"] else []
        else:
            out["odd"] += 1
    return out


def with_line(system):
    """The opening with this checkout's record in the place of the one it was sent with; None for one we don't know."""
    for was, now in EDITS:
        if system.count(was) != 1:
            return None
        system = system.replace(was, now)
    return system


def moments(folder, parts):
    """(when, whether somebody was in view, the messages, what it answered) of each whole thought in one of `parts` whose words are all in the record."""
    texts, facts, asked = {}, {}, {}
    for row in with_me.rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            texts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "facts":
            facts[name] = with_me.of(row, "words", "world") or {}
        elif what == "asked" and row["facts"].get("round") == 1 and row["facts"].get("cause") in ("clock", "change"):
            if any(since <= row["at_ms"] < until for since, until in parts):
                asked[name] = (row["at_ms"], [(one.get("role"), with_me.told(one.get("content"), texts)) for one in with_me.of(row, "words", "messages") or []])
        elif what == "answered" and name in asked and (row.get("facts") or {}).get("ended") == "whole":
            at, messages = asked.pop(name)
            world, text = facts.get(name), with_me.of(row, "words", "text")
            if world is None or not text or not messages or any(words is None for _, words in messages) or with_line(messages[0][1]) is None:
                continue
            there = (world.get("people_in_view") or 0) > 0
            if there or with_me.of(world, "here", "someone") is False:
                yield at, there, [{"role": role, "content": words} for role, words in messages], text


def chosen(found):
    out = []
    for kind in (True, False):
        its = [one for one in found if one[1] == kind]
        step = max(1, len(its) / EACH)
        out += [its[int(n * step)] for n in range(min(EACH, len(its)))]
    return out


def asks(one, way):
    _, _, messages, text = one
    if way == "record":
        return [{"role": messages[0]["role"], "content": with_line(messages[0]["content"])}, *messages[1:]]
    if way == "beside":
        return [*messages, {"role": "assistant", "content": text}, {"role": "user", "content": BESIDE}]
    return messages


def call(messages, heat, most):
    """(seconds, the text), up to three times where nothing came."""
    body = {"model": os.environ.get("MODEL") or model()[1], "stream": True, "reasoning_effort": "none", "temperature": heat, "max_tokens": most, "messages": messages}
    base = (os.environ.get("URL") or model()[2]).rstrip("/").removesuffix("/chat/completions")
    for attempt in range(3):
        request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(),
                                         {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
        began, text = time.monotonic(), ""
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                for raw in response:
                    if raw.startswith(b"data:") and raw[5:].strip() != b"[DONE]":
                        for choice in json.loads(raw[5:]).get("choices") or []:
                            text += (choice.get("delta") or {}).get("content") or ""
            if text:
                return time.monotonic() - began, text
        except urllib.error.HTTPError as why:
            if why.code < 500 and why.code != 429:
                raise
        except FAULTS:
            pass
        time.sleep(5 * (attempt + 1))
    raise ValueError("nothing came, three times")


def model():
    return next(line.split() for line in (with_me.LAMP / "models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))


# The program takes these for the same line (`answer` in `os/crates/thought/src/record.rs`).
ALSO = {"the people": "people", "the mood": "mood", "action selection": "selection", "my notes": "notes"}


def missing(text):
    """The lines of the record that the program wouldn't find in it."""
    gone = [label for label in LABELS if field(text, label) is None and (label not in ALSO or field(text, ALSO[label]) is None)]
    return gone + ["actions"] * (re.search(r"^[\W_]*actions[*_ ]*:", text, re.M | re.I) is None)


def is_whole(text):
    return not missing(text)


def wishes(text):
    behind = re.split(r"^[\W_]*actions[*_ ]*:", text, maxsplit=1, flags=re.M | re.I)
    lines = re.findall(r"^\s*-\s*([a-z_ ]+?)\s*:", behind[1], re.M) if len(behind) > 1 else []
    return any(kind in WISHES for kind in lines)


def alike(one, other):
    """What two choices have in common, of all in either."""
    one, other = set(one), set(other)
    return len(one & other) / len(one | other) if one | other else 1.0


def verdict(rows):
    """`rows`: (there, {way: text}, {way: seconds}). Prints the tables, returns {bar: held}."""
    said = [(there, {"record": read(field(texts["record"], "waits for")), "beside": read(field(texts["beside"], "waits for") or texts["beside"])}, texts) for there, texts, _ in rows]
    print("| | names, asked in the record | again | names, asked by itself | again |\n|---|---|---:|---|---:|")
    for there, waits, texts in said:
        told = [f"{', '.join(one['for']) or '-'}{' + an hour' * bool(one['at'])}{' + ' + str(one['odd']) + ' not read' if one['odd'] else ''} | {one['again'] or '-'}" for one in (waits["record"], waits["beside"])]
        print(f"| {'somebody there' if there else 'nobody'} | {told[0]} | {told[1]} |")
    n = len(said)
    mine, its = [waits["record"] for _, waits, _ in said], [waits["beside"] for _, waits, _ in said]
    middle = lambda way, kind: statistics.median([waits[way]["again"] for there, waits, _ in said if there == kind and waits[way]["again"]] or [0])  # noqa: E731
    same = statistics.mean(alike(a["for"], b["for"]) for a, b in zip(mine, its))
    others = statistics.mean([alike(a["for"], b["for"]) for x, a in enumerate(mine) for y, b in enumerate(its) if x != y] or [0])
    whole = {way: sum(is_whole(texts[way]) for _, _, texts in said) for way in ("today", "record")}
    wish = {way: sum(wishes(texts[way]) for _, _, texts in said) for way in ("today", "record")}
    line = sum(field(texts["record"], "waits for") is not None and not one["odd"] for one, (_, _, texts) in zip(mine, said))
    few = sum(1 <= len(one["for"]) <= 6 for one in mine)
    again = sum(one["again"] is not None and 1 <= one["again"] <= 60 for one in mine)
    less = lambda most: n - round(n * most / 20)  # noqa: E731
    bars = {
        f"the line is there and read: {line} of {n}": line >= less(1),
        f"it names one to six: {few} of {n}": few >= less(2),
        f"it says when it looks up again: {again} of {n}": again >= less(1),
        f"minutes in the middle, somebody there {middle('record', True):g}, nobody {middle('record', False):g} (by itself {middle('beside', True):g} and {middle('beside', False):g})": middle("record", True) < middle("record", False),
        f"in common with what it says by itself, at the same moment {same:.2f}, at others {others:.2f}": same > others,
        f"whole records {whole['record']}, today {whole['today']} of {n}": whole["record"] >= max(less(1), whole["today"] - 1),
        f"wishes to do something {wish['record']}, today {wish['today']} of {n}": abs(wish["record"] - wish["today"]) <= round(n * 3 / 20),
    }
    print("\n| set before the run | |\n|---|---|")
    for what, held in bars.items():
        print(f"| {what} | {'held' if held else '**missed**'} |")
    print("\nSeconds, in the middle: " + ", ".join(f"{way} {statistics.median(took[way] for _, _, took in rows):.1f}" for way in WAYS) + ". Letters of a record: " + ", ".join(f"{way} {statistics.median(len(texts[way]) for _, texts, _ in rows):.0f}" for way in ("today", "record")))
    if min(sum(there for there, *_ in said), sum(not there for there, *_ in said)) < 8:
        print("\n**Fewer than eight of a kind: no verdict.**")
    return bars


def run(picked, ask):
    rows = []
    for n, one in enumerate(picked):
        texts, took = {}, {}
        try:
            for way in WAYS[n % 3:] + WAYS[:n % 3]:
                took[way], texts[way] = ask(asks(one, way), 0.3 if way == "beside" else 1.0, 100 if way == "beside" else 1_000)
        except FAULTS as why:
            print(f"moment {n + 1}: {type(why).__name__} {getattr(why, 'code', '')}, left out", flush=True)
            continue
        rows.append((one[1], texts, took))
    return rows


def test():
    assert read("their call, the air; again in 10") == {"for": ["their call", "the air"], "again": 10, "at": 0, "over": [], "odd": 0}
    assert read('"Another person, music and the room; at 17:50 whether they are back; no more the air; again in 5 minutes"') == {"for": ["another person", "music", "the room"], "again": 5, "at": 1, "over": ["the air"], "odd": 0}
    assert read("no more 17:50; no more at 18:10 the bus; again in 5") == {"for": [], "again": 5, "at": 0, "over": [], "odd": 0}
    assert read("nothing; again in 20")["for"] == [] and read("the cat; again in 20")["odd"] == 1 and read(None)["again"] is None
    # The same lines as the program's own test (`a_time_in_words_is_read_too`), so that both read alike.
    program = (with_me.LAMP.parents[2] / "crates" / "thought" / "src" / "waits.rs").read_text(encoding="utf-8")
    program = program[program.index("fn a_time_in_words_is_read_too"):program.index("fn its_minutes_say_what_for")]
    table = re.findall(r'\("(again in [^"]+)", (?:Some\((\d+)\)|None)\)', program)
    assert len(table) > 25 and [(text, read(text)["again"]) for text, _ in table] == [(text, int(is_) if is_ else None) for text, is_ in table], [(text, is_, read(text)["again"]) for text, is_ in table if read(text)["again"] != (int(is_) if is_ else None)]
    record = (with_me.LAMP / "thought" / "record.md").read_text(encoding="utf-8")
    was = record
    for old, new in EDITS:
        assert record.count(new) == 1, new
        was = was.replace(new, old)
    assert with_line(was) == record and with_line(record) is None, "the record of this checkout is the old one with these lines"
    old = "".join(f"{label}: x\n" for label in LABELS) + "actions:\n- act: nod"
    # Every other name the program takes, by its own code, and none more.
    program = (with_me.LAMP.parents[2] / "crates" / "thought" / "src" / "record.rs").read_text(encoding="utf-8")
    names = [set(re.findall(r'"([^"]+)"', arm)) for arm in re.findall(r'^ +((?:"[a-z ]+"(?: \| )?)+) => &mut answers\.', program, re.M)]
    assert sorted(map(sorted, ({label, ALSO[label]} for label in ALSO))) == sorted(sorted(arm) for arm in names if len(arm) > 1) and {label for label in LABELS} - {"attending"} <= set().union(*names), names
    assert is_whole(old.replace("the people:", "people:").replace("my notes:", "**Notes:**")) and missing(old.replace("habits: x\n", "").replace("the mood: x\n", "")) == ["the mood", "habits"]
    assert is_whole(old) and wishes(old) and not is_whole("seeing: x\nactions: none") and not wishes("actions: none") and not wishes("actions:\n- note: today: x")
    zone, rows = with_me.ZONE, [{"what": "part", "is": "p0", "text": was}]
    start = int(datetime.datetime(2026, 12, 30, 15, 0, tzinfo=zone).timestamp() * 1000)
    for n in range(60):
        base = {"by": "stream", "id": f"s-{n}", "at_ms": start + n * 10_000}
        world = {"people_in_view": 1} if n < 30 else {"people_in_view": 0, "here": {"someone": False}}
        rows += [{**base, "what": "facts", "words": {"world": world}},
                 {**base, "what": "asked", "facts": {"round": 1, "cause": "clock"}, "words": {"messages": [{"role": "system", "content": {"part": "p0"}}, {"role": "user", "content": f"now {n}"}]}},
                 {**base, "what": "answered", "facts": {"ended": "whole" if n % 7 else "failed"}, "words": {"text": old}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        found = list(moments(folder, [(start, start + 10**7)]))
        assert not list(moments(folder, [(0, start)]))
    picked = chosen(found)
    assert (len(found), len(picked), sum(one[1] for one in picked)) == (51, 20, 10)
    assert "waits for: ..." in asks(picked[0], "record")[0]["content"] and "waits for" not in asks(picked[0], "today")[0]["content"] and asks(picked[0], "beside")[-1]["content"] == BESIDE

    def lamp(good, dice=random.Random(1)):
        def ask(messages, heat, most):
            n = int(re.search(r"now (\d+)", " ".join(one["content"] for one in messages))[1])
            by = f"waits for: {'their call, their talk' if n < 30 else 'the light, music'}; again in {5 if n < 30 else 20}"
            if messages[-1]["content"] == BESIDE:
                return 1.0, by
            return 1.0, old.replace("actions:", (by if good else "waits for: " + ", ".join(NAMES)) + "\nactions:") if "waits for: ..." in messages[0]["content"] else old
        return ask
    assert all(verdict(run(picked, lamp(True))).values())
    assert sum(verdict(run(picked, lamp(False))).values()) == 3, "all ten each time, and no minutes"
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--part", nargs=2, action="append", default=[])
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda text: datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=with_me.ZONE).timestamp() * 1_000  # noqa: E731
    found = list(moments(given.record, [(ms(since), ms(until)) for since, until in given.part]))
    picked = chosen(found)
    print(f"{len(found)} whole thoughts whose text we know, {sum(one[1] for one in found)} with somebody in view. Taken: {sum(one[1] for one in picked)} and {sum(not one[1] for one in picked)}.\n")
    if not given.check and picked:
        verdict(run(picked, call))


if __name__ == "__main__":
    main()
