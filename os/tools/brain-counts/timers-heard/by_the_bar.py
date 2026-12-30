#!/usr/bin/env python3
"""`pai-schedule`'s row by the PM's bar of 30 Dec (#13196, 8207556763 and 8207877005), over the lists of this folder. No model is asked, nothing is written.

    python3 -B by_the_bar.py FOLDER...     folders with `cases.jsonl` and `bus.jsonl`, packed or not
    python3 -B by_the_bar.py --test

**The bar:** a timer's first sound is there within 0.3 s of its time; or, where a sentence was being spoken at that time, by a person or by the lamp, within 0.3 s of that sentence's end. A person's sentence ends
as the lamp takes the line as over (`hearing/turn`, `ended`). An answer that doesn't sound yet, or the next sentence of a long one, is no reason to wait.
Both are printed: *by the clock*, and *by the bar*, which the score goes by.

- *Due and heard* are `timers_heard.py`'s: the time it was set for, on the lamp's clock, and the first sample at the loudspeaker that isn't silent.
- *A sentence of the lamp's* is what sounds without a gap of 0.3 s. It ended before the timer was heard, or it is no excuse.
- *Kept* is `board.py`'s, for the cases of its lists: set once as asked for, due once, there again the day after, begun anew in between. Whatever it finds wrong is wrong here.
- **An occasion is a case:** all of one kind in it has to be right. A kind wants ten (the PM, 8202193815). The kinds: in a pair the first is *seconds* and what follows *two at once*; `clock-`, `daily-` and `again-` as their list says.
- One that was set and of which nothing is told at all is wrong, also where the record may have lost it: look at the lamp's own copy then (`daily-09`, 30 Dec).
- *Not known* is neither right nor wrong: the record lacks the start of its sound, or its time. With one not known there is no share for that kind, unless so many are wrong that it can't change it.
- Only what our own lines asked for is followed. What the lamp set by itself is in no kind (`board.py` shows it).
- Which words it was told in isn't judged here: whose sound it is goes by the timer's number. `board.py` prints them.
A cancelled timer has nothing to be heard: `gone10` has its own count. It prints numbers and case names, no word anybody said."""
import collections
import gzip
import json
import pathlib
import statistics
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import board
import timers_heard

SOON_S, GAP_US, ENOUGH = 0.3, 300_000, 10
TOPICS = (*timers_heard.TOPICS, "schedule/next")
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


def spoken(found):
    """The sentences of the lamp's and of people's, [start, end], and how far the record's clock is ahead of the lamp's."""
    ahead = statistics.median([at * 1000 - b["end_us"] for at, t, b in found if t == "speaker/played" and b.get("end_us")] or [0])
    played, begun, over = collections.defaultdict(list), {}, {}
    for at, t, b in found:
        if t == "speaker/played" and b.get("end_us") and b["to"] > b["from"]:
            played[b["of"]].append((b["start_us"], b["end_us"]))
        elif t == "hearing/turn" and b.get("state") == "speaking" and b.get("since_us"):
            begun[b["line"]] = min(begun.get(b["line"], b["since_us"]), b["since_us"])
        elif t == "hearing/turn" and b.get("state") == "ended":
            over.setdefault(b["line"], at * 1000 - ahead)
    lamp = []
    for pieces in played.values():
        for start, end in sorted(pieces):
            if lamp and start <= lamp[-1][1] + GAP_US and lamp[-1][2] is pieces:
                lamp[-1][1] = max(lamp[-1][1], end)
            else:
                lamp.append([start, end, pieces])
    return [one[:2] for one in lamp], [[start, over[line]] for line, start in begun.items() if line in over], ahead


