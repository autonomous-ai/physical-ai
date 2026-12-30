#!/usr/bin/env python3
"""The thinking asks only when something has changed (the product owner, 30 Dec: "less work, but deliver the exact same result"). Is the result the same? A replay over a day's record: of what came of its thoughts, how much lies in thoughts that would no longer be asked? No model is asked.

    same_result.py RECORD --day 2026-12-30 --from 08:02 --to 10:20 [--kept FILE] [--bus FILE...]        RECORD: the folder with `day.*.jsonl`; FILE: the ids of the thoughts that would be asked, one a line
    same_result.py RECORD … --at FILE        the times at which a design would have called instead, one a line: `14:03:07`, or in ms
    same_result.py --test

Prints counts and seconds, never a word. **Without `--kept` a stand-in for the gate is taken, the PM's three (8211086906 on #13196):** an event that says something, a line with words, a fact of the world that differs from the last asked thought's. It knows no picture, so it loses what only the eyes had.

**What came of a thought** is what somebody could notice or what stays: a remark, a move, a light, a feeling that shows, a skill or a search, a note for the day. Its inner thought is none: whoever is asked less often can't have as many. Of a thought that wasn't asked what it wants to do only what `record::only_thinks` lets out counts.
**New** is what isn't alike (`what_it_sees.alike`) to one of its kind in the ten minutes before; a note is held against an hour. The same note once more is no loss.
**Late** is what a thought that would be asked says within a minute behind it; **lost** is all else, with how much of that comes later still.

**Carried out,** with `--bus` (act/request act/progress mind/decision voice/line): a remark that was said, a move, a light or a skill that began. A wish that never came to anything isn't missed by anybody (Reviewer 5, 8211171927).

**Bars, set on 30 Dec, 12:31, before this read anything:** at most 1 in 20 of the new lost, of what was carried out and of what was noted, each by itself; *and* as many thoughts taken out at random lose at least twice as much. Fewer than 40 new ones: too few to say.
**The dice throw among the clock's thoughts alone,** as many as the gate leaves out of them (Reviewer 5): over all of them a gate that is blind to every fact would win by its events, as most comes of a thought that a line or somebody's coming began.
**Feelings stand in a row of their own, without a bar** (Reviewer 5, 8211510908): one shows with nearly every new thing, in one word, and with them in it a gate that lost all twelve moves was "held". And a gate has to lose less than 95 of 100 draws as well as less than half their middle: one that throws dice and leaves out little passed now and then.
**`--at`** (the PM, 8218123857 on #13196): each call is stood in for by the first whole thought begun at or behind it, within 15 s; one begun before it couldn't know what the call was for. A call with none is counted and not guessed at.
**Held first by a thought left out** (Reviewer 5): the tables above say what a thought did itself. This one takes what the lamp *later* did in a thought that is asked, or answered somebody, and each word of it that it had been told on that page, didn't see just then and nobody
had spoken: if thoughts of the hour before held the word and none of them is asked, it rests on what is left out. Common words fall away by themselves, as some asked thought held them too. By words alone, so a chance word counts as well: **as many thoughts drawn by lot stand beside it.**
Its bar, set on 30 Dec, 17:50, before it read anything: at most 1 in 20 rest on it, and by lot at least twice as many; fewer than 40: too few to say.
*It can't say* what a lamp that thinks less often would write the next time: it'd have other notes and another page. Only two hours on the lamp say that."""
import argparse
import bisect
import collections
import contextlib
import datetime
import io
import json
import os
import pathlib
import random
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "qwen")]
import what_it_sees as sees  # noqa: E402
import lost_remarks  # noqa: E402
import why_it_moved as why  # noqa: E402
import with_me  # noqa: E402

KINDS = {"talk": "a remark", "when they turn to me": "a remark", "act": "a move", "look": "a move", "body": "a move", "light": "a light", "task": "a skill or a search", "web search": "a skill or a search", "skill": "a skill or a search", "note": "a note", "intention": "a wish for later", "feeling": "a feeling that shows"}
STAYS = {"a remark", "a skill or a search", "a note", "a wish for later", "a feeling that shows"}      # what a thought that isn't asked what it wants still lets out
TEN_MIN, HOUR, MINUTE = 600_000, 3_600_000, 60_000
DRAWS = 200
# Events that say nothing by themselves: that somebody talks or has paused (the line says it better), and a face's comings and turnings.
SLIGHT = {"talking", "talking_over", "paused", "face_came", "face_gone", "facing", "facing_away", "near", "moved_back", "outcome", "said", "heard", "judged", "sign"}


