#!/usr/bin/env python3
"""Row 8 on a real lamp: how long after its time is a timer heard? By the loudspeaker, not by what the lamp meant to do. No model is asked, nothing is written.

    python3 -B timers_heard.py [--expect N] FILE_OR_FOLDER...
    python3 -B timers_heard.py --test

FILE is a recording, {at, t, b} a line, packed or not. It needs `schedule/due`, `mind/decision`, `act/progress`, `speaker/played` and `voice/saying`; `hearing/turn` if it is there. It prints numbers and seconds: no word, no
name of a timer, no time of day.

- **Due:** `schedule/due` says how late something is, stamped on the lamp's clock. That is the moment it was set for, whenever it was offered.
- **Heard:** the first sample of its telling at the loudspeaker (`speaker/played`), the ring's if it rings, that isn't
  silent. Where the record lacks a sample before it, or the first of its lines, when it began isn't known.
- **Whose sound it is** stands in the record: `mind/decision` names, by the telling's id, the lines that carry its words, and the loudspeaker plays them under the same names. Nothing is guessed from
  what lay near it.
- **The ring:** what sounds of a telling before its first word (`voice/saying` says at which sample that begins): shown only if every sample until then was played, and not all of it silent. It says that
  something sounded there, not what.
- **Not timed**, neither in time nor late, and shown with why: no telling of its own in the record, its sound not named or its start not there, heard before it could be, or due where the end of the one before it is missing.
- **Its time isn't known:** it fell due or was told, and no `schedule/due` says how late it was. It could be a late one of any kind, so more than one in ten of these or of the not timed withholds a kind's bar.
- **`--expect N`:** how many should have fallen due by the play list, without the cancelled. Fewer or more: no bar is held.
- **One line for two** timers is told so, as far as the record names both. What is due together may be told in one reply that carries the first one's name alone: then the other has no telling of its own here.
- **Told whole:** the voice said it was done, or the loudspeaker played every sample of each of its lines.
- **Behind another:** another timer was being told as this one fell due. Then it is held against the end of that telling. **While it spoke** and **while they spoke** are shown apart and have no bar:
  there it waits on purpose.

**Bars, written before any run:** alone, 9 of 10 heard within 0.3 s of their time · behind another, 9 of 10 within 0.5 s of its end · all with a ring before the words · every one told once. A kind with fewer than 10, or
with more than one in ten not timed, is shown, and neither held nor missed."""
import collections
import contextlib
import gzip
import io
import json
import os
import re
import statistics
import sys

TOPICS = ("schedule/due", "act/progress", "speaker/played", "voice/saying", "mind/decision", "hearing/turn")
NEEDED = TOPICS[:5]
DUE = re.compile(r"^due-([0-9a-f]+)-(\d+)-(\d+)-\d+$")
RATE = 24_000
ALONE, BEHIND, ITS_OWN, THEIRS, UNKNOWN = "alone", "behind another", "while it spoke", "while they spoke", "its time isn't known"
NO_END = "the end of the one before it isn't in the record"
BARS_US = {ALONE: 300_000, BEHIND: 500_000}
RIGHT, ENOUGH = 0.9, 10
# One telling goes on over a gap as short as this. What is due is known to the millisecond.
GOES_ON_US, KNOWN_US = 300_000, 2_000