def waited(due, heard, lamp, people):
    """Seconds from its time until it was heard, and from the end of the sentence that was being spoken then: None where none was, or where it ended only after."""
    ends = [end for start, end in lamp + people if start <= due < end <= heard + 50_000]
    return (heard - due) / 1e6, (heard - max(ends)) / 1e6 if ends else None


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
    """{(kind, case): (how, [(late by the clock, by the sentence)])} of one folder."""
    found = list(bus(folder))
    cases = [json.loads(text) for text in lines(folder, "cases.jsonl") if text.strip()]
    lamp, people, ahead = spoken(found)
    told = timers_heard.tellings([row for row in found if row[1] in timers_heard.TOPICS])
    out = {}
    for case in cases:
        row = LISTS.get(case["id"])
        if row is None and not case["id"].startswith("pair-"):
            continue
        inside = [one for one in told if case["a"] * 1000 <= one["due"] + ahead <= case["z"] * 1000]
        kept = board.judge(row, case)[0] if row else [(SECONDS, board.RIGHT, ""), (TWO, board.RIGHT, "")]
        every = list(zip(asked(row, case, inside), kept))
        for kind in {kind for (kind, _), _ in every}:
            hows, times = [], []
            for (of, its), (_, how, why) in every:
                if of != kind:
                    continue
                # What its first line said, and how soon, is this bar's own to say.
                hows += [board.RIGHT if why.startswith("it said: ") else how] if its else [board.WRONG]
                if len(its) != 1:
                    continue
                one = its[0]
                if one["why"] or not one["heard"]:
                    hows.append(board.UNKNOWN if one["heard"] or one["told"] else board.WRONG)
                    continue
                late, after = waited(one["due"], one["heard"], lamp, people)
                times.append((late, after))
                hows.append(board.RIGHT if late <= SOON_S or after is not None and after <= SOON_S else board.WRONG)
            out[kind, case["id"]] = (board.WRONG if board.WRONG in hows else board.UNKNOWN if board.UNKNOWN in hows else board.RIGHT, times)
    return out


def tell(*folders):
    every = collections.defaultdict(dict)
    for folder in folders:
        for (kind, case), said in judge(folder).items():
            every[kind].setdefault(case, said)      # The first play counts.
    print("| kind | by the clock | by the bar | wrong | not known | its share |\n|---|---:|---:|---|---|---:|")
    words = {}
    for kind, cases in sorted(every.items()):
        right = [case for case, (how, _) in cases.items() if how == board.RIGHT]
        wrong, unknown = ([case for case, (how, _) in cases.items() if how == want] for want in (board.WRONG, board.UNKNOWN))
        clock = sum(how == board.RIGHT and all(late <= SOON_S for late, _ in times) for how, times in cases.values())
        few = len(cases) < ENOUGH
        share = "none, fewer than ten" if few else "none, one isn't known" if unknown and len(wrong) <= 0.1 * len(cases) else f"{len(right) / len(cases):.2f}"
        show = lambda which: ", ".join(f"{case} ({', '.join(f'{late:.2f}' + ('' if after is None else f' s, {after:.2f} behind a sentence') for late, after in cases[case][1]) or 'not timed'})" for case in sorted(which)) or "–"
        print(f"| {kind} | {clock} of {len(cases)} | {len(right)} of {len(cases)} | {show(wrong)} | {show(unknown)} | {share} |")
        words[kind] = (clock, len(right), len(cases), share)
    return words


def test():
    s = 1_000_000
    # On time; late; behind the lamp's sentence, and behind a person's; a sentence that ended before its time, or goes on behind it, is no excuse.
    for heard, lamp, people, want in [(10.2, [], [], (.2, None)), (12, [], [], (2, None)), (12, [[9, 11.8]], [], (2, .2)), (12, [], [[9, 11.9]], (2, .1)), (12, [[9, 11]], [[9, 11.9]], (2, .1)),
                                      (12, [[8, 9.9]], [], (2, None)), (12, [[9, 13]], [], (2, None)), (12, [[10.5, 11.9]], [], (2, None)), (14, [[9, 11]], [], (4, 3))]:
        got = waited(10 * s, heard * s, [[a * s, b * s] for a, b in lamp], [[a * s, b * s] for a, b in people])
        assert [None if one is None else round(one, 3) for one in got] == list(want), (heard, lamp, people, got)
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
    print("\nok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else tell(*sys.argv[1:]) if len(sys.argv) > 1 else sys.exit(__doc__)