def deeds(text, asked):
    """[(kind, its words)] of one whole answer."""
    out = []
    mood = sees.field(text, "the mood")
    if mood and not re.match(r"still\b|calm\b|nothing\b|none\b", mood, re.I):
        out.append(("a feeling that shows", mood.split(",")[0]))
    for line in text.split("actions:")[-1].splitlines() if "actions:" in text else ():
        label, colon, what = re.sub(r"^[.)]*", "", line.strip().lstrip("-*0123456789")).strip().partition(":")
        kind = KINDS.get(re.sub(r"[_-]", " ", label.strip().strip("*").lower()))
        if colon and kind and what.strip():
            out.append((kind, what.split("{")[0].strip().strip('"')))
    return [one for one in out if asked or one[0] in STAYS]


# What of `world/state` is another fact for the stand-in. By name and not by what is left out: its own last thoughts stand in there too (`signals.mind`), and by those each thought would be a change.
FACTS = (("conversation_open",), ("here", "someone"), ("people_in_view",), ("room",), ("muted",), ("quiet_hours",), ("tasks_running",), ("air", "feel"), ("signals", "desk", "state"), ("signals", "camera"), ("signals", "slide"), ("signals", "in_need_us"),
         ("signals", "due"), ("signals", "rang"), ("seen", "light", "dark"), ("self", "hand", "pushed"), ("signals", "head", "hand"), ("self", "health"), ("self", "light", "on"), ("self", "posture", "stand"))


def facts(world):
    """The facts of the world that count as another one, and of who is there whether they are near and known."""
    who = sorted((one.get("near") is True, one.get("known") is True) for one in world.get("people") or [] if isinstance(one, dict))
    return json.dumps([who, *(with_me.of(world, *path) for path in FACTS)], sort_keys=True)


def steps(folder, since, until):
    parts, worlds, asked, out = {}, {}, {}, []
    for row in with_me.rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "facts":
            worlds[name] = with_me.of(row, "words", "world") or {}
        elif what == "asked" and row["facts"].get("round") == 1 and row["facts"].get("cause") in ("clock", "change"):
            asked[name] = row["at_ms"], row["facts"]["cause"], [with_me.told(one.get("content"), parts) or "" for one in with_me.of(row, "words", "messages") or []]
        elif what == "answered" and name in asked:
            (at, cause, pages), world = asked.pop(name), worlds.pop(name, {})
            text = with_me.of(row, "words", "text") or ""
            if (row.get("facts") or {}).get("ended") == "whole" and since <= at < until:
                page = pages[-1] if pages else ""
                out.append({"id": name, "at": at, "cause": cause, "page": page, "facts": facts(world), "where": with_me.where(world), "deeds": deeds(text, why.ONLY_THINKS not in page), "told": sees.bag(" ".join(pages[1:])), "holds": sees.bag(text), "sees": sees.bag(sees.field(text, "seeing")), "heard": spoken(page), "thought": sees.bag(sees.field(text, "thought"))})
    return sorted(out, key=lambda one: one["at"])


def spoken(page):
    """The words people said, as a thought is told them."""
    return sees.bag(" ".join(re.findall(r'"words": ?"((?:[^"\\]|\\.)*)"', page) + re.findall(r'they said(?: to you)?[^"\n]*"([^"\n]*)"', page)))


def answers(folder, since, until):
    """[(ms, the words it answered with, what it was told, what a tool brought it)] of each line somebody said to it. Its own remarks are a thought's deeds."""
    parts, told, out = {}, {}, []
    for row in with_me.rows(folder):
        what, name, facts_ = row.get("what"), row.get("id"), row.get("facts") or {}
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "mind" or facts_.get("cause") != "line":
            continue
        elif what == "asked":
            page = told.setdefault(name, [row["at_ms"], [], []])
            page[1] += [with_me.told(one.get("content"), parts) or "" for one in with_me.of(row, "words", "messages") or [] if one.get("role") != "assistant"]
        elif what == "result" and name in told:
            told[name][2].append(json.dumps(with_me.of(row, "words", "result"), ensure_ascii=False))
        elif what == "ended" and name in told:
            at, pages, brought = told.pop(name)
            sent = with_me.of(row, "words", "sent")
            if sent and since <= at < until:
                out.append((at, sees.bag(str(sent)), sees.bag(" ".join(pages)), sees.bag(" ".join(brought))))
    return sorted(out, key=lambda one: one[0])


