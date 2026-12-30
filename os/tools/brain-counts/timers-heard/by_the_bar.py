#!/usr/bin/env python3
"""`pai-schedule`'s row by the PM's bar of 30 Dec, 9:51 (#13196, 8207877005), over the lists of this folder. No model is asked, nothing is written.

    python3 -B by_the_bar.py FOLDER...     folders with `cases.jsonl` and `bus.jsonl`, packed or not
    python3 -B by_the_bar.py --test

**The bar.** What sounds at a timer's time, and when its first sound has to be there:
- nothing: within 0.3 s of its time;
- a sentence of the lamp's: within 0.3 s of that sentence's end, or of the end of another timer's telling, taken whole;
- a person: within 1.5 s of their last word, not of when the lamp takes the line as over.
An answer that doesn't sound yet, or the next sentence of a long one, is no reason to wait. Both are printed: *by the clock*, 0.3 s and nothing else, and *by the bar*, which the score goes by.

- *Due and heard* are `timers_heard.py`'s: the time it was set for, on the lamp's clock, and the first sample at the loudspeaker that isn't silent.
- *A sentence of the lamp's* ends where `voice/saying` has the next one begin. Many records lack that: then a line whose words (`voice/line`) are one sentence is one, and in a line of several a silence of 0.3 s parts them.
  **That can take two sentences for one, and so be too mild: a case that is right only by it stands in a column of its own, to be looked at.**
- *A person's last word* is `hearing/line`'s, final: `start_us` and `sound.for_ms`. Somebody was speaking and their line has no `sound`: not known. A typed line is nobody speaking, and so is the lamp's own voice
  heard by itself, a radio, or no person at all: a line whose last settled `call/verdict` says so (`said_to`: `own`, `radio`, `nobody`). Somebody still speaking as it sounds is no excuse either; the bar has no word for that, so look at it by eye.
- *Kept* is `board.py`'s, for the cases of its lists: set once as asked for, due once, there again the day after, begun anew in between. Whatever it finds wrong is wrong here.
- Only what our own lines asked for is followed. What the lamp set by itself is in no kind (`board.py` shows it).
- Which words it was told in isn't judged here: whose sound it is goes by the timer's number. `board.py` prints them.
- **An answer that tells it by itself** ("yes, it's ready, right now") is on time by its own first sound, says the bar. This can't see that: look at a wrong one by eye.
- **An occasion is a case:** all of one kind in it has to be right. A kind wants ten (the PM, 8202193815). The kinds: in a pair the first is *seconds* and what follows *two at once*; `clock-`, `daily-` and `again-` as their list says.
- One that was set and of which nothing is told at all is wrong, also where the record may have lost it: look at the lamp's own copy then (`daily-09`, 30 Dec).
- *Not known* is neither right nor wrong: the record lacks the start of its sound, or its time. With one not known there is no share for that kind, unless so many are wrong that it can't change it.
A cancelled timer has nothing to be heard: `gone10` has its own count. It prints numbers and case names, no word anybody said."""
import collections
import gzip
import json
import pathlib
import re
import statistics
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import board
import timers_heard

SOON_S, PERSON_S, GAP_US, ENOUGH = 0.3, 1.5, 300_000, 10
TOPICS = (*timers_heard.TOPICS, "voice/line", "hearing/line", "call/verdict")
NOBODY = ("own", "nobody", "radio")      # Contract 0.425: the lamp heard its own voice, no person spoke, a radio.
ENDS = re.compile(r"[.!?…]+[\"'”’)]*(?=\s|$)")
SECONDS, TWO, ANEW = "seconds", "two at once", "after a restart"
LISTS = {row["id"]: row for row in board.LIST}


def lines(folder, name):
    path = pathlib.Path(folder) / name
    with (open(path, errors="replace") if path.exists() else gzip.open(f"{path}.gz", "rt", errors="replace")) as rows:
        yield from rows


def bus(folder):
    marks = [f'"{topic}"' for topic in TOPICS]
    for text in lines(folder, "bus.jsonl"):
        if any(mark in text[:300] or mark in text[-300:] for mark in marks):
            try:
                row = json.loads(text)
            except ValueError:
                continue
            if row.get("t") in TOPICS and isinstance(row.get("b"), dict) and row.get("at"):
                yield int(row["at"]), row["t"], row["b"]


