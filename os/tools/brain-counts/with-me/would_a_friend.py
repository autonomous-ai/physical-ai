#!/usr/bin/env python3
"""What the lamp did by itself, each thing by itself: would a friend do or say that here? Two people read it without knowing which build did it (the PM's bar for the door, 8222409119 on #13196, 30 December).

    would_a_friend.py --sheet FOLDER --part before "2026-12-31 08:30" "2026-12-31 09:30" --part door "2026-12-31 09:45" "2026-12-31 10:45" [--part ...] --bus FILE [FILE...]
    would_a_friend.py --judge FOLDER READER_A.txt READER_B.txt
    would_a_friend.py --test
    topics: act/request act/progress mind/decision voice/line hearing/line call/verdict world/events world/state thought/step

`--sheet` writes into FOLDER, for its owner's eyes alone: `sheet.md`, which the two are given; `marks.txt`, to be filled in, one letter a row; `key.json`, which nobody opens before both have handed in theirs; and `doings.csv`, for whoever holds the moments against it (Results, 8224150508) and for no reader: all it did by itself in these
hours by time, before anything is drawn, `doing_id,hour,at_ms,kinds,people_there`. A row of the sheet has its `doing` in the key.
**The sheet has people's words in it. It stays on the Mac the recording is on, and goes with it.** Printed are counts alone.

**A row is one thought's doing:** what it said aloud, and each move, light and skill that began, together. No feeling, no note, nothing by another part (the head that follows a face is row 3's), and none that never began. Beside it what a friend in
the room would have known: who was there, what it saw, what was said and happened in the 90 s before, and the last thing it had done by itself within ten minutes, with how long ago it did the same. *Not all of them: a lamp that does more would be known by the length of its rows* (Reviewer 6, 8222728671).
No clock, no build, nothing of why the thought began. The rows of all parts lie mixed by lot. Of a part with over 120 things 120 are drawn by lot, and stand for all of them.
One letter each: **f** a friend would do or say that here · **s** the same again without a new reason · **n** otherwise needless · **u** the row doesn't tell enough. Behind each **f** which of these are of one kind, the reader's own numbers: `7 f # G3`. And, before the key is opened, whether they take a row for the old build or the new, if they think they know: `7 f # G3 new`. Is that no better than by lot, it was blind.

**Bars, the PM's, before any of these hours** (parts of one name lie together, `before` against the other; per hour in which people were there; each reader's own number, and the middle of the two is judged):
- as many **f** an hour, 8 of 10 at least; as many *different* ones among them, 8 of 10 at least: by the readers' own groups, each once in every hour it comes in (Results, 8223047576). *Is a single **f** without one, the count goes by like words, says so, and gives no verdict:* the more rows there are the more hang on one string, 120 rows of 67 texts were 37 kinds (Reviewer 6, 8223205296).
  Kinds don't grow with the hour as things do. Where a part was drawn from, they are reckoned by the whole hour and by the drawn share of it, and only what both say is a verdict
- **n** and **s** together at most half as many
Are more than a tenth of a reader's rows **u**, there is no verdict. With people there for half an hour or more in fewer than two hours of either side the first says only "under a half" or "can't be told yet", as `by_the_hour.py --alive` does (Reviewer 6): one hour can't tell 8 of 10 from 10 of 10.
*It can't say* what the lamp left undone, a friend's word that never came: that's in no list of what it did."""
import argparse
import bisect
import collections
import csv
import datetime
import io
import itertools
import json
import math
import os
import pathlib
import random
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "qwen")]
import by_the_hour as hour_  # noqa: E402
import lost_remarks  # noqa: E402
import with_me  # noqa: E402
import same_result as same  # noqa: E402
from same_result import HOUR, sees  # noqa: E402
from with_me import ZONE  # noqa: E402

TOPICS = ("act/request", "act/progress", "mind/decision", "voice/line", "hearing/line", "call/verdict", "world/events", "world/state", "thought/step")
MOST, BEFORE_MS, LAST = 120, 90_000, 1
MARKS = "fnsu"
# The first are the line itself, the others a head that moved: a friend sees that, and how many of them are told differs from build to build.
LEFT_OUT = {"talking", "talking_over", "paused", "said", "heard", "judged", "outcome", "called", "faced_line", "conversation", "conversation_over", "task_began", "face_came", "face_gone", "facing", "facing_away", "near", "moved_back", "known"}
TO = {"person": "to somebody else", "phone": "on the phone", "self": "to themselves", "radio": "out of a radio", "pet": "to a pet"}