def rows(file):
    with open(file, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    wanted = re.compile("|".join(re.escape(f'"{topic}"') for topic in TOPICS))
    with (gzip.open if packed else open)(file, "rt", errors="replace") as lines:
        try:
            for text in lines:
                if wanted.search(text[:300]) or wanted.search(text[-300:]):
                    try:
                        row = json.loads(text)
                    except ValueError:
                        continue
                    if row.get("t") in TOPICS and isinstance(row.get("b"), dict) and row.get("at"):
                        yield int(row["at"]), row["t"], row["b"]
        except EOFError:
            return


def one_clock(found):
    """Whether what is due and what is heard are stamped on one clock: held against the recording's own."""
    apart = lambda topic, stamp: statistics.median([at * 1000 - stamp(b) for at, t, b in found if t == topic and stamp(b)] or [0])
    due, heard = apart("schedule/due", lambda b: (b.get("stamp") or {}).get("at_us")), apart("speaker/played", lambda b: b.get("end_us"))
    return abs(due - heard) < 1_000_000, (due - heard) / 1e6


def stretches(spans):
    """[start, end] of what lies together, in order."""
    out = []
    for start, end in sorted(spans):
        if out and start <= out[-1][1] + GOES_ON_US:
            out[-1][1] = max(out[-1][1], end)
        else:
            out.append([start, end])
    return out


def first_heard(pieces):
    """When its first sample that isn't silent sounded: None unless each sample until then was played."""
    have = 0
    for start, end, at, _, level in sorted(pieces):
        if start > have:
            return None
        if level > 0:
            return at
        have = max(have, end)
    return None


def before_words(pieces, first):
    """Seconds that sounded before the sample `first`: None unless each sample until then was played and some of it was louder than nothing."""
    have, loud = 0, False
    for start, end, _, _, level in sorted(pieces):
        if start > have or have >= first:
            break
        have, loud = max(have, end), loud or level > 0 and end <= first  # One that runs into the word may be loud by the word alone.
    return first / RATE if have >= first and (loud or not first) else None


def why_no_ring(pieces, first):
    """Why nothing can be said of what sounded before the words that begin at the sample `first`."""
    if first is None:
        return "where its words begin isn't in the record"
    have = 0
    for start, end, *_ in sorted(pieces):
        if start > have:
            break
        have = max(have, end)
    if have < first:
        return f"of the {first / RATE:.2f} s before its words {have / RATE:.2f} are in the record without a gap"
    if any(start < first < end and level > 0 for start, end, _, _, level in pieces):
        return "what sounds in the piece its words begin in may be the words alone"
    return f"the {first / RATE:.2f} s before its words were silent"


def tellings(found):
    """What fell due, in order: when, when it was heard, what it waited for, what sounded before its words, how often it was told, and why it isn't timed."""
    seen, due, played, words, speech, turns, says, whole, ends = {}, {}, collections.defaultdict(set), {}, collections.defaultdict(dict), [], {}, set(), {}
    late = set()
    for _, topic, b in found:
        if topic == "schedule/due":
            one, stamp = b.get("oldest") or {}, (b.get("stamp") or {}).get("at_us")
            if one:
                key = (str(b.get("store_id"))[:8], str(one["id"]), str(one["delivery"]))
                seen.setdefault(key, stamp or 0)
                if stamp and one.get("late_by_ms") is not None:
                    due.setdefault(key, stamp - one["late_by_ms"] * 1000)
        elif topic == "speaker/played" and b.get("of"):
            if b.get("ended") == "whole":
                whole.add(b["of"])
            if b["to"] > b["from"]:
                played[b["of"]].add((b["from"], b["to"], b["start_us"], b["end_us"], b.get("level") or 0))
        elif topic == "voice/saying" and (b.get("words") or "").strip():
            ends[b["of"]] = max(ends.get(b["of"], 0), b.get("to") or 0)
            # Where its first words begin, told anew until they sound. A sentence said again behind its own first try begins later, and that try is no ring.
            # First told once it sounds, it counts too. Told otherwise after that, it may have rung or begun anew: nobody can tell.
            if not b.get("at"):
                line, sounded = b["of"], max((piece[1] for piece in played.get(b["of"], ())), default=0)
                if line not in words:
                    words[line] = b["from"]
                    late |= {line} if sounded else set()
                elif sounded <= (words[line] or 0):
                    words[line] = b["from"]
                elif line in late and words[line] != b["from"]:
                    words[line] = None
        elif topic == "act/progress" and b.get("kind") == "speech" and b.get("at_us"):
            speech[b["id"]].setdefault(b.get("status"), b["at_us"])
        elif topic == "mind/decision" and DUE.match(str(b.get("cause_id"))) and b.get("says"):
            says[b["cause_id"]] = b["says"]
        elif topic == "hearing/turn":
            turns.append((b.get("since_us") or 0, b.get("state")))
    turns.sort()
    told, lines = collections.defaultdict(list), {}
    for name, went in speech.items():
        if DUE.match(name) and "started" in went:
            told[DUE.match(name).groups()].append((went["started"], name))
            lines[name] = [line for line in says.get(name) or [name] if line in played]
            seen.setdefault(DUE.match(name).groups(), went["started"])
    whose = collections.defaultdict(set)
    for name, its in lines.items():
        for line in its:
            whose[line].add(DUE.match(name).groups())
    others = [[line] for line in played if line not in whose]
    # Told whole by the voice, and the record of its sound stops short of its words: from there until then it may still have sounded.
    gaps = []
    for name, its in lines.items():
        short = [line for line in its if max(piece[1] for piece in played[line]) < ends.get(line, 0)]
        last = (says.get(name) or [name])[-1]
        if last not in played and ends.get(last) and "done" in speech[name]:
            # The whole of its last line is lost (dev.sh, 8170410081): from the end of what was heard of it, or from its start.
            gaps.append((name, max((piece[3] for line in its for piece in played[line]), default=speech[name].get("started", 0)), speech[name]["done"]))
        elif short and "done" in speech[name]:
            gaps.append((name, max(piece[3] for piece in played[short[-1]]), speech[name]["done"]))
    out = []
    for key, at in sorted({**seen, **due}.items(), key=lambda one: one[1]):
        its = [name for _, name in sorted(told.get(key, []))]
        mine = lines[its[0]] if its else []
        first = (says.get(its[0]) or its)[0] if its else None
        heard = first_heard(played[first]) if first in played else None

        def over(those):
            """The end of the last that sounded of whatever was under way as this fell due, before this was heard: a story may go on behind it. A line is one, with the pause between its ring and its words."""
            ends = []
            for its_lines in those:
                pieces = [played[line] for line in its_lines]
                if any(start <= at < end for start, end in stretches([(min(piece[2] for piece in line), max(piece[3] for piece in line)) for line in pieces])):
                    ends += [piece[3] for line in pieces for piece in line if heard is None or piece[2] < heard]
            return max((end for end in ends if end > at), default=None)

        behind = over([lines[name] for name in lines if name not in its and not set(lines[name]) & set(mine)])
        spoke, state = over(others), next((how for since, how in reversed(turns) if since <= at), None)
        waited = behind or spoke or at
        why = ("no telling of its own" if not its else "its sound isn't named here" if not mine else "its start isn't in the record" if heard is None
               else NO_END if any(name not in its and (start <= at < end + GOES_ON_US or behind == start) for name, start, end in gaps)
               else "heard before it could be" if heard < waited - KNOWN_US else None)
        if key not in due:
            why = UNKNOWN
        out.append({"key": key, "due": at, "heard": heard, "from": waited, "why": why, "shared": any(len(whose[line]) > 1 for line in mine),
                    "ring": before_words(played[first], words[first]) if first in played and words.get(first) is not None else None,
                    "no_ring": why_no_ring(played[first], words.get(first)) if first in played else "its sound isn't in the record",
                    "unsure": why == NO_END and not behind, "kind": UNKNOWN if key not in due else BEHIND if behind or why == NO_END else ITS_OWN if spoke else THEIRS if state in ("speaking", "pausing", "resumed") else ALONE,
                    "told": sum("done" in speech[name] or bool(says.get(name)) and set(says[name]) <= whole for name in its), "ends": [how for name in its for how in speech[name] if how != "started"]})
    return out


def tell(found, expect=None):
    lacks = [topic for topic in NEEDED if not any(t == topic for _, t, _ in found)]
    if lacks:
        sys.exit(f"nothing is shown: the recording has no {', '.join(lacks)}")
    same, apart = one_clock(found)
    if not same:
        sys.exit(f"nothing is shown: what is due and what is heard are stamped {apart:.1f} s apart")
    all_of_it = tellings(found)
    print("| | how | heard after its time, s | after what it waited for, s | sound before the first word, s | told whole | |\n|---:|---|---:|---:|---:|---:|---|")
    number = lambda n: "" if n is None else f"{n:.2f}"
    for n, one in enumerate(all_of_it, 1):
        late = None if one["heard"] is None or one["kind"] == UNKNOWN else (one["heard"] - one["due"]) / 1e6
        after = None if one["heard"] is None or one["from"] == one["due"] or one["kind"] == UNKNOWN else (one["heard"] - one["from"]) / 1e6
        notes = [one["why"] and f"not timed: {one['why']}", one["ring"] is None and f"before its words: {one['no_ring']}", one["shared"] and "one line for two", one["told"] != 1 and "ended: " + (", ".join(one["ends"]) or "not in the record")]
        print(f"| {n} | {one['kind']} | {number(late)} | {number(after)} | {number(one['ring'])} | {one['told']} | {' · '.join(note for note in notes if note)} |")
    out = {}
    print("\n| | timers | not timed | in time | the middle, s | the longest, s | the bar |\n|---|---:|---:|---:|---:|---:|---|")
    said = lambda right, n: f"not shown, fewer than {ENOUGH}" if n < ENOUGH else "held" if right >= RIGHT * n else "missed"
    unknown = sum(one["kind"] == UNKNOWN for one in all_of_it)
    # It fell due where the end of the one before is lost: it stands behind another, and may have been alone.
    unsure = sum(one["unsure"] for one in all_of_it)
    all_there = expect in (None, len(all_of_it))
    for kind in (ALONE, BEHIND, ITS_OWN, THEIRS, UNKNOWN):
        all_its = [one for one in all_of_it if one["kind"] == kind]
        its = [one for one in all_its if not one["why"]]
        waits = [(one["heard"] - one["from"]) / 1e6 for one in its]
        right = sum(one["heard"] - one["from"] <= BARS_US[kind] for one in its) if kind in BARS_US else None
        out[kind] = (len(its), right)
        if all_its:
            print(f"| {kind} | {len(all_its)} | {len(all_its) - len(its)} | {'' if right is None else right} | {number(statistics.median(waits) if waits else None)} | {number(max(waits, default=None))} | {'none' if right is None else "not shown, not all are there" if not all_there else said(right, len(its)) if len(its) >= RIGHT * (len(all_its) + unknown + unsure * (kind == ALONE)) else "not shown, too many not timed"} |")
    rings, n = sum((one["ring"] or 0) > 0 for one in all_of_it), len(all_of_it)
    silent = sum(one["ring"] == 0 or one["ring"] is None and one["no_ring"].endswith("were silent") for one in all_of_it)
    unseen = n - rings - silent
    once = sum(one["told"] == 1 for one in all_of_it)
    whole = lambda right: f"not shown, fewer than {ENOUGH}" if n < ENOUGH else "missed" if right < n else "held" if all_there else "not shown, not all are there"
    if expect is not None:
        print(f"\n{n} fell due or were told here, {expect} should have by the play list." + ("" if all_there else " **They differ: no bar is held.**"))
    print(f"\n| all {n} | | the bar |\n|---|---:|---|\n| something sounds before the words | {rings} | {f"not shown, of {unseen} it can't be told" if unseen and not silent else whole(rings)} |\n| told whole, once | {once} | {whole(once)} |")
    return {**out, "rings": rings, "unseen": unseen, "once": once, "why": [one["why"] for one in all_of_it], "shared": sum(one["shared"] for one in all_of_it)}


def test():
    def made(dues, others=(), clock_us=0, ring=0.8, twice=False, told_after=0, lacks=(0, 0), level=0.5, split=None, one_line=False, pause=0, silent=0, ends="done"):
        """dues: [(due s, heard s)]. Each is told for the ring and one second of words, in pieces of 20 ms. `lacks`: seconds of its sound that the record lost. `split`: from there on in another line."""
        found = []
        add = lambda s, topic, body: found.append((round(s * 1000), topic, body))
        us = lambda s: round(s * 1e6)
        for n, (due, heard) in enumerate(dues, 1):
            add(due + 0.05, "schedule/due", {"store_id": "ab" * 16, "stamp": {"at_us": us(due + 0.05)}, "pending": 1, "oldest": {"id": n, "delivery": 1, "late_by_ms": 50}})
            for again in range(1 + twice):
                begins, name, line = heard + 5 * again, f"due-abababab-{n}-1-{again}", f"d-{1 if one_line else n}-{again}"
                add(begins, "act/progress", {"id": name, "kind": "speech", "status": "started", "at_us": us(begins + told_after)})
                add(begins, "mind/decision", {"id": line, "cause": "moment", "cause_id": name, "said": True, "says": [line] + [line + "b"] * bool(split)})
                add(begins, "voice/saying", {"of": line, "at": 0, "words": "tea", "from": 0})
                add(begins + 0.01, "voice/saying", {"of": line, "at": 0, "words": "tea", "from": round(ring * RATE), "to": round((split or ring + 1) * RATE)})
                for piece in range(round((ring + 1) * 50)):
                    at, of, start = piece / 50, line, 0
                    waits = pause if at >= ring else 0
                    if split and at >= split - 0.001:
                        of, start = line + "b", split
                    if not lacks[0] <= at < lacks[1]:
                        add(begins + waits + at + 0.02, "speaker/played", {"of": of, "from": round((at - start) * RATE), "to": round((at - start + 0.02) * RATE), "start_us": us(begins + waits + at) + clock_us, "end_us": us(begins + waits + at + 0.02) + clock_us, "level": 0 if at < silent else 0.5 if at >= ring else level})
                if ends == "whole":
                    for of in [line] + [line + "b"] * bool(split):
                        add(begins + pause + ring + 1.01, "speaker/played", {"of": of, "from": 9, "to": 9, "start_us": us(begins), "end_us": us(begins), "level": 0, "ended": "whole"})
                add(begins + pause + ring + 1, "act/progress", {"id": name, "kind": "speech", "status": "done" if ends == "done" else "lost", "at_us": us(begins + ring + 1)})
        for begins, ends in others:
            add(ends, "speaker/played", {"of": f"s-{begins}", "from": 0, "to": 9, "start_us": us(begins), "end_us": us(ends), "level": 0.5})
        return sorted(found, key=lambda row: row[0])

    ten = [(10 * n, 10 * n + 0.1) for n in range(1, 11)]
    has = lambda out, **want: [out[key] for key in want] == list(want.values()) or sys.exit(f"not ok: {want}, {out}")
    out = tell(made(ten))
    has(out, rings=10, once=10, shared=0)
    assert out[ALONE] == (10, 10) and out[BEHIND] == (0, 0)
    # Two late of ten: 0.3 s is in time, and 0.31 is late.
    assert tell(made([(10 * n, 10 * n + (0.31 if n < 3 else 0.3)) for n in range(1, 11)]))[ALONE] == (10, 8)
    # The second falls due while the first is told, until 12.0: held against that end, not against its own time; in one line and in two.
    for split in (None, 0.9):
        out = tell(made([(10, 10.2), (11.5, 12.4), (30, 30.1), (31, 32.5)], split=split))
        assert out[ALONE] == (2, 2) and out[BEHIND] == (2, 1), out
    # It falls due in the short gap between the first one's two lines.
    assert tell(made([(10, 10.2), (11.2, 12.4)], split=0.9, lacks=(0.9, 1.1)))[BEHIND] == (1, 1)
    # It falls due in the pause between the first one's ring and its words, 0.6 s, and waits for the end of those: 12.6.
    assert tell(made([(10, 10.2), (11.2, 13)], pause=0.6))[BEHIND] == (1, 1)
    # An answer that sounds, or somebody who speaks, as it falls due.
    assert tell(made([(10, 12.1)], others=[(9, 12)]))[ITS_OWN] == (1, None)
    for state, kind in (("speaking", THEIRS), ("pausing", THEIRS), ("resumed", THEIRS), ("ended", ALONE), ("goes_on", ALONE)):
        assert tell(sorted(made([(10, 13)]) + [(9000, "hearing/turn", {"state": state, "since_us": 9_000_000})], key=lambda row: row[0]))[kind][0] == 1, state
    # A story under way stops for it at 12 and goes on behind it.
    story = lambda start, end: (round(end * 1000), "speaker/played", {"of": "s-1", "from": round(start * RATE), "to": round(end * RATE), "start_us": round(start * 1e6), "end_us": round(end * 1e6), "level": 0.5})
    out = tell(sorted(made([(10, 12.1)]) + [story(5, 12), story(15, 40)], key=lambda row: row[0]))
    has(out, why=[None])
    assert out[ITS_OWN] == (1, None)
    # A sound before the words counts if it was played, whole, and louder than nothing.
    has(tell(made(ten, ring=0)), rings=0, unseen=0)
    # Where its words begin isn't told, or a piece of its first sound is lost: it can't be told whether it rang. That is no "no".
    one = next(row[2]["of"] for row in made(ten) if row[1] == "voice/saying")
    has(tell([row for row in made(ten) if row[1] != "voice/saying" or row[2]["of"] == one]), rings=1, unseen=9, once=10)
    has(tell([row for row in made(ten) if row[1] != "speaker/played" or not 4_800 <= row[2]["from"] < 5_200]), rings=0, unseen=10, once=10)
    # The one piece that sounds runs into its words: whose sound it is nobody can tell.
    edge = round(0.8 * RATE)
    into = lambda b: {**b, "level": 0.5, "to": b["to"] + 240} if b["to"] == edge else {**b, "level": 0} if b["to"] < edge else b    # noqa: E731
    has(tell([(at, t, into(b) if t == "speaker/played" else b) for at, t, b in made(ten)]), rings=0, unseen=10)
    # Where its words begin is told 0.1 s after it began to sound: it rang all the same.
    after = lambda found: sorted([(at + 100, t, b) if t == "voice/saying" else (at, t, b) for at, t, b in found], key=lambda row: row[0])    # noqa: E731
    has(tell(after([row for row in made(ten) if row[1] != "voice/saying" or row[2]["from"]])), rings=10, unseen=0)
    # Told first as the beginning and then as later, both once it sounded: a ring, or a sentence begun anew.
    has(tell(after(made(ten))), rings=0, unseen=10)
    # Its first sound is there, and silent.
    has(tell(made(ten, silent=0.8)), rings=0, unseen=0)
    # A sentence that begins anew 0.4 s after its first try: no ring where there was none, and 0.8 s where there was.
    anew = lambda found, at, **more: sorted(found + [(row[0] + 410 + round(at * 1000), "voice/saying", {"of": row[2]["of"], "words": "tea", "from": round((at + 0.4) * RATE), "at": 0, **more})
                                                     for row in found if row[1] == "voice/saying" and "to" not in row[2]], key=lambda row: row[0])
    has(tell(anew(made(ten, ring=0), 0)), rings=0)
    assert all(one["ring"] == 0.8 for one in tellings(anew(made(ten), 0.8)))
    # Of its two sentences only the second is told: what lay before that one was words.
    second = [(at, topic, {**b, "at": 4} if topic == "voice/saying" else b) for at, topic, b in made(ten)]
    has(tell(second), rings=0)
    # Silent until the word, which begins in the middle of a piece: that piece is loud, and nobody knows by what. One before it is enough.
    word = 19_210
    for loud_from, ring in ((19_200, None), (18_720, word / RATE)):
        assert before_words({(at, at + 480, at, at + 480, 0.5 if at >= loud_from else 0) for at in range(0, 24_000, 480)}, word) == ring
    # A silent ring: it's heard with its words, 0.9 s late.
    out = tell(made(ten, level=0))
    has(out, rings=0)
    assert out[ALONE] == (10, 0), out
    # Its first 0.6 s are silent: heard after 0.7 s.
    assert tell(made(ten, silent=0.6))[ALONE] == (10, 0)
    # All of it silent: nobody can say that it was heard.
    has(tell(made(ten, silent=9)), rings=0, why=["its start isn't in the record"] * 10)
    # The first of its two lines is missing.
    has(tell(made(ten, split=1, lacks=(0, 1))), why=["its start isn't in the record"] * 10)
    # No end told by the voice: the loudspeaker played all of it, or nobody knows.
    has(tell(made(ten, ends="whole", split=0.9)), once=10)
    has(tell(made(ten, ends="lost")), once=0)
    out = tell(made(ten, lacks=(0.3, 0.5)))
    has(out, rings=0)
    assert out[ALONE] == (10, 10), out
    # The ring's start lost, or all of it: when it began isn't known, so it's neither late nor in time.
    out = tell(made(ten, lacks=(0, 0.8)))
    has(out, rings=0, why=["its start isn't in the record"] * 10)
    assert out[ALONE] == (0, 0), out
    has(tell(made([(10, 10.1)], twice=True)), once=0)
    has(tell(made([(10, 10.1), (30, 30.1)], told_after=0.8)), rings=2, once=2)
    # Heard two seconds before its time: the record is wrong there, or the script.
    has(tell(made([(10 * n, 10 * n - 2) for n in range(1, 11)])), why=["heard before it could be"] * 10)
    # A long sound of another's over all of it isn't its own; and what isn't named isn't guessed.
    out = tell(made(ten[:1], others=[(5, 60)]))
    assert out[ITS_OWN] == (0, None) and out["why"] == ["heard before it could be"], out
    unnamed = [row for row in made(ten) if row[1] != "mind/decision" or row[2]["cause_id"] == "due-abababab-1-1-0"]
    out = tell(unnamed)
    has(out, why=[None] + ["its sound isn't named here"] * 9)
    assert out[ALONE] == (1, 1), out
    # Two in one line: told by both names, or the record knows of one alone.
    both = made([(10, 10.1), (10.05, 10.1)], one_line=True)
    has(tell(both), shared=2, why=[None, None])
    has(tell([row for row in both if not re.match("due-abababab-2-", str(row[2].get("id")) + str(row[2].get("cause_id")))
              and not str(row[2].get("cause_id")).startswith("due-abababab-2-")]), shared=0, once=1, why=[None, "no telling of its own"])
    # Ten at 0.3 s and two at 0.301: missed. Where the record lacks when the two fell due, or that they did, nothing is held.
    late = made([(10 * n, 10 * n + (0.301 if n > 10 else 0.3)) for n in range(1, 13)])
    two = lambda row: row[1] == "schedule/due" and row[2]["oldest"]["id"] > 10
    timeless = lambda row: (*row[:2], {**row[2], "oldest": {key: value for key, value in row[2]["oldest"].items() if key != "late_by_ms"}})
    for records, expect, want, row in ((late, None, 0, "| alone | 12 | 0 | 10 | 0.30 | 0.30 | missed |"), ([row for row in late if not two(row)], None, 2, "| alone | 10 | 0 | 10 | 0.30 | 0.30 | not shown, too many not timed |"),
                                       ([timeless(row) if two(row) else row for row in late], None, 2, "| alone | 10 | 0 | 10 | 0.30 | 0.30 | not shown, too many not timed |"),
                                       (made(ten), 10, 0, "| alone | 10 | 0 | 10 | 0.10 | 0.10 | held |"), (made(ten), 11, 0, "| alone | 10 | 0 | 10 | 0.10 | 0.10 | not shown, not all are there |")):
        with contextlib.redirect_stdout(io.StringIO()) as printed:
            out = tell(records, expect)
        assert out[UNKNOWN][0] == 0 and out["why"].count(UNKNOWN) == want and row in printed.getvalue(), (row, printed.getvalue())
    # The last 0.8 s of the first one's sound are lost, and the next fell due in them: it isn't one alone.
    pair = made([(130, 130.1), (131.5, 132.2)])
    assert tell(pair)[BEHIND] == (1, 1)
    out = tell([row for row in pair if not (row[1] == "speaker/played" and row[2]["of"] == "d-1-0" and row[2]["start_us"] >= 131_099_000)])
    has(out, why=[None, "the end of the one before it isn't in the record"])
    assert out[ALONE] == (1, 1), out
    # The next was due 0.1 s before what is lost: how long after the first one's end it came nobody can tell.
    pair = made([(130, 130.1), (131.0, 132.2)])
    out = tell([row for row in pair if not (row[1] == "speaker/played" and row[2]["of"] == "d-1-0" and row[2]["start_us"] >= 131_099_000)])
    has(out, why=[None, "the end of the one before it isn't in the record"])
    # Twelve pairs, each first one told in two lines, and in two of them the record lost the second of these whole: neither held nor missed, whether the next fell due before that line or within it.
    for gap in (1.1, 2.0):
        twelve = [one for n in range(1, 13) for one in ((100 * n, 100 * n + 0.1), (100 * n + gap, 100 * n + 3.0))]
        rows_of = made(twelve, split=1.2, ring=1.6)
        lost = [row for row in rows_of if not (row[1] == "speaker/played" and row[2]["of"] in ("d-1-0b", "d-3-0b"))]
        for its, right, bar in ((rows_of, (12, 12), "held"), (lost, (10, 10), "not shown, too many not timed")):
            # The voice tells where the words of each line end.
            its = sorted(its + [(round(at * 1000) + 1, "voice/saying", {"of": f"d-{n}-0b", "at": 0, "words": "tea", "from": 0, "to": round(1.4 * RATE)}) for n, (_, at) in enumerate(twelve, 1)], key=lambda row: row[0])
            with contextlib.redirect_stdout(io.StringIO()) as printed:
                out = tell(its, 24)
            assert out[BEHIND] == right and any(row.startswith(f"| {BEHIND} | 12 |") and f"| {bar} |" in row for row in printed.getvalue().splitlines()), (gap, bar, printed.getvalue())
            assert out["why"].count(NO_END) == 12 - right[0], out
    # A later notice says how late it was.
    assert tell(sorted([timeless(row) if two(row) else row for row in late] + [(row[0] + 500, row[1], {**row[2], "stamp": {"at_us": row[2]["stamp"]["at_us"] + 500_000}, "oldest": {**row[2]["oldest"], "late_by_ms": 550}}) for row in late if two(row)],
                       key=lambda row: row[0]))[ALONE] == (12, 10)
    for broken, why in ((made([(10, 10.1)], clock_us=21_603_900_000), "apart"), ([row for row in made([(10, 10.1)]) if row[1] != "speaker/played"], "speaker/played")):
        try:
            tell(broken)
        except SystemExit as end:
            assert why in str(end), end
        else:
            raise AssertionError(why)
    print("ok")


def main(argv):
    if argv == ["--test"]:
        return test()
    expect = None
    if argv[:1] == ["--expect"]:
        expect, argv = int(argv[1]), argv[2:]
    if not argv:
        sys.exit(__doc__)
    files = [os.path.join(one, name) for one in argv if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name and not name.startswith("day.")] + [one for one in argv if os.path.isfile(one)]
    # What lies in two files of one recording counts once.
    found = sorted({(at, topic, json.dumps(body, sort_keys=True)) for file in files for at, topic, body in rows(file)})
    tell([(at, topic, json.loads(body)) for at, topic, body in found], expect)


if __name__ == "__main__":
    main(sys.argv[1:])