def called_at(found, times, most=15_000):
    """({the ids that stand in for a call}, how long after it each began, the calls with none)"""
    begun, kept, waits, none = [one["at"] for one in found], set(), [], 0
    for at in sorted(times):
        n = bisect.bisect_left(begun, at)
        if n < len(found) and begun[n] - at <= most:
            kept.add(found[n]["id"])
            waits.append(begun[n] - at)
        else:
            none += 1
    return kept, sorted(waits), none


def rests(found, said, since):
    """[(what it is, whose thought it was or None, for each word that rests on a thought: the thoughts that held it)]"""
    begun, out = [one["at"] for one in found], []
    held, heard = collections.defaultdict(list), collections.defaultdict(list)
    for n, one in enumerate(found):
        for word in one["holds"]:
            held[word].append(n)
        for word in one["heard"]:
            heard[word].append(one["at"])

    def holders(words, at, behind):
        end, start = bisect.bisect_left(begun, at), bisect.bisect_left(begun, at - HOUR)
        its = []
        for word in words:
            those, times = held.get(word, ()), heard.get(word, ())
            # A line stands on the page of the thought behind it, so for an answer a minute more is looked at.
            if bisect.bisect_left(times, at - HOUR) < bisect.bisect_right(times, at + behind):
                continue
            those = those[bisect.bisect_left(those, start):bisect.bisect_left(those, end)]
            if those:
                its.append(those)
        return its
    for one in found:
        for kind, words in one["deeds"] if one["at"] >= since else ():
            if kind != "a feeling that shows":
                out.append((kind, one["id"], holders((sees.bag(words) & one["told"]) - one["sees"], one["at"], 0)))
    return out + [("an answer", None, holders((words & page) - brought, at, MINUTE)) for at, words, page, brought in said if at >= since]