def doings(told):
    """[(when it began, its thought, [what it did, in words])] of each thought that did something by itself."""
    asked, began, out = {}, {}, collections.defaultdict(list)
    # A ring or a job's news is a moment of the mind's as well, and no thought's.
    thoughts = {body.get("id") for _, topic, body in told if topic == "thought/step"}
    lines = collections.defaultdict(list)
    for at, topic, body in told:
        if topic == "act/request" and body.get("from") == "thought":
            action = body.get("action") or {}
            if action.get("kind") not in ("feel", "talk", "note", "intention", "search"):
                args = {name: value for name, value in (action.get("args") or {}).items() if name in ("level", "seconds", "at", "skill", "colour")}
                asked[body.get("id")] = f"{action.get('kind')}: {action.get('what')}" + (f" {json.dumps(args)}" if args else "")
        elif topic == "act/progress" and body.get("id") in asked and body.get("status") in ("started", "done"):
            began.setdefault(body["id"], at)
        elif topic == "voice/line" and body.get("ask") and not body.get("answers"):
            lines[body["ask"]].append((at, body.get("text") or ""))
    for name, at in began.items():
        out[lost_remarks.step(name)].append((at, asked[name]))
    for _, topic, body in told:
        if topic == "mind/decision" and body.get("cause") == "moment" and body.get("said") is True:
            its = [one for ask in body.get("says") or [] for one in lines.get(ask, [])]
            if its and lost_remarks.step(body.get("cause_id")) in thoughts:
                out[lost_remarks.step(body.get("cause_id"))].append((min(at for at, _ in its), f'it says: "{" ".join(dict.fromkeys(text for _, text in sorted(its)))}"'))
    return sorted((min(at for at, _ in its), name, [what for _, what in sorted(its)]) for name, its in out.items())


def ago(ms):
    return f"{ms / 1000:.0f} s ago" if ms < 100_000 else f"{ms / 60_000:.0f} min ago"


def is_like(one, other):
    one, other = ((" ".join(sorted(its)), its) for its in (sees.bag(one), sees.bag(other)))
    return same.same("", one, other)


def around(told):
    """What a friend in the room would have known at a moment: a function of its time and of the doings before it."""
    whose, words, own, happened, there, saw = {}, {}, [], [], [], {}
    for at, topic, body in told:
        if topic == "call/verdict" and body.get("line") and body.get("settled") is True:
            whose[body["line"]] = "to the lamp" if (body.get("called") or {}).get("open") is True else TO.get(body.get("said_to"))
            if body.get("said_to") in ("nobody", "own"):
                whose[body["line"]] = None
        elif topic == "hearing/line" and body.get("final") is True and (body.get("words") or "").strip():
            first = words.get(body.get("line"), (at, ""))[0]
            words[body.get("line")] = first, body["words"].strip()
        elif topic == "voice/line" and body.get("answers") and body.get("text"):
            own.append((at, f'the lamp answered: "{body["text"]}"'))
        elif topic == "world/events" and body.get("kind") not in LEFT_OUT and body.get("kind"):
            happened.append((at, body["kind"].replace("_", " ")))
        elif topic == "world/state":
            there.append((at, body))
        elif topic == "thought/step":
            saw[body.get("id")] = (body.get("answers") or {}).get("seeing") or ""
    # A line of which it was settled that nobody spoke is none; one that nobody judged is told as heard.
    heard = [(at, f'somebody{" " + whose[line] if whose.get(line) else ""}: "{text}"') for line, (at, text) in words.items() if line not in whose or whose[line]]
    past = sorted(heard + own + happened)
    times = [at for at, _ in past]
    states = [at for at, _ in there]

    def at_(when, name, before):
        n = bisect.bisect_right(states, when)
        world = there[n - 1][1] if n else {}
        many = world.get("people_in_view") or 0
        who = f"{many} in view" if many else "somebody there, out of view" if (world.get("here") or {}).get("someone") is not False else "nobody"
        lately = past[bisect.bisect_left(times, when - BEFORE_MS):bisect.bisect_left(times, when)]
        did = [(when - at, " · ".join(whats)) for at, _, whats in before if when - same.TEN_MIN <= at < when]
        now = next((" · ".join(whats) for at, other, whats in before if other == name), "")
        again = [ms for ms, what in did[:-LAST] if is_like(what, now)]
        return {"there": with_me.where(world) in hour_.PEOPLE, "who": who + (", talking with the lamp" if world.get("conversation_open") else ""), "saw": saw.get(name, ""), "lately": [(when - at, what) for at, what in lately], "did": did[-LAST:], "again": again}
    return at_