def sentences(pieces, said, words, whole):
    """[start, end, sure] of each sentence of one line of the lamp's. `said`: {at: (from, words)} of `voice/saying`; `words`: the whole line's, or None; `whole`: it is a timer's telling."""
    pieces = sorted(pieces)
    if whole or words and len(ENDS.findall(words.strip())) <= 1:
        return [[min(piece[2] for piece in pieces), max(piece[3] for piece in pieces), True]]
    begins, sure = [0], {}
    for (_, (_, before)), (_, (start, _)) in zip(sorted(said.items()), sorted(said.items())[1:]):
        if ENDS.findall(before.strip()) and ENDS.sub("", before.strip()[-3:]) != before.strip()[-3:]:
            begins.append(start)
    for start, text in said.values():
        its = sum(begin <= start for begin in begins)
        sure[its] = sure.get(its, True) and len(ENDS.findall(text.strip())) <= 1
    out = []
    for first, _, start, end in pieces:
        its = sum(begin <= first for begin in begins)
        known = sure.get(its, False)
        if out and out[-1][3] == its and (known or start <= out[-1][1] + GAP_US):
            out[-1][1] = max(out[-1][1], end)
        else:
            out.append([start, end, known, its])
    return [one[:3] for one in out]


def spoken(found):
    """What sounded: [start, end, how soon behind it, sure], the lamp's sentences and people's lines until their last word; the lines of people whose last word isn't known, [start, end]; how far the record's clock is ahead."""
    ahead = statistics.median([at * 1000 - b["end_us"] for at, t, b in found if t == "speaker/played" and b.get("end_us")] or [0])
    played, said, words, tellings = collections.defaultdict(list), collections.defaultdict(dict), {}, set()
    begun, over, last, nobody, own = {}, {}, {}, set(), {}
    for at, t, b in found:
        if t == "speaker/played" and b.get("end_us") and b["to"] > b["from"]:
            played[b["of"]].append((b["from"], b["to"], b["start_us"], b["end_us"]))
        elif t == "voice/saying" and (b.get("words") or "").strip():
            said[b["of"]][b.get("at") or 0] = (b["from"], b["words"])     # The newest holds.
        elif t == "voice/line" and b.get("ask") and b.get("text"):
            words[b["ask"]] = b["text"]
        elif t == "mind/decision" and timers_heard.DUE.match(str(b.get("cause_id"))):
            tellings |= set(b.get("says") or [])
        elif t == "hearing/turn" and b.get("state") == "speaking" and b.get("since_us"):
            begun[b["line"]] = min(begun.get(b["line"], b["since_us"]), b["since_us"])
        elif t == "hearing/turn" and b.get("state") == "ended":
            over.setdefault(b["line"], at * 1000 - ahead)
        elif t == "hearing/line" and b.get("final"):
            if (b.get("sound") or {}).get("for_ms") is not None:
                start, end = b["start_us"], b["start_us"] + b["sound"]["for_ms"] * 1000
                have = last.get(b["line"], (start, end))
                last[b["line"]] = (min(have[0], start), max(have[1], end))
            elif (b.get("called") or {}).get("why") == "typed":
                nobody.add(b["line"])
            else:
                last.setdefault(b["line"], None)
        elif t == "call/verdict" and b.get("settled"):
            own[b.get("line")] = b.get("said_to") in NOBODY      # The last holds.
    nobody |= {line for line, its in own.items() if its}
    lamp = [[start, end, SOON_S, sure] for of, pieces in played.items() for start, end, sure in sentences(pieces, said[of], words.get(of), of in tellings)]
    people = [[*one, PERSON_S, True] for line, one in last.items() if one and line not in nobody]
    # No last word: a line without `sound`, or one that never comes to an end in the record. What ended with no line had no words.
    unknown = [[start, over.get(line, float("inf"))] for line, start in begun.items() if line not in nobody and (last[line] is None if line in last else line not in over)]
    return lamp + people, unknown, ahead