def tell_rests(found, said, kept, since):
    all_, names = rests(found, said, since), [one["id"] for one in found]
    late = [one["id"] for one in found if one["at"] >= since]
    # What was thought before the time asked for is there for every gate alike.
    before = set(names) - set(late)

    def count(some):
        holds, out = [name in some or name in before for name in names], collections.defaultdict(lambda: [0, 0])
        for kind, whose, words in all_:
            if whose is None or whose in some:
                gone = any(not any(holds[n] for n in those) for those in words)
                for row in (kind, "all"):
                    out[row][0] += 1
                    out[row][1] += gone
        return out
    its, draw, many = count(kept), random.Random(2), len(kept & set(late))
    lots = []
    for _ in range(DRAWS):
        # By lot over all of them, whatever began them. A deed of a thought left out isn't in it, so it is held by its share.
        one = count(set(draw.sample(late, many)))["all"]
        lots.append(one[1] / one[0] if one[0] else 0)
    middle, lucky = sorted(lots)[DRAWS // 2], sorted(lots)[DRAWS // 20]
    print("\n| what the lamp later did or said, in what is asked | in all | rests on what only a thought left out had held | of 100 |\n|---|---:|---:|---:|")
    for kind, (of, gone) in sorted(its.items(), key=lambda row: (row[0] == "all", -row[1][0])):
        print(f"| {kind} | {of} | {gone} | {100 * gone / of:.0f} |")
    of, gone = its["all"]
    share = gone / of if of else 0
    verdict = "too few" if of < 40 else "MISSED: it rests on them" if share > 0.05 else "MISSED: no better than luck" if not middle or middle < 2 * share or share >= lucky else "held"
    print(f"\nas many thoughts drawn by lot, {many}: {100 * middle:.0f} of 100 in the middle · **{verdict}**")
    return verdict, dict(its)


def stand_in(found):
    """The ids the PM's three would have asked, and by what."""
    kept, by, last = set(), collections.Counter(), None
    for one in found:
        events = set(why.EVENTS.findall(why.section(one["page"], "Events since the last moment"))) - SLIGHT
        words = re.search(r'"words": ?"[^"]', why.section(one["page"], "Heard since the last moment"))
        reason = "the first" if last is None else "a line with words" if words else "an event" if events else "a fact that differs" if one["facts"] != last else None
        if reason:
            kept.add(one["id"])
            by[reason] += 1
            last = one["facts"]
    return kept, by


def same(kind, one, other):
    return one[0] == other[0] if min(len(one[1]), len(other[1])) < 2 else sees.alike(one[1], other[1])


def news(found):
    """Each deed: (index of its thought, kind, words, whether it is new)."""
    out, late = [], collections.defaultdict(collections.deque)
    for n, step in enumerate(found):
        for kind, words in step["deeds"]:
            its = (words.lower(), sees.bag(re.sub(r"^(today|to keep):", "", words.strip(), flags=re.I)))
            past = late[kind]
            while past and step["at"] - past[0][0] > (HOUR if kind == "a note" else TEN_MIN):
                past.popleft()
            out.append((n, kind, its, not any(same(kind, its, other) for _, other in past)))
            past.append((step["at"], its))
    return out


def carried(told):
    """{(the thought's id, kind)} of what began or was said. Its ask is the thought's id and a number (`request`, `stream.rs`)."""
    kinds, out = {}, {(name, "a remark") for name in lost_remarks.said(told)}
    for _, topic, body in told:
        if topic == "act/request" and body.get("from") == "thought":
            # A feeling has no beginning to tell: its body and light show it as soon as it's asked for.
            if (body.get("action") or {}).get("kind") == "feel":
                out.add((re.sub(r"-feel$", "", body.get("id") or ""), "a feeling that shows"))
            kinds[body.get("id")] = KINDS.get(re.sub(r"[_-]", " ", (body.get("action") or {}).get("kind") or ""))
    for _, topic, body in told:
        if topic == "act/progress" and body.get("status") in ("started", "done") and kinds.get(body.get("id")) not in (None, "a remark"):
            out.add((lost_remarks.step(body["id"]), kinds[body["id"]]))
    return out


def judge(found, all_deeds, kept):
    """{kind: Counter of deeds, new, kept, late, later, lost}, and the seconds of the late ones."""
    out, seconds = collections.defaultdict(collections.Counter), []
    holds = [step["id"] in kept for step in found]
    of_kind = collections.defaultdict(list)
    for n, kind, its, _ in all_deeds:
        if holds[n]:
            of_kind[kind].append((n, its))
    first = {kind: [n for n, _ in those] for kind, those in of_kind.items()}
    for n, kind, its, new in all_deeds:
        for row in (kind, "all"):
            out[row]["deeds"] += 1
        if not new:
            continue
        how, at = "kept" if holds[n] else "lost", found[n]["at"]
        if how == "lost":
            those = of_kind.get(kind, [])
            for m, other in those[bisect.bisect_right(first.get(kind, []), n):]:
                if found[m]["at"] - at > TEN_MIN:
                    break
                if same(kind, its, other):
                    how = "late" if found[m]["at"] - at <= MINUTE else "later"
                    if how == "late":
                        seconds.append((found[m]["at"] - at) / 1000)
                    break
        for row in (kind, "all"):
            out[row]["new"] += 1
            out[row][how] += 1
    return out, sorted(seconds)


def lost(table):
    return table["all"]["lost"] + table["all"]["later"]


def tell(found, kept, by=None, since=0, began=None):
    all_deeds = news(found)
    # Read from an hour before, so that what it had noted by then isn't new; counted from `since` on.
    before = sum(step["at"] < since for step in found)
    found, all_deeds = found[before:], [(n - before, *one) for n, *one in all_deeds if n >= before]
    table, seconds = judge(found, all_deeds, kept)
    many = sum(step["id"] in kept for step in found)
    hours = (found[-1]["at"] - found[0]["at"]) / HOUR or 1
    share = lambda n, of: f"{100 * n / of:.0f}" if of else "–"  # noqa: E731
    print(f"{len(found)} whole thoughts in {hours:.2f} h, {many} would be asked, {len(found) - many} not: {share(len(found) - many, len(found))} of 100 fewer")
    if by:
        print("begun by: " + " · ".join(f"{name} {n}" for name, n in by.most_common()) + "   (a stand-in for the gate; it knows no picture)")
    print("\n| what came of it | in all | the same again | new | in a thought that is asked | late, within a minute | later, within ten | never | lost, of 100 new |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    for kind, one in sorted(table.items(), key=lambda row: (row[0] == "all", -row[1]["new"])):
        print(f"| {kind} | {one['deeds']} | {one['deeds'] - one['new']} | {one['new']} | {one['kept']} | {one['late']} | {one['later']} | {one['lost']} | {share(one['lost'] + one['later'], one['new'])} |")
    if seconds:
        print(f"\nlate by {seconds[len(seconds) // 2]:.0f} s in the middle, nine in ten within {seconds[len(seconds) * 9 // 10]:.0f} s")
    print("\n| where people were | thoughts | asked | new | lost |\n|---|---:|---:|---:|---:|")
    for place in with_me.KINDS:
        its = [step for step in found if step["where"] == place]
        rows = [(n, kind, words, new) for n, kind, words, new in all_deeds if found[n]["where"] == place]
        part = judge(found, rows, kept)[0]["all"]
        # A deed is held against every asked thought behind it, wherever people were then.
        gone = sum(1 for row in rows if row[3] and outcome(found, all_deeds, kept, row) in ("lost", "later"))
        print(f"| {place} | {len(its)} | {sum(step['id'] in kept for step in its)} | {part['new']} | {gone} |")
    looked = [n for n, kind, _, new in all_deeds if new and outcome(found, all_deeds, kept, (n, kind, _, new)) in ("lost", "later")]
    seen = sum(bool(why.DIFFERENT.search(found[n]["page"])) for n in looked)
    print(f"\nof the {len(looked)} lost, the page told in {seen} of something different to see")
    # What began by a change and is asked stays asked; the dice choose which of the clock's are.
    clocks = [step["id"] for step in found if step["cause"] == "clock"]
    stays, many, draw = kept - set(clocks), sum(name in kept for name in clocks), random.Random(1)
    draws = [stays | set(draw.sample(clocks, many)) for _ in range(DRAWS)]
    print(f"of {len(clocks)} thoughts the clock began {many} are asked, of {len(found) - len(clocks)} others {sum(step['id'] in stays for step in found)}\n\n| | new | lost | of 100 | bar | as many of the clock's out at random lose, of 100 | |\n|---|---:|---:|---:|---:|---:|---|")
    does = {n for n, one in enumerate(all_deeds) if one[1] not in ("a note", "a feeling that shows")}
    halves = {("what was carried out" if began is not None else "what it wished to do"): does if began is None else {n for n in does if (found[all_deeds[n][0]]["id"], all_deeds[n][1]) in began},
              "what was noted": {n for n, one in enumerate(all_deeds) if one[1] == "a note"}, "feelings that showed": {n for n, one in enumerate(all_deeds) if one[1] == "a feeling that shows"}}
    said = {}
    for name, its in halves.items():
        # What isn't in this half is left out as news, and still counts as said again behind it.
        deeds_ = [(n, kind, words, new and m in its) for m, (n, kind, words, new) in enumerate(all_deeds)]
        one = judge(found, deeds_, kept)[0]
        new, gone = one["all"]["new"], lost(one)
        chance = sorted(lost(judge(found, deeds_, some)[0]) for some in draws)
        middle = chance[DRAWS // 2]
        lucky = not middle or middle < 2 * gone or gone >= chance[DRAWS // 20]
        said[name] = "no bar" if name.startswith("feelings") else "too few" if new < 40 else "held" if gone * 20 <= new and not lucky else "MISSED: lost" if gone * 20 > new else "MISSED: no better than luck"
        print(f"| {name} | {new} | {gone} | {share(gone, new)} | 5 | {share(middle, new)} | **{said[name]}** |")
    return said


def outcome(found, all_deeds, kept, row):
    key = id(all_deeds), id(kept), len(kept)
    if outcome.of != key:
        outcome.of, outcome.by = key, {}
        holds = [step["id"] in kept for step in found]
        those = collections.defaultdict(list)
        for n, kind, its, _ in all_deeds:
            if holds[n]:
                those[kind].append((n, its))
        for n, kind, its, _ in all_deeds:
            how = "kept" if holds[n] else next(("late" if found[m]["at"] - found[n]["at"] <= MINUTE else "later" for m, other in those[kind] if m > n and found[m]["at"] - found[n]["at"] <= TEN_MIN and same(kind, its, other)), "lost")
            outcome.by[n, kind, its] = how
    return outcome.by[row[0], row[1], row[2]]


outcome.of = None


def test():
    word = lambda n: "".join(chr(97 + int(digit)) for digit in str(n))  # noqa: E731
    record = lambda mood="still", *acts: f"seeing: x\nthe mood: {mood}\nthought: a cup\nactions:" + ("".join(f"\n- {act}" for act in acts) or " none")  # noqa: E731
    assert deeds(record("curious, small", "act: nod", 'light: warm {"seconds": 60}', "note: today: a cup came"), True) == [("a feeling that shows", "curious"), ("a move", "nod"), ("a light", "warm"), ("a note", "today: a cup came")]
    assert [kind for kind, _ in deeds(record("curious", "act: nod", "talk: a cup"), False)] == ["a feeling that shows", "a remark"] and deeds(record("still"), True) == [] and deeds("**The mood:** Happy, big\nactions: none", True) == [("a feeling that shows", "Happy")]
    # An age, a counter, a face's number and its own last thought are no other fact; that somebody is there, or stuffy air, is.
    base = {"here": {"someone": True, "since_us": 5}, "people": [{"id": "v-1", "near": True, "seen_ms_ago": 40}], "air": {"feel": "fine", "co2": 700}, "signals": {"mind": {"chose": [{"what": "nod"}]}}}
    other = json.loads(json.dumps(base).replace("40", "90").replace("v-1", "v-2").replace("700", "701").replace("nod", "tilt"))
    assert facts(base) == facts(other) != facts({**base, "air": {"feel": "stuffy"}}) and facts(base) != facts({**base, "here": {"someone": False}}) and facts(base) != facts({**base, "people": []})

    def day(each):
        rows = []
        for n, (page, world, text) in enumerate(each):
            about = {"by": "stream", "id": f"s-{n}", "at_ms": 1_000 + n * 5_000}
            rows += [{**about, "what": "facts", "words": {"world": world}}, {**about, "what": "asked", "facts": {"round": 1, "cause": "clock"}, "words": {"messages": [{"role": "user", "content": page}]}}, {**about, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": text}}]
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
            return steps(folder, 0, 10**13)
    event = "Events since the last moment:\n  - 0 s ago: arrived (f1)\n"
    line = 'Heard since the last moment:\n  - {"words": "a cup"}\n'
    found = day([("", base, record()), ("", other, record()), (event, base, record()), (event.replace("arrived", "talking"), base, record()), (line, base, record()), (line.replace("a cup", ""), base, record()), ("", {"here": {"someone": False}}, record()), ("", {"here": {"someone": False}}, record())])
    kept, by = stand_in(found)
    assert kept == {"s-0", "s-2", "s-4", "s-6"} and by == {"the first": 1, "an event": 1, "a line with words": 1, "a fact that differs": 1}, (kept, by)
    # A note in a thought that isn't asked: said by an asked one 10 s later it is late, 5 min later it is later, else lost. The same again is no loss.
    note = lambda n: record("still", f"note: today: {word(n)}q {word(n)}w {word(n)}e")  # noqa: E731
    notes = [note(1), record(), note(1), note(2)] + [record()] * 60 + [note(2), note(3), note(3)]
    found = day([("", base, text) for text in notes])
    table, seconds = judge(found, news(found), {"s-2", "s-64"})
    assert dict(table["all"]) == {"deeds": 6, "new": 3, "late": 1, "later": 1, "lost": 1} and seconds == [10.0], (table, seconds)
    # Three gates (Reviewer 5): one that knows where something new comes, one that throws dice, one that is blind to what the clock's thoughts see. Only the first passes.
    def mixed(n):
        return {"id": f"s-{n}", "at": n * 5_000, "cause": "change" if n % 10 == 0 else "clock", "page": "", "facts": "", "where": "nobody", "thought": frozenset(), "deeds": [("a note", f"today: {word(n)}q {word(n)}w {word(n)}e")] if n % 5 == 0 else []}
    many = [mixed(n) for n in range(800)]
    knows, blind, dice = {f"s-{n}" for n in range(0, 800, 5)}, {f"s-{n}" for n in range(0, 800, 10)}, random.Random(3)
    assert tell(many, knows)["what was noted"] == "held"
    assert tell(many, blind)["what was noted"].startswith("MISSED") and tell(many, {name for name in (one["id"] for one in many) if dice.random() < 0.5})["what was noted"].startswith("MISSED")
    assert tell(many[:150], knows)["what was noted"] == "too few" and tell(many, {one["id"] for one in many})["what was noted"] == "MISSED: no better than luck", "a gate that leaves nothing out saves nothing"
    # A wish that never began is in nobody's sight; one that did is.
    told = [(1, "act/request", {"id": "s-1-0", "from": "thought", "action": {"kind": "act", "what": "nod"}}), (2, "act/progress", {"id": "s-1-0", "status": "started"}), (1, "act/request", {"id": "s-12-0", "from": "thought", "action": {"kind": "light", "what": "warm"}}), (2, "act/progress", {"id": "s-12-0", "status": "dropped"}),
            (1, "voice/line", {"ask": "v-1"}), (3, "mind/decision", {"cause": "moment", "cause_id": "s-3-1", "said": True, "says": ["v-1"]}), (1, "act/request", {"id": "s-4-feel", "from": "thought", "action": {"kind": "feel", "what": "curious"}})]
    assert carried(told) == {("s-1", "a move"), ("s-3", "a remark"), ("s-4", "a feeling that shows")}, carried(told)
    for one in many:
        one["deeds"] = [("a move", f"{word(int(one['id'][2:]))}")] if one["deeds"] else []
    assert tell(many, knows, began={(one["id"], "a move") for one in many[:400]})["what was carried out"] == "held"
    # All its moves lost and every feeling kept: the feelings don't hide it.
    moody = [{**one, "deeds": [("a move", word(n))] if n % 15 == 7 else [("a feeling that shows", word(n))]} for n, one in enumerate(many)]
    said = tell(moody, {one["id"] for n, one in enumerate(moody) if n % 15 != 7}, began={(one["id"], kind) for one in moody for kind, _ in one["deeds"]})
    assert said["what was carried out"] == "MISSED: lost" and said["feelings that showed"] == "no bar", said
    # A note of before the time asked for is none that's new in it.
    again = day([("", base, note(1))] + [("", base, record())] * 5 + [("", base, note(1)), ("", base, note(2))])
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        tell(again, {"s-0"}, None, again[3]["at"])
    assert "5 whole thoughts" in out.getvalue() and "| a note | 2 | 1 | 1 | 0 | 0 | 0 | 1 | 100 |" in out.getvalue(), out.getvalue()
    # A call is stood in for by the first thought behind it, never by the one before; one with none within 15 s is said.
    assert called_at(many, [0, 1, 4_000, 5_000, 10_001, 10**9]) == ({"s-0", "s-1", "s-3"}, [0, 0, 1_000, 4_999, 4_999], 1)
    # What an answer rests on: a key that one thought alone held. Not what somebody said, nor what isn't on the page, nor what a tool brought.
    blank = {"sees": frozenset(), "heard": frozenset(), "holds": frozenset(), "deeds": [], "told": frozenset()}
    those = [{**blank, "id": f"s-{n}", "at": n * 5_000} for n in range(100)]
    those[10] = {**those[10], "holds": sees.bag("a key and a cup")}
    those[20] = {**those[20], "holds": sees.bag("a cup"), "heard": spoken('Heard since the last moment:\n  - {"words": "my wallet"}\n')}
    assert spoken('- {"words": "a \\"red\\" key", "called": 1}') == sees.bag("a red key")
    those[5] = {**those[5], "holds": sees.bag("wallet")}
    those[60] = {**those[60], "told": sees.bag("a key"), "deeds": [("a remark", "the key")]}
    those[61] = {**those[61], "told": sees.bag("a key"), "sees": sees.bag("key"), "deeds": [("a remark", "the key")]}
    ask = lambda words, page="key cup wallet", brought="": (400_000, sees.bag(words), sees.bag(page), sees.bag(brought))  # noqa: E731
    said = [ask("your key"), ask("your cup"), ask("your wallet"), ask("your key", "cup"), ask("your key", brought="key")]
    everybody = {one["id"] for one in those}
    assert tell_rests(those, said, everybody, 0)[1] == {"a remark": [2, 0], "an answer": [5, 0], "all": [7, 0]}
    assert tell_rests(those, said, everybody - {"s-10"}, 0)[1] == {"a remark": [2, 1], "an answer": [5, 1], "all": [7, 2]}
    assert tell_rests(those, said, everybody - {"s-10", "s-60"}, 0)[1]["a remark"] == [1, 0], "what a thought left out did itself stands in the tables above"
    assert tell_rests(those, said, everybody - {"s-10"}, 100_000)[1]["all"] == [7, 0], "what was held before the time asked for is there for every gate"
    # Each of 100 things is held by one thought, and answered by later. A gate that keeps those holds; one that keeps the others, and dice, don't.
    things = [{**blank, "id": f"s-{n}", "at": n * 5_000, "holds": frozenset([f"thing{word(n)}"]) if n % 5 == 0 else frozenset()} for n in range(500)]
    asks = [(n * 5_000 + 60_000, frozenset([f"thing{word(n)}"]), frozenset([f"thing{word(n)}"]), frozenset()) for n in range(0, 480, 5)]
    good = {one["id"] for n, one in enumerate(things) if n % 5 == 0}
    assert tell_rests(things, asks, good, 0)[0] == "held" and tell_rests(things, asks, {one["id"] for one in things} - good, 0)[0].startswith("MISSED")
    assert tell_rests(things, asks, set(random.Random(4).sample([one["id"] for one in things], 250)), 0)[0].startswith("MISSED") and tell_rests(things, asks[:20], good, 0)[0] == "too few"
    lines = [{"what": "asked", "by": "mind", "id": "d-1", "at_ms": 5, "facts": {"cause": "line"}, "words": {"messages": [{"role": "system", "content": "a key"}, {"role": "assistant", "content": "a cup"}]}},
             {"what": "result", "by": "mind", "id": "d-1", "at_ms": 6, "facts": {"cause": "line"}, "words": {"result": {"text": "a dog"}}}, {"what": "ended", "by": "mind", "id": "d-1", "at_ms": 7, "facts": {"cause": "line"}, "words": {"sent": "Your key."}}]
    lines += [{**row, "id": "d-2", "facts": {"cause": "moment"}} for row in lines]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, lines)))
        assert answers(folder, 0, 10) == [(5, sees.bag("key"), sees.bag("key"), sees.bag("text dog"))]
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default=datetime.datetime.now(with_me.ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--kept")
    given.add_argument("--at")
    given.add_argument("--bus", nargs="+")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000)
    begin = ms(given.begin)
    found = steps(given.record, begin - HOUR, ms(given.to))
    if sum(step["at"] >= begin for step in found) < 2:
        sys.exit(f"NOTHING READ from {given.begin} to {given.to}: is it the record of the memory the lamp was on?")
    lost_remarks.real_talk.WANTED = ("act/request", "act/progress", "mind/decision", "voice/line")
    began = carried([row for file in given.bus for row in lost_remarks.real_talk.rows(file) if begin - HOUR <= row[0] < ms(given.to) + MINUTE]) if given.bus else None
    said = answers(given.record, begin, ms(given.to))
    if given.at:
        times = [int(one) if one.isdigit() else ms(one) for one in open(given.at).read().split()]
        inside = [at for at in times if begin <= at < ms(given.to)]
        kept, waits, none = called_at([step for step in found if step["at"] >= begin], inside)
        if not kept:
            sys.exit(f"none of the {len(times)} times has a whole thought within 15 s behind it")
        print(f"{len(inside)} calls from {given.begin} to {given.to} ({len(times) - len(inside)} outside), {len(kept)} thoughts stand in for them, begun {waits[len(waits) // 2] / 1000:.1f} s behind in the middle; {none} calls had none within 15 s, and what they'd have found isn't known\n")
        # The hour before is read for what it held, and is nobody's saving.
        tell(found, kept, None, begin, began)
        tell_rests(found, said, kept, begin)
        return None
    if not given.kept:
        kept, _ = stand_in(found)
        by = stand_in([step for step in found if step["at"] >= begin])[1]
        tell(found, kept, by, begin, began)
        tell_rests(found, said, kept, begin)
        return None
    kept = set(open(given.kept).read().split())
    known = sum(step["id"] in kept for step in found if step["at"] >= begin)
    if not known:
        sys.exit(f"none of the {len(kept)} ids in {os.path.basename(given.kept)} is a whole thought of that time")
    tell(found, kept, None, begin, began)
    tell_rests(found, said, kept, begin)
    return None


if __name__ == "__main__":
    main()