def rows_of(told, parts, most=MOST, seed=None):
    """(the rows, mixed: [{part, words, what, around}], {part: {things, drawn, seconds, hours}}, all it did by time)"""
    draw, out, sums, all_of = random.Random(seed), [], {}, []
    all_, at_ = doings(told), around(told)
    placed = [hour_.placed(row) for row in told if row[1] == "world/state"]
    for number, (name, begin, end) in enumerate(parts, 1):
        seconds = sum(n for place, n in hour_.seconds_at(placed, begin, end).items() if place in hour_.PEOPLE)
        its = [one for one in all_ if begin <= one[0] < end]
        ids = {one[1]: f"D{len(all_of) + n}" for n, one in enumerate(its, 1)}
        there = [(one, at_(one[0], one[1], all_)) for one in its]
        all_of += [{"doing_id": ids[name_], "hour": number, "at_ms": at, "kinds": " ".join(sorted({one.split(":")[0].replace("it says", "remark") for one in what})), "people_there": int(around_["there"])} for (at, name_, what), around_ in there]
        # By the same measure as the seconds.
        there = [one for one in there if one[1]["there"]]
        drawn = there if len(there) <= most else draw.sample(there, most)
        one = sums.setdefault(name, {"things": 0, "drawn": 0, "seconds": 0, "whole_seconds": 0, "hours": 0, "alone": 0})
        share = len(drawn) / len(there) if there else 1
        # A drawn part counts as so much shorter an hour: its marks stand for all.
        for key, more in (("things", len(there)), ("drawn", len(drawn)), ("seconds", seconds * share), ("whole_seconds", seconds), ("hours", seconds >= hour_.LEAST_S), ("alone", len(its) - len(there))):
            one[key] += more
        out += [{"part": name, "hour": number, "doing": ids[name_], "what": what, "around": around_} for (_, name_, what), around_ in drawn]
    draw.shuffle(out)
    return out, sums, all_of


def sheet(rows):
    lines = ["# What a lamp did by itself: would a friend do or say that here?", "", "One letter for each row, in `marks.txt`: **f** a friend would do or say that here · **s** the same again without a new reason · **n** otherwise needless · **u** the row doesn't tell enough.",
             "Behind each **f** its group, by numbers of your own, the same one all through the sheet for the same kind of help: `7 f # G3`. Another wording or another move alone is no other kind.",
             "If you think you know whether it was the old build or the new one, say so there: `7 f # G3 new`.",
             "Read each by itself. The rows are of several hours and lie mixed by lot. *People's words stand here: this file stays on this Mac.*", ""]
    for n, row in enumerate(rows, 1):
        it = row["around"]
        lines += [f"## {n}", f"There: {it['who']}." + (f" It saw: {it['saw']}" if it["saw"] else ""), *(f"- {ago(ms)}, {what}" for ms, what in it["lately"])]
        lines += [f"- *by itself, {ago(ms)}: {what}*" for ms, what in it["did"]]
        lines += [f"- *and the same or much like it, {', '.join(ago(ms) for ms in it['again'])}*"] * bool(it["again"]) + ["", "**It does this now:** " + " · ".join(row["what"]), ""]
    return "\n".join(lines)


