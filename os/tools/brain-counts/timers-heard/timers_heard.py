#!/usr/bin/env python3
"""Row 8 on a real lamp: how long after its time is a timer heard? By the loudspeaker, not by what the lamp meant to do. No model is asked, nothing is written.

    python3 -B timers_heard.py FILE_OR_FOLDER...
    python3 -B timers_heard.py --test

FILE is a recording, {at, t, b} a line, packed or not. It needs `schedule/due`, `mind/decision`, `act/progress`, `speaker/played` and `voice/saying`; `hearing/turn` if it is there. It prints numbers and seconds: no word, no
name of a timer, no time of day.

- **Due:** `schedule/due` says how late something is, stamped on the lamp's clock. That is the moment it was set for, whenever it was offered.
- **Heard:** the first sample of its telling at the loudspeaker (`speaker/played`), the ring's if it rings.
- **Whose sound it is** stands in the record: `mind/decision` names, by the telling's id, the lines that carry its words, and the loudspeaker plays them under the same names. Nothing is guessed from
  what lay near it. A telling whose sound isn't found that way is shown as "its sound isn't named here", and counts neither as in time nor as late.
- **The ring:** what sounds of a telling before its first word (`voice/saying` says at which sample that begins). It says that something sounded there, not what.
- **Behind another:** another timer was being told as this one fell due. Then it is held against the end of that telling. **While it spoke** and **while they spoke** are shown apart and have no bar:
  there it waits on purpose.

**Bars, written before any run:** alone, 9 of 10 heard within 0.3 s of their time · behind another, 9 of 10 within 0.5 s of its end · all with a ring before the words · every one told once. A kind with fewer than 10 is
shown, and neither held nor missed."""
import collections
import gzip
import json
import os
import re
import statistics
import sys

TOPICS = ("schedule/due", "act/progress", "speaker/played", "voice/saying", "mind/decision", "hearing/turn")
NEEDED = TOPICS[:5]
DUE = re.compile(r"^due-([0-9a-f]+)-(\d+)-(\d+)-\d+$")
RATE = 24_000
ALONE, BEHIND, ITS_OWN, THEIRS = "alone", "behind another", "while it spoke", "while they spoke"
BARS_US = {ALONE: 300_000, BEHIND: 500_000}
RIGHT, ENOUGH = 0.9, 10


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


def tellings(found):
    """[{when it was due, its first sound and last, where its words begin, how often told}], by when it was due."""
    due, of, words, speech, turns, says = {}, {}, {}, collections.defaultdict(dict), [], {}
    for _, topic, b in found:
        if topic == "schedule/due":
            one, stamp = b.get("oldest") or {}, (b.get("stamp") or {}).get("at_us")
            if stamp and one.get("late_by_ms") is not None:
                due.setdefault((str(b.get("store_id"))[:8], str(one["id"]), str(one["delivery"])), stamp - one["late_by_ms"] * 1000)
        elif topic == "speaker/played" and b.get("of") and b["to"] > b["from"]:
            pieces = of.setdefault(b["of"], [b["start_us"], b["end_us"]])
            pieces[0], pieces[1] = min(pieces[0], b["start_us"]), max(pieces[1], b["end_us"])
        elif topic == "voice/saying" and (b.get("words") or "").strip():
            words[b["of"]] = min(words.get(b["of"], b["from"]), b["from"])
        elif topic == "act/progress" and b.get("kind") == "speech" and b.get("at_us"):
            speech[b["id"]].setdefault(b.get("status"), (b["at_us"], b.get("heard")))
        elif topic == "mind/decision" and DUE.match(str(b.get("cause_id"))) and b.get("says"):
            says[b["cause_id"]] = b["says"]
        elif topic == "hearing/turn":
            turns.append((b.get("since_us") or 0, b.get("state")))
    turns.sort()
    begun = collections.defaultdict(list)
    for name, went in speech.items():
        its = DUE.match(name)
        if its and "started" in went:
            sounds = [sound for sound in [name, *says.get(name, [])] if sound in of]
            begun[its.groups()].append((went["started"][0], min(sounds, key=lambda sound: of[sound][0], default=None), went))
    out = []
    for key, at in due.items():
        told = sorted(begun.get(key, []), key=lambda one: one[0])
        whole = [one for one in told if "done" in one[2]]
        out.append({"due": at, "of": told[0][1] if told else None, "told": len(whole), "begun": len(told), "ends": [how for one in told for how in one[2] if how != "started"]})
    out.sort(key=lambda one: one["due"])
    mine = {one["of"] for one in out if one["of"]}
    for one in out:
        first = of.get(one["of"])
        one["heard"], one["over"] = first or (None, None)
        one["ring"] = words[one["of"]] / RATE if one["of"] in words else None
        over = lambda those: max((lasts[1] for sound, lasts in of.items() if sound in those and sound != one["of"] and lasts[0] <= one["due"] < lasts[1]), default=None)
        state = next((how for since, how in reversed(turns) if since <= one["due"]), None)
        behind, spoke = over(mine), over(set(of) - mine)
        one["kind"] = BEHIND if behind else ITS_OWN if spoke else THEIRS if state in ("speaking", "paused") else ALONE
        one["from"] = behind or spoke or one["due"]
    return out