def waited(due, heard, spoke, unknown=()):
    """(how, seconds from its time until it was heard, from the end of what was being said then or None, whether that end is sure)."""
    late = (heard - due) / 1e6
    ends = [((heard - end) / 1e6, soon, sure) for start, end, soon, sure in spoke if start <= due < end <= heard + 50_000]
    held = min(ends, key=lambda one: one[0]) if ends else (None, 0, True)
    if late <= SOON_S:
        return board.RIGHT, late, held[0], True
    good = [one for one in ends if one[0] <= one[1]]
    if good:
        best = max(good, key=lambda one: one[2])
        return board.RIGHT, late, best[0], best[2]
    return board.UNKNOWN if any(start <= due < end for start, end in unknown) else board.WRONG, late, held[0], True


def asked(row, case, told):
    """[(kind, the timers of that thing)]: by its word in the list, set since the case's first line; in a pair the first two that fell due. What nobody asked for is in none."""
    if row is None:
        return [(kind, told[n:n + 1]) for n, kind in enumerate((SECONDS, TWO))]
    lists = [(one["at"], one["b"].get("items") or []) for one in case.get("events") or [] if one["t"] == "schedule/next" and isinstance(one.get("b"), dict)]
    first = min([line["from"] for line in case.get("said") or []], default=case["a"])
    old = {item["id"] for at, items in lists if at <= first for item in items}
    ids = lambda word: {str(item["id"]) for _, items in lists for item in items if item["id"] not in old and board.has(word, item.get("text"))}
    return [(thing["kind"], [one for one in told if one["key"][1] in ids(thing["word"])]) for thing in row["things"]]


def judge(folder):
    """{(kind, case): (how, [(late by the clock, behind what was being said, whether its end is sure)])} of one folder."""
    found = list(bus(folder))
    cases = [json.loads(text) for text in lines(folder, "cases.jsonl") if text.strip()]
    spoke, unknown, ahead = spoken(found)
    told = timers_heard.tellings([row for row in found if row[1] in timers_heard.TOPICS])
    out = {}
    for case in cases:
        row = LISTS.get(case["id"])
        if row is None and not case["id"].startswith("pair-"):
            continue
        inside = [one for one in told if case["a"] * 1000 <= one["due"] + ahead <= case["z"] * 1000]
        # `board.py` ends at the first thing amiss, and what was said first is this bar's own to look at: so it is given each thing's word as told, and goes on to the day after.
        word = " ".join(thing["word"] for thing in row["things"]) if row else ""
        events = [one for one in case.get("events") or [] if one["t"] != "voice/line"]
        events += [{"at": one["at"], "t": "voice/line", "b": {"by": "lamp", "text": word}} for one in events if one["t"] == "schedule/due"]
        kept = board.judge(row, {**case, "events": events})[0] if row else [(SECONDS, board.RIGHT, ""), (TWO, board.RIGHT, "")]
        every = list(zip(asked(row, case, inside), kept))
        for kind in {kind for (kind, _), _ in every}:
            hows, times = [], []
            for (of, its), (_, how, _) in every:
                if of != kind:
                    continue
                hows += [how] if its else [board.WRONG]
                if len(its) != 1:
                    continue
                one = its[0]
                if one["why"] or not one["heard"]:
                    hows.append(board.UNKNOWN if one["heard"] or one["told"] else board.WRONG)
                    continue
                said, *time = waited(one["due"], one["heard"], spoke, unknown)
                times.append(time)
                hows.append(said)
            out[kind, case["id"]] = (board.WRONG if board.WRONG in hows else board.UNKNOWN if board.UNKNOWN in hows else board.RIGHT, times)
    return out


