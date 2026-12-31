#!/usr/bin/env python3
"""One talk of an hour, played at the lamp from `an-hour.json`: was each line taken as it should be, answered rightly, and as quickly at the end as at the beginning?

    hour.py --test
    hour.py FOLDER                     night-run.py's folder: cases.jsonl(.gz) and bus.jsonl(.gz); no model
    hour.py FOLDER --read marks.json   the same with a person's word on each line that a person has to read: {"hour-01": true, ...}
    hour.py FOLDER --plan LIST.json    another list that has played, to try this reader on something real: does it find each line, its answer, its time and what was changed? No bar and no verdict

**Typed** (`an-hour-typed.json`, the same hour in writing): a typed line has no sound and is no part of what the ear had. It's found by its own words, behind the moment it was sent. The four cases in which two talk to each other aren't in it, as what is typed is always for the lamp: they stand as "not played", and their time is kept as a silence. The two stops are played and don't count, "a stop in writing": any typed line cuts the answer that is running, so its silence shows nothing (Reviewer 4 on #13270, 31 December: 5 of 6). The line behind each does count. 54 are left.

Topics it needs: hearing/line call/verdict voice/line voice/state light/state speaker/volume act/progress mind/decision. It prints the played lines, all made up, and the lamp's own words. Of what was heard beside them not a word.

By itself it can say: let go or taken; that one word of each group of `holds` is in the answer, in what was said to its end: one that stands only in an answer that was cut short is to be read, with that beside it; how a setting stands (`stands`). All else stands as "to read", with the line's `means` beside it, and what the lamp did: first what its answer to this very line asked for, by a call or by a mark in its words, then everything, its own small moves among it. Which of them a person wanted, a person reads. If the first is empty for the whole hour, the record lacks `mind/decision`, and that's no word against the lamp.
Wrong, whatever the words: not taken, or taken and no word and no act, or taken where it was said to each other.
Apart, in no number: the line wasn't heard at all; a stop wasn't heard as one, and then the line behind it as well, as that's the ear's and not the talk's; the timer rang into it; or a "back" came less than twenty minutes behind what it goes
back to, or what it goes back to was never played or never heard. That the lamp answered that badly, or let it go, is no excuse: it had heard it.

**Bars, set before it's played (Builder 4's, #13122 8187660042):** 54 of 60 right, and of the ten "back" nine; with fewer than eight of the ten fit to count that bar says nothing, and the hour as a whole isn't "held" (Rooms A and Builder 4, #13165 8202225800). With fewer than 60 that count: nine in ten. The last twenty cases aren't slower than the first twenty: from the end of their words to the
first sound of the reply to that line, the middle of each, at most 0.3 s more. Match `voice/line.answers` to the line and `voice/line.ask` to the
speech start on `act/progress`. Without that link the time is unknown, even if the lamp spoke. For that small talk, questions and second lines alone, 13 of the first and 7 of the last, as the two ends of the hour hold different kinds; with fewer than five on a side no verdict (Builder 4, #13165 8190500267). An hour with fewer than 50 that count says nothing."""
import argparse
import bisect
import collections
import gzip
import json
import pathlib
import re
import statistics
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
BACK_MS, SLOWER_S, ENOUGH, RUNG_MS, TOLD_MS = 20 * 60_000, 0.3, 50, 6_000, 2_000
ENOUGH_BACK = 8
CUT = " [CUT SHORT: written, and not surely heard]"
IN_WRITING = "in writing"  # how night-run.py names a line it typed
ENDS, ALIKE = 20, ("small talk", "question", "a second line")


def rows(folder, name):
    path = pathlib.Path(folder) / name
    with (open(path) if path.exists() else gzip.open(f"{path}.gz", "rt")) as lines:
        try:
            for line in lines:
                try:
                    yield json.loads(line)
                except ValueError:
                    continue
        except EOFError:  # a record cut off at its end
            return


def holds(groups, text):
    """One word of each group stands in it, by itself: the 45 of 145 is none, the 384 of 384,400 is one."""
    return all(any(re.search(rf"(?<![\w.]){re.escape(word)}(?![0-9a-z]|\.\d)", text.lower()) for word in group) for group in groups)


def plain(words):
    return " ".join(re.findall(r"[a-z0-9]+", words.lower()))