def tell(found):
    lacks = [topic for topic in NEEDED if not any(t == topic for _, t, _ in found)]
    if lacks:
        sys.exit(f"nothing is shown: the recording has no {', '.join(lacks)}")
    same, apart = one_clock(found)
    if not same:
        sys.exit(f"nothing is shown: what is due and what is heard are stamped {apart:.1f} s apart")
    all_of_it = tellings(found)
    print("| | how | heard after its time, s | after what it waited for, s | sound before the first word, s | told whole |\n|---:|---|---:|---:|---:|---:|")
    number = lambda n: "" if n is None else f"{n:.2f}"
    for n, one in enumerate(all_of_it, 1):
        late = one["heard"] and (one["heard"] - one["due"]) / 1e6
        after = one["heard"] and one["from"] != one["due"] and (one["heard"] - one["from"]) / 1e6
        print(f"| {n} | {one['kind']} | {number(late)} | {number(after or None)} | {number(one['ring'])} | {one['told']}{'' if one['told'] == 1 else ' (' + (', '.join(one['ends']) or 'no telling of its own') + ')'}{'' if one['heard'] else ", its sound isn't named here"} |")
    out = {}
    print("\n| | timers | in time | the middle, s | the longest, s | the bar |\n|---|---:|---:|---:|---:|---|")
    said = lambda right, n: f"not shown, fewer than {ENOUGH}" if n < ENOUGH else "held" if right >= RIGHT * n else "missed"
    for kind in (ALONE, BEHIND, ITS_OWN, THEIRS):
        its = [one for one in all_of_it if one["kind"] == kind and (one["heard"] or not one["begun"])]
        waits = [(one["heard"] - one["from"]) / 1e6 for one in its if one["heard"]]
        right = sum(wait * 1e6 <= BARS_US[kind] for wait in waits) if kind in BARS_US else None
        out[kind] = (len(its), right)
        if its:
            print(f"| {kind} | {len(its)} | {'' if right is None else right} | {number(statistics.median(waits) if waits else None)} | {number(max(waits, default=None))} | {'none' if right is None else said(right, len(its))} |")
    rings, n = sum((one["ring"] or 0) > 0 for one in all_of_it), len(all_of_it)
    once = sum(one["told"] == 1 for one in all_of_it)
    whole = lambda right: f"not shown, fewer than {ENOUGH}" if n < ENOUGH else "held" if right == n else "missed"
    print(f"\n| all {n} | | the bar |\n|---|---:|---|\n| something sounds before the words | {rings} | {whole(rings)} |\n| told whole, once | {once} | {whole(once)} |")
    return {**out, "rings": rings, "once": once}


def test():
    def made(dues, others=(), clock_us=0, ring=0.8, twice=False, told_after=0, named=True):
        """dues: [(due s, heard s)]. Each is told for the ring and one second of words."""
        found = []
        add = lambda s, topic, body: found.append((int(s * 1000), topic, body))
        for n, (due, heard) in enumerate(dues, 1):
            add(due + 0.05, "schedule/due", {"store_id": "ab" * 16, "stamp": {"at_us": int((due + 0.05) * 1e6)}, "pending": 1, "oldest": {"id": n, "delivery": 1, "late_by_ms": 50}})
            for again in range(1 + twice):
                begins, name, of = heard + 5 * again, f"due-abababab-{n}-1-{again}", f"d-{n}-{again}"
                add(begins, "act/progress", {"id": name, "kind": "speech", "status": "started", "at_us": int((begins + told_after) * 1e6)})
                if named:
                    add(begins, "mind/decision", {"id": of[:-1], "cause": "moment", "cause_id": name, "said": True, "says": [of]})
                add(begins, "voice/saying", {"of": of, "at": 0, "words": "tea", "from": int(ring * RATE)})
                add(begins + 0.1, "speaker/played", {"of": of, "from": 0, "to": 2400, "start_us": int(begins * 1e6) + clock_us, "end_us": int((begins + 0.1) * 1e6) + clock_us})
                add(begins + ring + 1, "speaker/played", {"of": of, "from": 2400, "to": int((ring + 1) * RATE), "start_us": int((begins + 0.1) * 1e6) + clock_us, "end_us": int((begins + ring + 1) * 1e6) + clock_us})
                add(begins + ring + 1, "act/progress", {"id": name, "kind": "speech", "status": "done", "at_us": int((begins + ring + 1) * 1e6)})
        for begins, ends in others:
            add(ends, "speaker/played", {"of": f"s-{begins}", "from": 0, "to": 9, "start_us": int(begins * 1e6), "end_us": int(ends * 1e6)})
        return sorted(found, key=lambda row: row[0])

    out = tell(made([(10 * n, 10 * n + 0.2) for n in range(1, 11)]))
    assert out == {ALONE: (10, 10), BEHIND: (0, 0), ITS_OWN: (0, None), THEIRS: (0, None), "rings": 10, "once": 10}, out
    # Two late of ten: the bar is missed. The bar is 0.3 s, and 0.31 is late.
    out = tell(made([(10 * n, 10 * n + (0.31 if n < 3 else 0.3)) for n in range(1, 11)]))
    assert out[ALONE] == (10, 8), out
    # The second falls due while the first is told, which ends at 12.0: held against that end, and not against its own time.
    out = tell(made([(10, 10.2), (11, 12.4), (30, 30.1), (31, 32.5)]))
    assert out[ALONE] == (2, 2) and out[BEHIND] == (2, 1), out
    # An answer that sounds as it falls due is no timer, and has no bar.
    assert tell(made([(10, 12.1)], others=[(9, 12)]))[ITS_OWN] == (1, None)
    # Somebody speaks as it falls due.
    assert tell(sorted(made([(10, 13)]) + [(9000, "hearing/turn", {"state": "speaking", "since_us": 9_000_000})], key=lambda row: row[0]))[THEIRS] == (1, None)
    assert tell(made([(10, 10.1)], ring=0))["rings"] == 0
    assert tell(made([(10, 10.1)], twice=True))["once"] == 0
    # Told as begun only with its first word: it was heard from the ring on, also right behind another.
    assert tell(made([(10, 10.2), (11, 12.4)], told_after=0.8)) == {ALONE: (1, 1), BEHIND: (1, 1), ITS_OWN: (0, None), THEIRS: (0, None), "rings": 2, "once": 2}
    # A long sound of another's that lies over all of it isn't its own.
    over = made([(30, 30.1)]) + [(20_000, "speaker/played", {"of": "s-1", "from": 0, "to": 9, "start_us": 5_000_000, "end_us": 60_000_000})]
    assert tell(sorted(over, key=lambda row: row[0]))[ITS_OWN] == (1, None)
    # Told, and its sound isn't named: neither in time nor late.
    lost = made([(10, 10.1)]) + [row for row in made([(10, 10.1), (30, 30.1)], named=False) if row[1] != "schedule/due" and row[2].get("of", row[2].get("id", "")).find("-2-") > 0]
    lost += [row for row in made([(10, 10.1), (30, 30.1)]) if row[1] == "schedule/due" and row[2]["oldest"]["id"] == 2]
    assert tell(sorted(lost, key=lambda row: row[0]))[ALONE] == (1, 1)
    silent = [row for row in made([(10 * n, 10 * n + 0.1) for n in range(1, 3)]) if row[1] != "act/progress" or "-2-1-" not in row[2]["id"]]
    assert tell(silent)[ALONE] == (2, 1)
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
    if not argv:
        sys.exit(__doc__)
    files = [os.path.join(one, name) for one in argv if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name and not name.startswith("day.")] + [one for one in argv if os.path.isfile(one)]
    # What lies in two files of one recording counts once.
    found = sorted({(at, topic, json.dumps(body, sort_keys=True)) for file in files for at, topic, body in rows(file)})
    tell([(at, topic, json.loads(body)) for at, topic, body in found])


if __name__ == "__main__":
    main(sys.argv[1:])