def tell(*folders):
    every = collections.defaultdict(dict)
    for folder in folders:
        for (kind, case), said in judge(folder).items():
            every[kind].setdefault(case, said)      # The first play counts.
    print("| kind | by the clock | by the bar | wrong | not known | right only by a silence, look at them | its share |\n|---|---:|---:|---|---|---|---:|")
    words = {}
    for kind, cases in sorted(every.items()):
        right = [case for case, (how, _) in cases.items() if how == board.RIGHT]
        wrong, unknown = ([case for case, (how, _) in cases.items() if how == want] for want in (board.WRONG, board.UNKNOWN))
        clock = sum(how == board.RIGHT and all(late <= SOON_S for late, *_ in times) for how, times in cases.values())
        unsure = [case for case in right if not all(sure for *_, sure in cases[case][1])]
        few = len(cases) < ENOUGH
        share = "none, fewer than ten" if few else "none, one isn't known" if unknown and len(wrong) <= 0.1 * len(cases) else f"{len(right) / len(cases):.2f}"
        show = lambda which: ", ".join(f"{case} ({', '.join(f'{late:.2f}' + ('' if after is None else f' s, {after:.2f} behind a sentence') for late, after, _ in cases[case][1]) or 'not timed'})" for case in sorted(which)) or "–"
        print(f"| {kind} | {clock} of {len(cases)} | {len(right)} of {len(cases)} | {show(wrong)} | {show(unknown)} | {show(unsure)} | {share} |")
        words[kind] = (clock, len(right), len(cases), share)
    return words