def twice_the_middle(waits):
    """The two middle ones of these seconds together, in whole ms; of an odd number the middle one twice."""
    ms = sorted(round(wait * 1000) for wait in waits)
    return ms[(len(ms) - 1) // 2] + ms[len(ms) // 2]


def stands(wish, was, now):
    """Whether a setting stands as it was wished, or None where the record doesn't say. At its end already is no fault: whether the lamp said so a person reads."""
    if was is None or now is None:
        return None
    way = wish.split()[1]
    return now > was if way == "up" else now < was if way == "down" else now == int(way)


def cases_of(path):
    """The cases of any list of night-run.py. What another list calls "volume up" or "light 5" is a setting that stands so; all that isn't let go was to be taken."""
    out = []
    for one in json.loads(pathlib.Path(path).read_text()):
        wish = str(one.get("want", "taken"))
        stands = {"stands": wish} if re.fullmatch(r"(light|volume) (up|down|\d+)", wish) else {}
        out.append({"means": wish, "kind": one.get("row", "no kind"), **one, **stands, "want": "let go" if wish == "let go" else "taken"})
    return out


def read(folder, path=HERE / "an-hour.json"):
    """One for each case in its order."""
    played = {one["id"]: one for one in rows(folder, "cases.jsonl")}
    plan = cases_of(path)
    typed, lines, settled, replies, speaks, light, volume, acts, rings, clock = {}, {}, {}, collections.defaultdict(list), [], [], [], [], [], None
    # Whose idea an act was. One that the talk calls has its decision's number and its place ("d-7-a1"), and so has one it marks in its words
    # ("d-7-m1"). `act/turns` and `act/request` say it too, where the record has them. Its end alone doesn't say it, and "move.called" has the line for its cause too, though it's the lamp's own.
    asked, decided, seen = {}, collections.defaultdict(set), collections.Counter()
    reply_asks, starts = collections.defaultdict(set), {}
    begun, rested, over_at = None, None, 0
    for one in rows(folder, "bus.jsonl"):
        topic, at, body = one["t"], one["at"], one.get("b") or {}
        if topic == "hearing/line" and body.get("opened") == "typed":
            if body.get("line") and body.get("words"):
                typed.setdefault(body["line"], (at, plain(body["words"])))
        elif topic == "hearing/line" and body.get("start_us") and body.get("line"):
            gap = at - body["start_us"] / 1000
            clock = gap if clock is None else min(clock, gap)
            line = lines.setdefault(body["line"], {"start": body["start_us"] / 1000, "words": False, "ms": None})
            line["words"] |= bool(body.get("words"))
            line["ms"], line["end"] = (body.get("sound") or {}).get("for_ms") or line["ms"], at
        elif topic == "call/verdict" and body.get("settled") and body.get("line"):  # two of 1,275 name none (core-loop-m2, 30 Dec)
            settled[body["line"]] = bool((body.get("called") or {}).get("open")) or body.get("kind") in ("stop", "pause")
        elif topic == "voice/line" and body.get("own") == "reminder":
            # Told of once it's over, 2 to 4 s behind its first sound and once 31: it began where the voice did, or behind the line said right before it.
            its = begun is not None and (rested is None or at - rested < TOLD_MS)
            rings.append((max(begun, over_at) if its else at, at))
            over_at = at
        elif topic == "voice/line" and body.get("text"):
            replies[body.get("answers")].append((at, body["text"], bool(body.get("cut"))))
            if body.get("ask") and body.get("answers"):
                reply_asks[body["answers"]].add(body["ask"])
            over_at = at
        elif topic == "voice/state":
            # From its first sound until it rests: what it holds back for a while isn't over.
            if body.get("state") == "speaking":
                begun, rested = begun if begun is not None and rested is None else at, None
            elif not body.get("holds") and rested is None:
                rested = at
            speaks.append((at, body.get("state") == "speaking"))
        elif topic == "light/state" and body.get("level") is not None:
            light.append((at, body["level"]))
        elif topic == "speaker/volume" and body.get("volume") is not None:
            volume.append((at, body["volume"]))
        seen[topic] += 1
        if topic == "mind/decision" and body.get("cause") == "line":
            decided[body.get("cause_id")].add(body.get("id"))
        if topic in ("act/progress", "act/turns", "act/request"):
            of = body.get("asked_by") or (body.get("of") or body.get("cause") if body.get("from") == "talk" else None)
            if of:
                asked[body.get("id")] = of
        if topic == "act/progress" and body.get("status") in ("done", "failed", "stopped") and body.get("kind") != "speech":
            acts.append((at, body.get("id"), " ".join(str(body[name]) for name in ("what", "status", "why") if body.get(name))))
        if topic == "act/progress" and body.get("kind") == "speech" and body.get("status") == "started" and body.get("id"):
            starts.setdefault(body["id"], at)
    was = lambda states, at: next((value for when, value in reversed(states[: bisect.bisect_right([one[0] for one in states], at)])), None)
    times = {name: one["said"][0]["from"] for name, one in played.items() if one.get("said")}
    out, own = [], {}
    for n, case in enumerate(plan):
        its = played.get(case["id"])
        row = {"case": case, "says": "not played", "answer": "", "did": [], "after_s": None, "heard": False, "taken": False}
        out.append(row)
        if not (its and its.get("said")):
            continue
        said, last = its["said"], its["said"][-1]
        until = next((times[one["id"]] for one in plan[n + 1:] if one["id"] in times), last["to"] + 60_000)
        spans = {name: (line["start"] + clock, line["start"] + clock + line["ms"] if line["ms"] else line["end"]) for name, line in lines.items()}
        over = lambda span, one: span[0] < one["to"] - 200 and span[1] > one["from"] + 200
        aimed = [name for name, span in spans.items() if any(over(span, one) for one in (said if case["want"] == "let go" else [last]))]
        # The line that has most of the words: a "Hey." cut off before its question is none.
        whole = [name for name in aimed if lines[name]["words"]]
        if last.get("voice") == IN_WRITING:
            whole = aimed = [name for name, (at, words) in typed.items() if last["from"] - 1_000 <= at < until and words == plain(last["words"])][:1]
        opened, words = [name for name in aimed if settled.get(name)], [text for name in aimed for _, text, _ in replies.get(name, [])]
        # What the ear had of it and whether it was the lamp's, by themselves: what the row `says` may be another thing that stood in its way, a timer that rang (Customize, #13196).
        row["heard"], row["taken"] = bool(whole), bool(whole and opened)
        # Of an answer that was cut short the record has what was written: whether they heard its last words nobody can say from it (Customize, #13196).
        whole_ones = " / ".join(text for name in aimed for _, text, cut in replies.get(name, []) if not cut)
        row["answer"] = " / ".join(dict.fromkeys(text + CUT * cut for name in aimed for _, text, cut in replies.get(name, [])))
        own[case["id"]] = row["answer"]
        if not row["answer"]:
            # Somebody else's line may have taken the turn: what the lamp said next, whomever it answered, may hold this one's answer too (Builder 4 on #13270, 31 December).
            row["next"] = next((f"{(at - last['to']) / 1000:.0f} s on: {text}" for at, text, _ in sorted(one for its_own in replies.values() for one in its_own) if at >= last["to"]), None)
        row["did"] = [what for at, _, what in acts if last["from"] <= at < until]
        its_own = tuple(f"{one}-" for name in aimed for one in decided.get(name, ()) if one)
        by_talk = lambda name: asked.get(name) in aimed or bool(its_own) and str(name).startswith(its_own)
        row["asked"] = [what for at, name, what in acts if last["from"] <= at < until and by_talk(name)]
        row["numbers"] = [f"{what}={name}" for at, name, what in acts if last["from"] <= at < until], sorted(one for name in aimed for one in decided.get(name, ()) if one)
        # voice/state may belong to somebody else's turn. A reply names its ask only when it ends.
        beginnings = (starts[ask] for name in aimed for ask in reply_asks[name] if ask in starts)
        sound = min((at for at in beginnings if last["to"] - 300 <= at < until), default=None)
        if case["want"] == "taken" and case["kind"] != "a stop" and words and sound is not None:
            row["after_s"] = max(0.0, (sound - last["to"]) / 1000)
        if any(began <= last["to"] + 1_000 and at >= said[0]["from"] - RUNG_MS for began, at in rings):
            row["says"] = "rung into"
        elif not whole:
            row["says"] = "not heard"
        elif case["kind"] == "a stop" and last.get("voice") == IN_WRITING:
            row["says"] = "a stop in writing"
        elif case["kind"] == "a stop" and not opened:
            row["says"] = "not heard"
        elif case["kind"] == "after a stop" and not out[-2]["taken"]:
            row["says"] = "behind no stop"
        elif case["want"] == "let go":
            row["says"] = "wrong: taken" if opened or words else "right"
        elif case.get("back") and not any(one["heard"] for one in out if one["case"]["id"] == case["back"]):
            # Right or wrong it says nothing of what the lamp kept: it never had the first half (Customize, #13196).
            row["says"] = "no pair"
        elif case.get("back") and case["back"] in times and said[0]["from"] - times[case["back"]] < BACK_MS:
            row["says"] = "too early"
        elif not opened:
            row["says"] = "wrong: let go"
        elif case["kind"] == "a stop":
            # What it was saying as the stop began, and when that was over. A word behind it ("Okay.") is no going on.
            ended = next((at for at, on in speaks if at > last["from"] and not on), None)
            row["says"] = "to read" if not was(speaks, last["from"]) or ended is None else "right" if ended <= last["to"] + 1_500 else "wrong: spoke on"
        elif not (words or row["did"]):
            row["says"] = "wrong: no word, no act"
        elif case.get("holds"):
            row["says"] = "right" if holds(case["holds"], whole_ones) else "to read" if holds(case["holds"], row["answer"]) else "wrong: " + "/".join(group[0] for group in case["holds"]) + " isn't in it"
        elif case.get("stands"):
            states = light if case["stands"].startswith("light") else volume
            before, now = was(states, said[0]["from"]), was(states, until - 1)
            stood = stands(case["stands"], before, now)
            row["stood"] = f"{before} -> {now}"
            row["says"] = "right" if stood else "to read"
        else:
            row["says"] = "to read"
        if case.get("own"):
            row["own"] = own.get(case["back"], "")
    if out:
        out[0]["topics"] = {topic: seen[topic] for topic in ("mind/decision", "act/progress", "act/turns", "act/request")}
    return out


def told(folder, marks, path=HERE / "an-hour.json"):
    all_of = read(folder, path)
    for row in all_of:
        case = row["case"]
        if row["says"] == "to read" and case["id"] in marks:
            row["says"] = "right" if marks[case["id"]] else "wrong: by the reader"
        after = "" if row["after_s"] is None else f", {row['after_s']:.1f} s"
        print(f"{case['id']}  {row['says']:10} {case['kind']}{after}\n    they: {' / '.join(words for _, words in case['say'])}\n    lamp: {row['answer'] or '-'}" + (f"\n    the next it said: {row['next']}" if row.get("next") and case["want"] == "taken" else "") + (f"\n    by its answer to this line: {'; '.join(row['asked'])}" if row.get("asked") else "") + (f"\n    did, whoever's idea it was: {'; '.join(row['did'])}" if row["did"] else ""))
        if row["says"] == "to read":
            print(f"    MEANS {case['means']}" + (f"\n    it had said: {row['own'] or '-'}" if "own" in row else "") + (f"\n    stood: {row['stood']}" if "stood" in row else ""))
    kinds = collections.defaultdict(collections.Counter)
    for row in all_of:
        kinds[row["case"]["kind"]][row["says"].split(":")[0]] += 1
    print("\nthe record has: " + ", ".join(f"{topic} {count}" for topic, count in all_of[0]["topics"].items()))
    names = ("right", "wrong", "to read", "not heard", "behind no stop", "rung into", "too early", "no pair", "a stop in writing", "not played")
    print(f"\n| kind | {' | '.join(names)} |\n|---|{'---:|' * len(names)}")
    for kind, its in kinds.items():
        print(f"| {kind} | {' | '.join(str(its[name]) for name in names)} |")
    total = sum(kinds.values(), collections.Counter())
    print(f"| **all** | {' | '.join(str(total[name]) for name in names)} |")
    if pathlib.Path(path).name != "an-hour.json":
        for row in all_of:
            if row.get("numbers"):
                print(f"{row['case']['id']} numbers: decisions {' '.join(row['numbers'][1]) or '-'} · acts {' '.join(one.replace(' ', '_') for one in row['numbers'][0]) or '-'}")
        print(f"\nanother list, to try the reader on: {len(all_of)} cases, {sum(bool(row['answer']) for row in all_of)} with an answer, {sum(row['after_s'] is not None for row in all_of)} with a time, {sum('stood' in row for row in all_of)} with a setting before and after. No verdict")
        return None
    # What rang into a line may be the reminder's own first sound.
    waits = [[row["after_s"] for row in part if row["after_s"] is not None and row["case"]["kind"] in ALIKE and row["says"] != "rung into"] for part in (all_of[:ENDS], all_of[-ENDS:])]
    # Twice the middle, in whole ms: so half a millisecond is neither rounded away nor made by the machine (Rooms A, #13196).
    slower = None if min(map(len, waits)) < 5 else (twice_the_middle(waits[1]) - twice_the_middle(waits[0])) / 2000
    print(f"\nfirst sound of the reply to their line, the middle, {', '.join(ALIKE)}: " + " · ".join(f"{name} {ENDS} cases {statistics.median(part):.1f} s of {len(part)}" if part else f"{name} {ENDS} cases none" for name, part in zip(("first", "last"), waits)))
    counts, back = total["right"] + total["wrong"], kinds["back"]
    if total["to read"]:
        print(f"\nTHE WHOLE HOUR: no verdict, {total['to read']} are still to be read")
        return None
    if counts < ENOUGH:
        print(f"\nTHE WHOLE HOUR: no verdict, {counts} count and {ENOUGH} are needed")
        return None
    of_back = back["right"] + back["wrong"]
    needed, needed_back = -(-counts * 9 // 10), -(-of_back * 9 // 10)
    parts = (("accuracy", total["right"] >= needed, f"{total['right']} of {counts}, bar {needed}"), ("going back", back["right"] >= needed_back if of_back >= ENOUGH_BACK else None, f"{back['right']} of {of_back}, " + (f"bar {needed_back}" if of_back >= ENOUGH_BACK else f"under {ENOUGH_BACK} that count, no verdict")),
             ("as quick at the end", None if slower is None else slower <= SLOWER_S, "under five on a side, no verdict" if slower is None else f"{slower:+.1f} s, bar +{SLOWER_S}"))
    print("\n" + "\n".join(f"{'      ' if held is None else 'held  ' if held else 'MISSED'} {name}: {how}" for name, held, how in parts))
    whole = False if any(held is False for _, held, _ in parts) else None if any(held is None for _, held, _ in parts) else True
    print("\nTHE WHOLE HOUR: " + ("no verdict" if whole is None else "held" if whole else "MISSED"))
    return whole


def test():
    plan = json.loads((HERE / "an-hour.json").read_text())
    assert len({one["id"] for one in plan}) == len(plan) == 60 and sum(one["kind"] == "back" for one in plan) == 10
    assert holds([["45"]], "That's 45 dollars.") and not holds([["45"]], "It was 145.") and holds([["384"]], "About 384,400 km") and not holds([["4"]], "At 14 or 4.5") and holds([["9:10"]], "At 9:10.")

    def play(folder, spoil=None, slow=0, close=False, rung=None, at_end=None, slow_kinds=None, few=False, lost=(), cut=(), whole_too=False, written=False, beside=False, other_first=False, missing_start=False):
        """The whole hour, right everywhere but at `spoil`, slower by `slow` in the last twenty cases, of `slow_kinds` alone where they are given."""
        cases, bus, at, level, volume = [], [], 1_000_000, 3, 60
        put = lambda ms, topic, body: bus.append({"t": topic, "at": ms, "b": body})
        put(at - 5_000, "light/state", {"on": True, "level": level})
        put(at - 5_000, "speaker/volume", {"volume": volume})
        for n, case in enumerate(plan):
            if written and case["want"] == "let go":
                at += int(sum(gap for gap, _ in case["say"]) * 1000) + 14_000
                continue
            said = []
            for gap, words in case["say"]:
                at += int(gap * (100 if close else 1000)) + (0 if said else 12_000 if close else 14_000)
                if said and case["kind"] == "a stop":
                    # It tells away, and the stop comes into it.
                    put(at - 700, "voice/state", {"state": "speaking"})
                    put(at + (5_000 if spoil == f"{case['id']} goes on" else 2_300), "voice/state", {"state": "resting"})
                said.append({"from": at, "to": at + 2_000, "text": words, **({"words": words, "voice": IN_WRITING} if written else {})})
                name, bad = f"l-{n}-{len(said)}", spoil == case["id"]
                if beside:
                    # A person in the room, as it is written: the ear has them, and they are no part of it.
                    put(at + 100, "hearing/line", {"line": f"p-{name}", "start_us": at * 1000, "final": True, "words": "somebody else", "sound": {"for_ms": 1_500}})
                    put(at + 200, "call/verdict", {"line": f"p-{name}", "settled": True, "called": {"open": False}})
                if written and case["id"] not in lost:
                    put(at + 40, "hearing/line", {"line": name, "opened": "typed", "final": True, "words": words, "called": {"open": True, "why": "typed"}})
                elif spoil != f"{case['id']} unheard" and case["id"] not in lost:
                    # As the ear does: a line is told of as it begins, and again with its words once it's over.
                    put(at + 150, "hearing/line", {"line": name, "start_us": at * 1000, "final": False})
                    put(at + 2_600, "hearing/line", {"line": name, "start_us": at * 1000, "final": True, "words": words, "sound": {"for_ms": 2_000}})
                taken = (case["want"] == "taken") != bad
                put(at + 2_650, "call/verdict", {"settled": True, "called": {"open": True}})
                put(at + 2_700, "call/verdict", {"line": name, "settled": True, "called": {"open": taken}})
                at += 2_000
            if taken:
                begins = at + 1_500 + (slow if n >= 40 and (slow_kinds is None or case["kind"] in slow_kinds) else 0)
                # Behind a stop it says one word.
                begins += 5_000 * (case["kind"] == "a stop")
                if other_first and n >= 40:
                    put(at + 1_500, "voice/state", {"state": "speaking"})
                    put(at + 1_500, "act/progress", {"kind": "speech", "status": "started", "id": f"other-{n}"})
                    put(at + 2_150, "voice/state", {"state": "resting"})
                    put(at + 2_150, "voice/line", {"by": "lamp", "ask": f"other-{n}", "answers": f"p-{name}", "text": "Okay."})
                if not missing_start:
                    put(begins, "act/progress", {"kind": "speech", "status": "started", "id": f"d-{n}-s1"})
                put(begins, "voice/state", {"state": "speaking"})
                put(begins + 3_000, "voice/state", {"state": "resting"})
                text = " ".join(group[0] for group in case.get("holds", [])) or "Yes."
                put(begins + 3_000, "voice/line", {"by": "lamp", "source": "reply", "ask": f"d-{n}-s1", "answers": name, "text": text, **({"cut": True} if case["id"] in cut else {})})
                if whole_too and case["id"] in cut:
                    put(begins + 2_900, "voice/line", {"by": "lamp", "source": "reply", "answers": name, "text": text})
                wish = case.get("stands", "").split()
                if wish:
                    new = {"up": 1, "down": -1}.get(wish[1])
                    if wish[0] == "light":
                        level = level + new if new else int(wish[1])
                        put(at + 1_000, "light/state", {"on": True, "level": level})
                    else:
                        volume = volume + 10 * new if new else int(wish[1])
                        put(at + 1_000, "speaker/volume", {"volume": volume})
            if case["kind"] == "asking for an act":
                put(at + 800, "act/turns", {"id": f"t-{n}", "from": "talk", "kind": "act", "of": name, "turn": "began"})
                put(at + 1_900, "act/progress", {"id": f"d-{n}-a1", "kind": "gesture", "what": "act.nod", "status": "done"})
                put(at + 1_950, "act/progress", {"id": f"d-{n}-m1", "kind": "gesture", "what": "act.sway", "status": "done"})
                put(at + 1_955, "act/progress", {"id": f"t-{n}", "kind": "gesture", "what": "act.nestle", "status": "done"})
                put(at + 1_960, "act/progress", {"id": f"d-{n}1-a1", "kind": "gesture", "what": "act.peek", "status": "done"})
                put(at + 2_000, "act/progress", {"id": f"own-{n}", "cause": name, "kind": "gesture", "what": "move.called", "status": "done"})
                put(at + 2_050, "mind/decision", {"id": f"d-{n}", "cause": "line", "cause_id": name})
            if rung == case["id"]:
                put(said[0]["from"] + 500, "voice/line", {"by": "lamp", "own": "reminder", "text": "Your soup."})
            if at_end and at_end[0] == case["id"]:
                # It rings so long before or behind the line's end, and is told of as it's over, 4 s later. The lamp's answer waits.
                bus[:] = [one for one in bus if one["t"] != "voice/state" or one["at"] < said[0]["from"]]
                put(at + at_end[1], "voice/state", {"state": "speaking"})
                put(at + at_end[1] + 4_000, "voice/state", {"state": "resting"})
                put(at + at_end[1] + 4_100, "voice/line", {"by": "lamp", "own": "reminder", "text": "Your soup."})
            cases.append({"id": case["id"], "said": said})
        bus.sort(key=lambda one: one["at"])
        if few:
            cases = [one for n, one in enumerate(cases) if n < 40 or plan[n]["kind"] != "small talk"]
        for name, some in (("cases.jsonl", cases), ("bus.jsonl", bus)):
            (pathlib.Path(folder) / name).write_text("".join(json.dumps(one) + "\n" for one in some))
        return folder

    read_all = {one["id"]: True for one in plan}
    with tempfile.TemporaryDirectory() as folder:
        assert told(play(folder), {}) is None, "nobody has read it yet"
        assert told(play(folder), read_all) is True
        assert told(play(folder, slow=900), read_all) is False
        # In writing, with people in the room beside it or none: the 56 count, the four that aren't typed say so, and what can go wrong still does.
        for beside in (False, True):
            rows = {row["case"]["id"]: row["says"] for row in read(play(folder, written=True, beside=beside))}
            assert sorted(name for name, says in rows.items() if says == "not played") == sorted(one["id"] for one in plan if one["want"] == "let go"), rows
            assert not {"not heard", "no pair", "too early", "behind no stop"} & set(rows.values()), rows
            assert [name for name, says in rows.items() if says == "a stop in writing"] == ["hour-28", "hour-56"], rows
            assert told(folder, read_all) is True and told(play(folder, written=True, beside=beside, slow=900), read_all) is False
            assert told(play(folder, written=True, beside=beside), read_all | {name: False for name in ("hour-41", "hour-45")}) is False
            rows = {row["case"]["id"]: row for row in read(play(folder, written=True, beside=beside, lost=("hour-02",)))}
            assert rows["hour-31"]["says"] == "no pair" and rows["hour-02"]["next"].endswith(" s on: Yes.") and "next" not in rows["hour-03"], rows["hour-02"]
        # A reply to somebody else at the old speed cannot hide a slower end.
        for missing in (False, True):
            play(folder, written=True, beside=True, slow=900, other_first=True, missing_start=missing)
            times = [r["after_s"] for r in read(folder)[-ENDS:] if r["case"]["kind"] in ALIKE]
            assert times == [None if missing else 2.4] * 7, times
            assert told(folder, read_all) is (None if missing else False)
        says = lambda name, **how: next(row["says"] for row in read(play(folder, **how)) if row["case"]["id"] == name)
        assert says("hour-08", spoil="hour-08") == "wrong: taken" and says("hour-06", spoil="hour-06") == "wrong: let go" and says("hour-31", spoil="hour-31 unheard") == "not heard"
        assert says("hour-31") == "right" and says("hour-31", close=True) == "too early" and says("hour-28") == "right" and says("hour-28", spoil="hour-28 goes on") == "wrong: spoke on" and says("hour-09") == "right" and says("hour-41") == "to read"
        nods = next(row for row in read(play(folder)) if row["case"]["id"] == "hour-37")
        # By a call and by a mark; not another decision's whose number begins alike, nor its turning to its name.
        assert nods["asked"] == ["act.nod done", "act.sway done", "act.nestle done"] and len(nods["did"]) == 5, nods
        # A stop that the ear had for no call: neither it nor the line behind it is the talk's. And the timer that rings into a line.
        assert (says("hour-28", spoil="hour-28"), says("hour-29", spoil="hour-28"), says("hour-33", rung="hour-33")) == ("not heard", "behind no stop", "rung into")
        # A ring that begins half a second before a line's end is told of 3.6 s behind it, and is in the line all the same. One that begins 3 s behind it isn't.
        assert says("hour-33", at_end=("hour-33", -500)) == "rung into" and says("hour-33", at_end=("hour-33", 3_000)) != "rung into"
        # Slower in the acts alone is no slower end, as they stand on one side; and four that can be compared are too few.
        assert told(play(folder, slow=900, slow_kinds=("back", "a setting", "asking for an act")), read_all) is True
        assert told(play(folder, few=True), read_all) is None
        assert told(play(folder), read_all | {name: False for name in ("hour-41", "hour-45")}) is False, "two of the ten are too many"
        # Fewer than eight of the ten that go back are fit to count: no verdict, however right the rest is. Eight are enough.
        assert told(play(folder, close=True), read_all) is None, "none of the ten counts"
        backs = [one["id"] for one in plan if one["kind"] == "back"]
        assert told(play(folder, lost=backs[:3]), read_all) is None and told(play(folder, lost=backs[:2]), read_all) is True
        assert told(play(folder, lost=backs[:3]), read_all | {one["id"]: False for one in plan if one["kind"] == "question"} | {f"hour-{n:02}": False for n in range(1, 21)}) is False, "the hour itself is missed all the same"
        # A word that stands only in an answer cut short: nobody knows whether they heard it. In a whole one beside it, they did. One that isn't there at all is wrong, cut or not.
        named = [one["id"] for one in plan if one.get("holds")]
        rows = {row["case"]["id"]: row for row in read(play(folder, cut=named))}
        assert len(named) == 11 and all(rows[name]["says"] == "to read" and CUT in rows[name]["answer"] for name in named), rows
        assert told(folder, {name: True for name in read_all if name not in named}) is None and told(folder, read_all) is True and told(folder, read_all | {name: False for name in named}) is False
        assert all(row["says"] == "right" for row in read(play(folder, cut=named, whole_too=True)) if row["case"]["id"] in named)
        # Two halves make a return: without the first, played or heard, the second counts nothing, however right it is.
        firsts = {one["id"]: one["back"] for one in plan if one["kind"] == "back"}
        for gone in (3, 2):
            its = list(firsts.values())[:gone]
            rows = {row["case"]["id"]: row["says"] for row in read(play(folder, lost=its))}
            assert [name for name, says in rows.items() if says == "no pair"] == [name for name, first in firsts.items() if first in its], rows
            assert told(folder, read_all) is (None if gone == 3 else True)
            path = pathlib.Path(folder) / "cases.jsonl"
            play(folder)
            path.write_text("".join(line for line in path.read_text().splitlines(True) if json.loads(line)["id"] not in its))
            assert told(folder, read_all) is (None if gone == 3 else True)
        # A timer that rings into the first half says nothing of whether that was heard; nor into a stop, of whether it was taken for one.
        for unheard in ((), ("hour-02",)):
            rows = {row["case"]["id"]: row["says"] for row in read(play(folder, rung="hour-02", lost=unheard))}
            assert (rows["hour-02"], rows["hour-31"]) == ("rung into", "no pair" if unheard else "right"), rows
        assert told(play(folder, rung="hour-02", lost=("hour-02", "hour-05", "hour-06")), read_all) is None
        for spoil, behind in ((None, ("right", "to read")), ("hour-28", ("behind no stop",))):
            rows = {row["case"]["id"]: row["says"] for row in read(play(folder, rung="hour-28", spoil=spoil))}
            assert rows["hour-28"] == "rung into" and rows["hour-29"] in behind, (spoil, rows["hour-28"], rows["hour-29"])
        # It let the first half go, or got it wrong: it had heard it, so the return counts.
        assert says("hour-31", spoil="hour-02") == "right"
        # The bar for its quickness, to the millisecond.
        for slow, held in ((299, True), (300, True), (301, False)):
            assert told(play(folder, slow=slow), read_all) is held, slow
        for first in range(1_000, 3_000, 100):
            for more, held in ((299, True), (300, True), (300.5, False), (301, False)):
                late = [first + int(more)] * 3 + [first + round(more + 0.1)] * 3
                slower = (twice_the_middle([ms / 1000 for ms in late]) - twice_the_middle([first / 1000] * 13)) / 2000
                assert (slower <= SLOWER_S) is held, (first, more, slower)
        # Another list by the same reader: a setting by its own words, one let go, and no verdict.
        other = pathlib.Path(folder) / "other.json"
        wants = {"hour-09": next(one["stands"] for one in plan if one["id"] == "hour-09"), "hour-08": "let go"}
        other.write_text(json.dumps([{"id": one["id"], "say": one["say"], "kind": one["kind"], "want": wants.get(one["id"], "answer")} for one in plan[:12]]))
        by = {row["case"]["id"]: row["says"] for row in read(play(folder), other)}
        assert (by["hour-09"], by["hour-08"], by["hour-01"], len(by)) == ("right", "right", "to read", 12)
        assert told(folder, {}, other) is None
    print("ok")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("folder", nargs="?")
    parser.add_argument("--test", action="store_true")
    parser.add_argument("--read")
    parser.add_argument("--plan", default=HERE / "an-hour.json")
    args = parser.parse_args()
    if args.test:
        test()
    elif not args.folder:
        parser.error("which folder?")
    else:
        told(args.folder, json.loads(pathlib.Path(args.read).read_text()) if args.read else {}, args.plan)