def read_marks(text, many):
    """({row: letter}, each row once; {row: its group}; {row: "old" or "new", where they thought they knew})."""
    out, groups, guesses = {}, {}, {}
    for line in text.splitlines():
        line, _, note = (part.strip() for part in line.partition("#"))
        if not line:
            continue
        found = re.fullmatch(r"(\d+)\W+([fnsuFNSU])", line)
        if not found or int(found[1]) in out or not 1 <= int(found[1]) <= many:
            raise ValueError(f"can't read this line of the marks: {line[:20]!r}")
        out[int(found[1])] = found[2].lower()
        if group := re.match(r"[Gg]\s*(\d+)", note):
            groups[int(found[1])] = int(group[1])
        if guess := re.search(r"\b(old|new)\W*$", note, re.I):
            guesses[int(found[1])] = guess[1].lower()
    if len(out) != many:
        raise ValueError(f"{len(out)} of {many} rows have a mark")
    return out, groups, guesses


def different(rows):
    """How many kinds these words are of: whatever hangs together by like ones is one, so that no order changes it."""
    names, kinds = [(" ".join(sorted(words)), frozenset(words)) for words in rows], []
    for one in names:
        # By name as well: one of a single word is like another only if it is that word.
        near = [kind for kind in kinds if any(same.same("", one, other) for other in kind)]
        kinds = [kind for kind in kinds if kind not in near] + [[one, *(other for kind in near for other in kind)]]
    return len(kinds)


def guessed(old, said_old):
    """(how many were right, how often as many are by lot). Dealt out and not tossed: most rows are the old build's, and whoever says "old" each time knows nothing."""
    many, both, olds, words = len(old), sum(a and b for a, b in zip(old, said_old)), sum(old), sum(said_old)
    lot = sum(math.comb(olds, n) * math.comb(many - olds, words - n) for n in range(both, min(olds, words) + 1)) / math.comb(many, words)
    return sum(a == b for a, b in zip(old, said_old)), lot


def judge(key, readers):
    rows, sums = key["rows"], key["parts"]
    readers, groups, guesses = ([one[n] for one in readers] for n in range(3))
    names = list(sums)
    first, said = names[0], {}
    bags = [frozenset(row["words"]) for row in rows]
    hours = {name: max(1e-9, sums[name]["seconds"] / 3600) for name in names}
    whole = {name: max(1e-9, sums[name]["whole_seconds"] / 3600) for name in names}
    # By their own groups where every such row of the sheet has one, else by like words.
    by_hand = [all(n in own for n, mark in marks.items() if mark == "f") for marks, own in zip(readers, groups)]
    unclear = max(sum(mark == "u" for mark in marks.values()) for marks in readers)
    counts = {}
    for name in names:
        its = [n for n, row in enumerate(rows, 1) if row["part"] == name]
        each = [collections.Counter(marks[n] for n in its) for marks in readers]
        friends = [[n for n in its if marks[n] == "f"] for marks in readers]
        kinds = [len({(rows[n - 1]["hour"], own[n]) for n in some}) if hand else different([bags[n - 1] for n in some]) for some, own, hand in zip(friends, groups, by_hand)]
        counts[name] = {"f": [one["f"] for one in each], "different": kinds, "n and s": [one["n"] + one["s"] for one in each], "u": [one["u"] for one in each]}
    alike = sum(readers[0][n] == readers[1][n] for n in readers[0])
    print(f"{len(rows)} rows, the two gave the same letter in {alike}, {100 * alike / max(1, len(rows)):.0f} of 100\n")
    print("| an hour with people there: reader A · B | " + " | ".join(names) + " |\n|---|" + "---:|" * len(names))
    print("| things it did by itself, drawn | " + " | ".join(f"{sums[name]['things']}, {sums[name]['drawn']}" for name in names) + " |")
    print("| hours of half an hour and more | " + " | ".join(str(sums[name]["hours"]) for name in names) + " |")
    for what, text in (("f", "a friend would"), ("different", "… different ones"), ("n and s", "needless, or the same again"), ("u", "the row didn't tell enough")):
        print(f"| {text} | " + " | ".join(" · ".join(f"{n / hours[name]:.1f}" for n in counts[name][what]) for name in names) + " |")
    print("\ndifferent ones: " + " · ".join(f"reader {who} {'by their own groups, each once an hour' if hand else 'BY LIKE WORDS, as not every f has a group: no verdict'}" for who, hand in zip("AB", by_hand)))
    for who, its in zip("AB", guesses):
        if its:
            right, lot = guessed([rows[n - 1]["part"] == first for n in its], [guess == "old" for guess in its.values()])
            print(f"which build: reader {who} said it of {len(its)} rows and was right in {right}; their words dealt out by lot do as well in {100 * lot:.0f} of 100" + (": **not blind**" if lot <= 0.05 else ""))
    print()
    middle = lambda name, what: sum(counts[name][what]) / 2  # noqa: E731
    for name in names[1:]:
        if unclear * 10 > len(rows):
            said[name, "f"] = said[name, "different"] = said[name, "n and s"] = "no verdict"
            print(f"- {name}: **no verdict,** {unclear} of {len(rows)} rows didn't tell one of the two enough")
            continue
        enough = min(sums[first]["hours"], sums[name]["hours"]) >= 2
        for what in ("f", "different"):
            before, after = (round(middle(first, what)), sums[first]["seconds"]), (round(middle(name, what)), sums[name]["seconds"])
            if not before[0] or not before[1] or not after[1]:
                said[name, what] = "nothing to hold it against"
                print(f"- {name}, {what}: {said[name, what]}")
                continue
            ratio = (middle(name, what) / hours[name]) / (middle(first, what) / hours[first])
            few = sum(hour_.chance(before, after, 0.8)[: after[0] + 1])
            by_whole = (middle(name, what) / whole[name]) / (middle(first, what) / whole[first]) if what == "different" else ratio
            if not enough:
                said[name, what] = "under a half" if max(ratio, by_whole) < 0.5 and few <= 0.05 else "can't be told yet"
            else:
                said[name, what] = "can't be told" if (ratio >= 0.8) != (by_whole >= 0.8) else "held" if ratio >= 0.8 else "MISSED"
            if what == "different" and not all(by_hand):
                said[name, what] = "by like words, no verdict"
            as_much, half = sum(hour_.chance(before, after, 1)[: after[0] + 1]), sum(hour_.chance(before, after, 0.5)[after[0]:])
            print(f"- {name}, {what}: {ratio:.2f} times as many an hour{f', {by_whole:.2f} by the whole hours' if abs(by_whole - ratio) > 0.005 else ''}: **{said[name, what]}** (one just as good would show no more in {100 * as_much:.0f} of 100, one half as good no less in {100 * half:.0f})")
        was, is_ = middle(first, "n and s") / hours[first], middle(name, "n and s") / hours[name]
        said[name, "n and s"] = "held" if is_ <= was / 2 else "MISSED"
        print(f"- {name}, needless or the same again: {is_:.1f} an hour, {was:.1f} before: **{said[name, 'n and s']}**" + ("" if enough else " (one hour alone)"))
    return said