def test():
    s = 1_000_000
    R, W, U = board.RIGHT, board.WRONG, board.UNKNOWN
    lamp, person = lambda a, b, sure=True: [a * s, b * s, SOON_S, sure], lambda a, b: [a * s, b * s, PERSON_S, True]
    # On time; late; behind the lamp's sentence, and a person's last word; what ended before its time, went on behind it or began after it is no excuse.
    for heard, spoke, want in [(10.2, [], (R, .2, None)), (12, [], (W, 2, None)), (12, [lamp(9, 11.8)], (R, 2, .2)), (12, [lamp(9, 11.6)], (W, 2, .4)), (12, [person(9, 10.6)], (R, 2, 1.4)), (12, [person(9, 10.1)], (W, 2, 1.9)),
                               (12, [lamp(9, 11), person(9, 11.9)], (R, 2, .1)), (12, [lamp(8, 9.9)], (W, 2, None)), (12, [lamp(9, 13)], (W, 2, None)), (12, [lamp(10.5, 11.9)], (W, 2, None)), (14, [lamp(9, 11)], (W, 4, 3))]:
        got = waited(10 * s, heard * s, spoke)
        assert (got[0], *[None if one is None else round(one, 3) for one in got[1:3]]) == want, (heard, spoke, got)
    # Right by a sentence whose end is a silence alone is shown; somebody spoke and their last word isn't in the record.
    assert waited(10 * s, 12 * s, [lamp(9, 11.8, False)])[3] is False and waited(10 * s, 12 * s, [], [[9 * s, 11 * s]])[0] == U and waited(10 * s, 12 * s, [], [[9 * s, 9.5 * s]])[0] == W
    # Three sentences of 3 s with 0.2 s between them: parted by `voice/saying`, else by a silence alone, and then not sure; one sentence with pauses is one; a telling is whole.
    three = [(k * 24_000, k * 24_000 + 24_000, us, us + s) for k in range(9) for us in [round((k + .2 * (k // 3)) * s)]]
    said = {0: (0, "One, two."), 10: (72_000, "Three!"), 20: (144_000, "Is it four?")}
    assert [round(one[1] / s, 1) for one in sentences(three, said, "One, two. Three! Is it four?", False)] == [3, 6.2, 9.4] and all(one[2] for one in sentences(three, said, None, False))
    assert sentences(three, {}, "One, two. Three! Is it four?", False) == [[0, round(9.4 * s), False]] == sentences(three, {}, None, False)
    apart = [(a, b, start + 400_000 * (a >= 72_000), end + 400_000 * (a >= 72_000)) for a, b, start, end in three]
    assert len(sentences(apart, {}, "One. Two.", False)) == 2 and sentences(apart, {}, "One, two, three.", False) == sentences(apart, {}, "One. Two.", True) == [[0, round(9.8 * s), True]]
    assert not sentences(three, {0: (0, "One. Two. Three.")}, None, False)[0][2]
    # A person's last word, not when the line was taken as over; a typed line is nobody's.
    line = lambda **more: [(9_000, "hearing/turn", {"state": "speaking", "line": "l", "since_us": 9 * s}), (11_900, "hearing/turn", {"state": "ended", "line": "l"}), (12_000, "hearing/line", {"line": "l", "final": True, "start_us": 9 * s, **more})]
    assert spoken(line(sound={"for_ms": 1100}))[:2] == ([[9 * s, 10_100_000, PERSON_S, True]], [])
    assert spoken(line())[:2] == ([], [[9 * s, 11_900_000]]) and spoken(line(called={"why": "typed"}))[:2] == ([], [])
    assert asked(None, {}, [1, 2, 3]) == [(SECONDS, [1]), (TWO, [2])] and asked(None, {}, [1]) == [(SECONDS, [1]), (TWO, [])]

    def made(folder, late=None, lost=(), silent=(), speaks=None, ids=10, packed=False, ahead=7_000):
        """The ten restarts, each thing in its case due as asked for and heard 0.2 s after, or `late` s; `speaks`: a sentence of the lamp's from 1 s before the time of `case`'s until then."""
        found, cases, number, wall = [], [], 100, 1_800_000_000_000
        add = lambda at, t, b: found.append({"at": round(at * 1000) + ahead, "t": t, "b": b})
        us = lambda at: round(at * s)
        for n in range(1, ids + 1):
            name, zero, events = f"again-{n}", 1000 * n, len(found)
            row, things = LISTS[name], []
            starts = [sum(pause for pause, _ in row["say"][:k + 1]) for k in range(len(row["say"]))]
            for thing in row["things"]:
                number += 1
                things.append((number, thing["word"], zero + starts[thing["line"]] + 1, zero + starts[thing["line"]] + 1 + thing["seconds"]))
            for sec in range(row["max"]):
                add(zero + sec, "schedule/next", {"more": 0, "items": [{"id": i, "text": word, "set_unix_ms": wall + round(at * 1000), "due_unix_ms": wall + round(due * 1000), "due_local": "2027-01-15T09:00:00"}
                                                                      for i, word, at, due in things if at <= zero + sec < due]})
            for i, word, _, due in things:
                add(due + .05, "schedule/due", {"store_id": "ab" * 16, "stamp": {"at_us": us(due + .05)}, "oldest": {"id": i, "delivery": 1, "late_by_ms": 50}})
                if name in lost:
                    continue
                heard = due + (late or {}).get(name, .2)
                call, line = f"due-abababab-{i}-1-0", f"d-{i}"
                add(heard, "act/progress", {"id": call, "kind": "speech", "status": "started", "at_us": us(heard)})
                add(heard, "mind/decision", {"id": line, "cause": "moment", "cause_id": call, "said": True, "says": [line]})
                add(heard, "voice/line", {"by": "lamp", "text": f"The {word}!"})
                add(heard, "voice/saying", {"of": line, "at": 0, "words": word, "from": 0, "to": 24_000})
                for k in range(0 if name not in silent else 10, 50):
                    add(heard + k / 50 + .02, "speaker/played", {"of": line, "from": k * 480, "to": k * 480 + 480, "start_us": us(heard + k / 50), "end_us": us(heard + k / 50 + .02), "level": .5})
                add(heard + 1, "act/progress", {"id": call, "kind": "speech", "status": "done", "at_us": us(heard + 1)})
                if speaks and name == speaks[0]:
                    for k in range(round((1 + speaks[1]) * 50)):
                        at = due - 1 + k / 50
                        add(at + .02, "speaker/played", {"of": "s-1", "from": k * 480, "to": k * 480 + 480, "start_us": us(at), "end_us": us(at + .02), "level": .5})
            its = sorted(found[events:], key=lambda one: one["at"]) + [{"at": round((zero + row["restart"]) * 1000) + ahead, "t": "restarted", "b": {}}]
            cases.append({"id": name, "a": zero * 1000 + ahead, "z": (zero + row["max"]) * 1000 + ahead, "said": [{"from": round((zero + at) * 1000) + ahead, "words": text} for at, (_, text) in zip(starts, row["say"])], "events": its})
        for file, rows in (("bus.jsonl", sorted(found, key=lambda one: one["at"])), ("cases.jsonl", cases)):
            text = "\n".join(map(json.dumps, rows)) + "\n"
            path = pathlib.Path(folder) / file
            gzip.open(f"{path}.gz", "wt").write(text) if packed else path.write_text(text)
        return folder
    for how, want in [({}, (10, 10, 10, "1.00")), ({"packed": True}, (10, 10, 10, "1.00")), ({"late": {"again-4": .6}}, (9, 9, 10, "0.90")), ({"lost": ("again-5",)}, (9, 9, 10, "0.90")),
                      # Late by the clock, and right behind the sentence that sounded; and one that was over long before.
                      ({"late": {"again-6": 2}, "speaks": ("again-6", 1.8)}, (9, 10, 10, "1.00")), ({"late": {"again-6": 2}, "speaks": ("again-6", .5)}, (9, 9, 10, "0.90")),
                      # The start of its sound isn't in the record; fewer than ten.
                      ({"silent": ("again-7",)}, (9, 9, 10, "none, one isn't known")), ({"ids": 9}, (9, 9, 9, "none, fewer than ten"))]:
        with tempfile.TemporaryDirectory() as folder:
            got = tell(made(folder, **how))
            assert got == {ANEW: want}, (how, got)
    # The lamp's own voice, heard by itself; the last settled verdict holds. A line that never ends.
    verdict = lambda to, settled=True: (12_100, "call/verdict", {"line": "l", "said_to": to, "settled": settled})
    heard = line(sound={"for_ms": 1100})
    assert all(spoken(heard + [verdict(to)])[:2] == ([], []) for to in ("own", "radio", "nobody")) and len(spoken(heard + [verdict("phone")])[0]) == 1 and len(spoken(heard + [verdict("own", False)])[0]) == len(spoken(heard + [verdict("own"), verdict("others")])[0]) == 1
    assert spoken(line()[:1])[:2] == ([], [[9 * s, float("inf")]]) and spoken(line()[:2])[:2] == ([], [])
    # A daily reminder heard in time, there again the day after or not, whatever else the lamp said first.
    day, thing = LISTS["daily-01"], LISTS["daily-01"]["things"][0]
    with tempfile.TemporaryDirectory() as folder:
        for there, other in ((True, False), (True, True), (False, False), (False, True)):
            typed = day["say"][0][1].replace("{clock}", "9:05 pm")
            hour, minute = board.asked_minute(typed).split(":")
            due_ms = 1_800_000_000_000 // 86_400_000 * 86_400_000 + (int(hour) * 60 + int(minute)) * 60_000
            item = {"id": 5, "text": thing["word"], "set_unix_ms": due_ms - 60_000, "due_unix_ms": due_ms, "due_local": f"2027-01-15T{hour}:{minute}:00"}
            again = {**item, "due_unix_ms": due_ms + 86_400_000}
            rows = [{"at": at, "t": t, "b": b} for at, t, b in [
                (11_000, "schedule/next", {"more": 0, "items": [item]}), (71_050, "schedule/due", {"store_id": "ab" * 16, "stamp": {"at_us": 71_050_000}, "oldest": {"id": 5, "delivery": 1, "late_by_ms": 50}}),
                *([(71_060, "voice/line", {"by": "lamp", "text": "Hm?", "ask": "s-9"})] if other else []),
                (71_200, "act/progress", {"id": "due-abababab-5-1-0", "kind": "speech", "status": "started", "at_us": 71_200_000}), (71_200, "mind/decision", {"id": "d-5", "cause_id": "due-abababab-5-1-0", "says": ["d-5"]}),
                (71_220, "speaker/played", {"of": "d-5", "from": 0, "to": 480, "start_us": 71_200_000, "end_us": 71_220_000, "level": .5}), (71_300, "voice/line", {"by": "lamp", "text": thing["word"], "ask": "d-5"}),
                (72_000, "act/progress", {"id": "due-abababab-5-1-0", "kind": "speech", "status": "done", "at_us": 72_000_000}), (73_000, "schedule/next", {"more": 0, "items": [again] if there else []}), (90_000, "hearing/turn", {})]]
            pathlib.Path(folder, "bus.jsonl").write_text("\n".join(map(json.dumps, rows)))
            pathlib.Path(folder, "cases.jsonl").write_text(json.dumps({"id": "daily-01", "a": 10_000, "z": 90_000, "said": [{"from": 10_000, "words": typed}], "events": rows}))
            assert judge(folder)["every day", "daily-01"][0] == (R if there else W), (there, other, judge(folder))
    print("\nok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else tell(*sys.argv[1:]) if len(sys.argv) > 1 else sys.exit(__doc__)