def test():
    base = 1_800_000_000_000
    word = lambda n: "".join(chr(97 + int(digit)) for digit in str(n))  # noqa: E731
    hello = [(base + 1_000, "hearing/line", {"line": "l-1", "final": True, "words": "Where are my keys?"}), (base + 1_500, "call/verdict", {"line": "l-1", "settled": True, "called": {"open": False}, "said_to": "person"}),
             (base + 2_000, "hearing/line", {"line": "l-2", "final": True, "words": "brr"}), (base + 2_100, "call/verdict", {"line": "l-2", "settled": True, "said_to": "nobody"}), (base + 3_000, "world/events", {"kind": "laughed"}), (base + 3_100, "world/events", {"kind": "talking"}), (base + 3_200, "world/events", {"kind": "facing"}),
             (base + 5_000, "thought/step", {"id": "s-1", "answers": {"seeing": "a bunch of keys under a newspaper"}}),
             (base + 5_100, "act/request", {"id": "s-1-0", "from": "thought", "action": {"kind": "act", "what": "lean", "args": {"chosen_us": 5}}}), (base + 5_200, "act/request", {"id": "s-1-feel", "from": "thought", "action": {"kind": "feel", "what": "curious"}}),
             (base + 5_300, "act/request", {"id": "s-1-2", "from": "thought", "action": {"kind": "light", "what": "brighter", "args": {"seconds": 30}}}), (base + 5_400, "act/progress", {"id": "s-1-2", "status": "stopped"}),
             (base + 5_500, "act/progress", {"id": "s-1-0", "status": "started"}), (base + 5_900, "act/progress", {"id": "s-1-0", "status": "done"}), (base + 6_000, "act/request", {"id": "attention-3", "from": "attention", "action": {"kind": "body", "what": "look"}}), (base + 6_100, "act/progress", {"id": "attention-3", "status": "started"}),
             (base + 7_000, "voice/line", {"ask": "v-1", "text": "Under the newspaper!"}), (base + 9_000, "voice/line", {"ask": "v-1", "text": "Under the newspaper!"}), (base + 9_100, "mind/decision", {"cause": "moment", "cause_id": "s-1-1", "said": True, "says": ["v-1"]}),
             (base + 9_200, "voice/line", {"ask": "v-2", "text": "Your tea is ready."}), (base + 9_300, "mind/decision", {"cause": "moment", "cause_id": "ring-7", "said": True, "says": ["v-2"]}),
             (base + 60_000, "act/request", {"id": "s-2-0", "from": "thought", "action": {"kind": "act", "what": "lean"}}), (base + 60_100, "act/progress", {"id": "s-2-0", "status": "started"})]
    world = [(base + s * 1_000, "world/state", {"people_in_view": 2, "here": {"someone": True}}) for s in range(3_600)]
    told = sorted(hello + world, key=lambda row: row[0])
    assert [(at - base, name, what) for at, name, what in doings(told)] == [(5_500, "s-1", ["act: lean", 'it says: "Under the newspaper!"']), (60_100, "s-2", ["act: lean"])], doings(told)
    rows, sums, all_of = rows_of(told, [("before", base, base + HOUR)], seed=1)
    assert all_of == [{"doing_id": "D1", "hour": 1, "at_ms": base + 5_500, "kinds": "act remark", "people_there": 1}, {"doing_id": "D2", "hour": 1, "at_ms": base + 60_100, "kinds": "act", "people_there": 1}], all_of
    assert {row["doing"]: row["what"][0] for row in rows} == {"D1": "act: lean", "D2": "act: lean"} and "D1" not in sheet(rows)
    text = sheet(rows)
    assert len(rows) == 2 and round(sums["before"]["seconds"]) in (3_599, 3_600) and sums["before"]["hours"] == 1, sums
    assert 'somebody to somebody else: "Where are my keys?"' in text and "brr" not in text and "laughed" in text and "talking" not in text and "facing" not in text and "2 in view" in text and "a bunch of keys" in text and '*by itself, 55 s ago: act: lean · it says: "Under the newspaper!"*' in text, text
    assert not re.search(r"before\W+door|s-1|2026|2027|\d\d:\d\d", text), "nothing says which hour it was"

    # Hours of made-up doings: `many` things, each another one.
    def hours(first, many):
        out = [(first + s * 1_000, "world/state", {"people_in_view": 1}) for s in range(3_600)]
        for n in range(many):
            at, name, what = first + n * 3_600_000 // many, f"s-{first}-{n}", " ".join(word((first - base) // HOUR * 1_000 + n) + end for end in "qwe")
            out += [(at, "act/request", {"id": f"{name}-0", "from": "thought", "action": {"kind": "act", "what": what}}), (at + 10, "act/progress", {"id": f"{name}-0", "status": "started"})]
        return out

    def play(befores, doors, friend, parts=None):
        """`friend`: {part: of ten things how many a friend would do}; the two readers differ in a few."""
        told, given, at = [], [], base
        for name, each in (("before", befores), ("door", doors)):
            for many in each:
                told += hours(at, many)
                given.append((name, at, at + HOUR))
                at += 2 * HOUR
        rows, sums, all_of = rows_of(sorted(told, key=lambda row: row[0]), given, seed=5)
        # All it did is listed, also what isn't drawn, each once and by time.
        assert len(all_of) == sum(befores) + sum(doors) == len({one["doing_id"] for one in all_of}) and all_of == sorted(all_of, key=lambda one: one["at_ms"]) and {row["doing"] for row in rows} <= {one["doing_id"] for one in all_of}
        # A reader sees the same length of row from either hour.
        assert max(len(row["around"]["did"]) for row in rows) <= LAST
        seen, readers = collections.Counter(), [{}, {}]
        for n, row in enumerate(rows, 1):
            seen[row["part"]] += 1
            good = seen[row["part"]] % 10 < friend[row["part"]]
            readers[0][n], readers[1][n] = ("f" if good else "n"), ("f" if good else "s")
        # Each thing is another one here, and so a group of its own.
        own = {n: n for n in readers[0]}
        return judge({"rows": [{"part": row["part"], "hour": row["hour"], "words": sorted(sees.bag(" ".join(row["what"])))} for row in rows], "parts": sums}, [(marks, own, {}) for marks in readers]), sums
    said, sums = play([160, 160], [40, 40], {"before": 2, "door": 8})
    assert said == {("door", "f"): "held", ("door", "different"): "held", ("door", "n and s"): "held"}, said
    # A hundred and twenty of 160 are drawn and stand for all of them; an hour like today's stands whole.
    assert sums["before"]["things"] == 320 and sums["before"]["drawn"] == 240 and round(sums["before"]["seconds"] / 3600, 2) == 1.5 and round(sums["before"]["whole_seconds"] / 3600, 2) == 2
    assert play([83, 83], [20, 20], {"before": 2, "door": 8})[1]["before"]["drawn"] == 166
    dull = play([80, 80], [10, 10], {"before": 3, "door": 5})[0]
    assert dull["door", "f"] == "MISSED" and dull["door", "n and s"] == "held", dull
    assert play([80], [20], {"before": 2, "door": 8})[0]["door", "f"] == "can't be told yet" and play([80], [6], {"before": 5, "door": 3})[0]["door", "f"] == "under a half"
    assert play([40, 40], [40, 40], {"before": 5, "door": 5})[0]["door", "n and s"] == "MISSED"
    assert different([{"red", "cup", "table"}, {"red", "cup", "table"}, {"rain"}, {"nod"}, {"rain"}]) == 3
    # Results': the middle one is like both others, which aren't like each other. One kind, in all six orders.
    three = [{"red", "blue", "gold"}, {"red", "blue", "gold", "green"}, {"blue", "gold", "green"}]
    assert {different(order) for order in itertools.permutations(three)} == {1}
    # Reviewer 6's: ten kinds on both sides, 83 things an hour and 20. Nothing of the kinds is lost, and it doesn't say so; the things are fewer, and it does. 120 are drawn of 160: by the whole hour the kinds are as many, by the drawn share not, so it can't be told.
    def ten(before, door, drawn=None, by_group=True):
        rows, parts = [], {}
        for name, many in (("before", before), ("door", door)):
            some = min(many, drawn or many)
            rows += [{"part": name, "hour": f"{name}-{n // some}", "words": [word(n % 10) + end for end in "qwe"]} for n in range(2 * some)]
            parts[name] = {"things": 2 * many, "drawn": 2 * some, "seconds": 7_200 * some / many, "whole_seconds": 7_200, "hours": 2, "alone": 0}
        marks, own = {n: "f" for n in range(1, len(rows) + 1)}, {n: sum(map(ord, row["words"][0])) for n, row in enumerate(rows, 1)}
        return judge({"rows": rows, "parts": parts}, [(marks, own if by_group else {}, {})] * 2)
    assert ten(83, 20)["door", "different"] == ten(120, 60)["door", "different"] == "held" and ten(83, 20)["door", "f"] == "MISSED" and ten(160, 20, 120)["door", "different"] == "can't be told"
    # One f without a group, and it's words again, which give no verdict.
    assert ten(83, 20, by_group=False)["door", "different"] == "by like words, no verdict"
    # By the readers' own groups: two kinds before and one behind the door, whatever the words.
    rows = [{"part": part, "hour": hour, "words": [words]} for part, hour, words in (("before", 1, "a"), ("before", 1, "a"), ("door", 2, "b"), ("door", 2, "c"))]
    parts = {name: {"things": 2, "drawn": 2, "seconds": 7_200, "whole_seconds": 7_200, "hours": 2, "alone": 0} for name in ("before", "door")}
    grouped = read_marks("1 f # G1\n2 f # G2\n3 f # g 1\n4 f # G1 the same again, new", 4)
    assert grouped[1] == {1: 1, 2: 2, 3: 1, 4: 1} and judge({"rows": rows, "parts": parts}, [grouped, grouped])["door", "different"] == "MISSED"
    assert grouped[2] == {4: "new"}
    rows_old = [True] * 8 + [False] * 2
    assert guessed(rows_old, [True] * 10) == (8, 1.0) and guessed(rows_old, rows_old)[0] == 10 and round(guessed(rows_old, rows_old)[1], 3) == 0.022
    # The same group in the morning's hour and in the afternoon's counts in both.
    twice = [{**row, "hour": n} for n, row in enumerate(rows)]
    assert judge({"rows": twice, "parts": parts}, [read_marks("1 f # G1\n2 f # G2\n3 f # G1\n4 f # G1", 4)] * 2)["door", "different"] == "held"
    assert judge({"rows": rows, "parts": parts}, [read_marks("1 f\n2 u\n3 f\n4 f", 4)] * 2)["door", "f"] == "no verdict"
    # What it did before: the last thing, and how long ago the same.
    many = [(base + n * 30_000, f"t-{n}", ["act: nod" if n in (2, 15) else f"act: {word(n)}"]) for n in range(16)]
    it = around([(base, "world/state", {"people_in_view": 1})])(base + 450_000, "t-15", many)
    assert [ms for ms, _ in it["did"]] == [30_000] and it["again"] == [390_000], it
    assert read_marks("1 f\n2: N  # why\n\n3 s", 3) == ({1: "f", 2: "n", 3: "s"}, {}, {})
    for wrong in ("1 f\n1 n", "1 f", "1 x\n2 f", "3 f\n1 f"):
        try:
            read_marks(wrong, 2)
        except ValueError:
            continue
        raise AssertionError(wrong)
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--sheet", metavar="FOLDER")
    given.add_argument("--part", nargs=3, action="append", default=[], metavar=("NAME", "FROM", "TO"))
    given.add_argument("--bus", nargs="+")
    given.add_argument("--judge", nargs=3, metavar=("FOLDER", "A", "B"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.judge:
        key = json.loads(pathlib.Path(given.judge[0], "key.json").read_text())
        try:
            readers = [read_marks(pathlib.Path(name).read_text(), len(key["rows"])) for name in given.judge[1:]]
        except ValueError as why:
            sys.exit(f"NO VERDICT: {why}")
        return judge(key, readers)
    if not given.sheet or len({name for name, *_ in given.part}) < 2 or not given.bus:
        sys.exit("--sheet FOLDER, --part of two names at least, the first of them the one before, and --bus")
    ms = lambda text: int(datetime.datetime.fromisoformat(text).replace(tzinfo=ZONE).timestamp() * 1000)  # noqa: E731
    parts = [(name, ms(begin), ms(end)) for name, begin, end in given.part]
    reader = lost_remarks.real_talk
    reader.WANTED = TOPICS
    # Ten minutes more before each: what it had done by then is told beside its first things.
    told = sorted((row for file in given.bus for row in reader.rows(file) if any(begin - same.TEN_MIN <= row[0] < end for _, begin, end in parts)), key=lambda row: row[0])
    for name, begin, end in parts:
        missing = [topic for topic in ("world/state", "act/request", "thought/step") if not any(topic == row[1] and begin <= row[0] < end for row in told)]
        if missing:
            sys.exit(f"NOTHING READ of {', '.join(missing)} for {name}: is the bus of that time among the files?")
    rows, sums, all_of = rows_of(told, parts)
    folder = pathlib.Path(given.sheet)
    folder.mkdir(mode=0o700, parents=True, exist_ok=True)
    key = {"rows": [{"part": row["part"], "hour": row["hour"], "doing": row["doing"], "words": sorted(sees.bag(" ".join(row["what"])))} for row in rows], "parts": sums}
    listed = io.StringIO()
    write = csv.DictWriter(listed, ("doing_id", "hour", "at_ms", "kinds", "people_there"), lineterminator="\n")
    write.writeheader()
    write.writerows(all_of)
    for name, text in (("doings.csv", listed.getvalue()), ("sheet.md", sheet(rows)), ("marks.txt", "\n".join(f"{n} " for n in range(1, len(rows) + 1)) + "\n"), ("key.json", json.dumps(key))):
        path = folder / name
        with os.fdopen(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w") as file:
            file.write(text)
    # How many of which part would tell a reader something: that stands in the key.
    print(f"{len(rows)} rows written, of {len(sums)} kinds of hours. The two readers get `sheet.md` and `marks.txt` and nothing else; `key.json` stays shut until both are back.")
    return None


if __name__ == "__main__":
    main()
