#!/usr/bin/env python3
"""The thinking asks only when something has changed (the product owner, 30 Dec: "less work, but deliver the exact same result"). Is the result the same? A replay over a day's record: of what came of its thoughts, how much lies in thoughts that would no longer be asked? No model is asked.

    same_result.py RECORD --day 2026-12-30 --from 08:02 --to 10:20 [--kept FILE | --times FILE] [--bus FILE...]        RECORD: the folder with `day.*.jsonl`; --kept: the ids of the thoughts that would be asked, one a line; --times: the times at which a design would have called, one a line, HH:MM:SS or ms since 1970, what stands behind it is why; or what `pai-thought replay` prints, as it is
    same_result.py --test

Prints counts and seconds, never a word. **Without `--kept` a stand-in for the gate is taken, the PM's three (8211086906 on #13196):** an event that says something, a line with words, a fact of the world that differs from the last asked thought's. It knows no picture, so it loses what only the eyes had.

**What came of a thought** is what somebody could notice or what stays: a remark, a move, a light, a feeling that shows, a skill or a search, a note for the day. Its inner thought is none: whoever is asked less often can't have as many. Of a thought that wasn't asked what it wants to do only what `record::only_thinks` lets out counts.
**New** is what isn't alike (`what_it_sees.alike`) to one of its kind in the ten minutes before; a note is held against an hour. The same note once more is no loss.
**Late** is what a thought that would be asked says within a minute behind it; **lost** is all else, with how much of that comes later still.

**Carried out,** with `--bus` (act/request act/progress mind/decision voice/line): a remark that was said, a move, a light or a skill that began. A wish that never came to anything isn't missed by anybody (Reviewer 5, 8211171927).

**Bars, set on 30 Dec, 12:31, before this read anything:** at most 1 in 20 of the new lost, of what was carried out and of what was noted, each by itself; *and* as many thoughts taken out at random lose at least twice as much. Fewer than 40 new ones: too few to say.
**The dice throw among the clock's thoughts alone,** as many as the gate leaves out of them (Reviewer 5): over all of them a gate that is blind to every fact would win by its events, as most comes of a thought that a line or somebody's coming began.
**Feelings stand in a row of their own, without a bar** (Reviewer 5, 8211510908): one shows with nearly every new thing, in one word, and with them in it a gate that lost all twelve moves was "held". And a gate has to lose less than 95 of 100 draws as well as less than half their middle: one that throws dice and leaves out little passed now and then.
**`--times`, a design on paper** (the PM, 8218123857 on #13196): a call stands for the first whole thought that began then or up to 15 s later, as that one was told all the call would have been. It saw up to those seconds more, so this is kind to the design; how many is printed. A call with no thought behind it can't be judged, and is counted.
**What it said by one** (Reviewer 5's sentence: a thought was worth it if the lamp later says or answers by what it was the first to hold): of each thing the lamp said, the words that a thought of the hour before had put down as seen, heard or of the people there, and that nobody had spoken to it or near it. It rests on a missing thought if of one such word no asked thought had put it down by then. The same bar as above. *Too many rather than too few:* the talk has a look of its own, and may have found the word by itself. What it *did* by one can't be told: a nod names no ground.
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
STANDS_FOR = 15_000
SENSED = ("seeing", "listening", "the people")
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


def heard(page):
    return sees.bag(" ".join(re.findall(r'"words": ?"((?:[^"\\]|\\.)*)"', page)))


def steps(folder, since, until, talk=None):
    """The whole thoughts. Into `talk` go (ms, what the lamp said or None, the words somebody said, what it was said for)."""
    parts, worlds, asked, out = {}, {}, {}, []
    for row in with_me.rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") == "talker" and talk is not None and since <= (row.get("at_ms") or 0) < until:
            about = row.get("facts") or {}
            if what == "ended" and about.get("said") is True:
                talk.append((row["at_ms"], sees.bag(with_me.of(row, "words", "sent") or ""), frozenset(), about.get("cause_id") if about.get("cause") == "moment" else None))
            elif what == "asked" and about.get("cause") == "line":
                its = [one for one in with_me.of(row, "words", "messages") or [] if one.get("role") == "user"]
                talk.append((row["at_ms"], None, sees.bag((with_me.told(its[-1].get("content"), parts) or "") if its else ""), None))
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
                out.append({"id": name, "at": at, "cause": cause, "page": page, "facts": facts(world), "where": with_me.where(world), "deeds": deeds(text, why.ONLY_THINKS not in page), "thought": sees.bag(sees.field(text, "thought")),
                            "over": row["at_ms"], "sensed": sees.bag(" ".join(sees.field(text, name) for name in SENSED)), "heard": heard(why.section(page, "Heard since the last moment"))})
    return sorted(out, key=lambda one: one["at"])


def called(found, times):
    """(the ids of the thoughts the calls stand for, how many calls stand for none, seconds from each other call to its thought)."""
    begins, kept, none, waits = [one["at"] for one in found], set(), 0, []
    for at in times:
        n = bisect.bisect_left(begins, at)
        if n == len(begins) or begins[n] - at > STANDS_FOR:
            none += 1
            continue
        kept.add(found[n]["id"])
        waits.append((begins[n] - at) / 1000)
    return kept, none, sorted(waits)


def calls(lines, ms):
    """[(ms, why)] of a list of times: "15:51:07 turned", "1798620667000", or a line of `pai-thought replay`, whose last one is its sum and no call."""
    out = []
    for line in filter(None, map(str.strip, lines)):
        if line.startswith("{"):
            one = json.loads(line)
            if isinstance(one.get("at"), int) and isinstance(one.get("by"), str):
                out.append((one["at"], one["by"]))
            continue
        first, _, why = line.partition(" ")
        out.append((int(first) if first.isdigit() else ms(first), why.strip() or "not told"))
    return sorted(out)


def by_reason(found, given, began):
    """What each reason's calls stand for, and what of that is new: whether a reason could go. `given`: (ms, why)."""
    begins, whose = [one["at"] for one in found], collections.defaultdict(set)
    many, stands = collections.Counter(why for _, why in given), collections.defaultdict(set)
    for at, why in given:
        n = bisect.bisect_left(begins, at)
        if n < len(begins) and begins[n] - at <= STANDS_FOR:
            whose[n].add(why)
            stands[why].add(n)
    new, does = collections.defaultdict(int), collections.defaultdict(int)
    for n, kind, _, is_new in news(found):
        if is_new and kind != "a feeling that shows":
            new[n] += 1
            does[n] += kind != "a note" and (began is None or (found[n]["id"], kind) in began)
    print("\n| the call began by | calls | stand for, thoughts | of which brought something new | carried out, new | new, and by no other reason's call |\n|---|---:|---:|---:|---:|---:|")
    out = {}
    for why, n in many.most_common():
        its = stands[why]
        out[why] = n, len(its), sum(new[one] > 0 for one in its), sum(does[one] for one in its), sum(new[one] > 0 and whose[one] == {why} for one in its)
        print(f"| {why} | " + " | ".join(map(str, out[why])) + " |")
    others = [one for one in range(len(found)) if one not in whose]
    print(f"| *no call* | – | {len(others)} | {sum(new[one] > 0 for one in others)} | {sum(does[one] for one in others)} | |\n")
    return out


def with_before(found, kept, begin):
    """A design is asked about from `begin` on: what the lamp had thought by then it had, whatever the design (Reviewer 5, 8218379154 on #13196)."""
    return kept | {one["id"] for one in found if one["at"] < begin}


def grounds(found, talk, since):
    """Of each thing it said from `since` on, by words a thought had put down and nobody had spoken: ([for each such word the thoughts that had it by then], the thought it was said for)."""
    spoken = sorted([(at, words) for at, _, words, _ in talk if words] + [(one["at"], one["heard"]) for one in found if one["heard"]], key=lambda one: one[0])
    out = []
    for at, said, _, cause in talk:
        if not said or at < since:
            continue
        words = said - frozenset().union(*(its for when, its in spoken if at - HOUR <= when <= at))
        those = [[one["id"] for one in found if at - HOUR <= one["over"] <= at and word in one["sensed"]] for word in sorted(words)]
        those = [ids for ids in those if ids]
        if those:
            out.append((those, lost_remarks.step(cause) if cause else None))
    return out


def rests(those, kept):
    """How many of the things said rest on a thought that isn't asked. One said for a thought that isn't asked is lost already, as a remark."""
    return sum(any(not kept.intersection(ids) for ids in words) for words, cause in those if cause is None or cause in kept or not cause)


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


def tell(found, kept, by=None, since=0, began=None, talk=()):
    all_deeds, those = news(found), grounds(found, talk, since) if talk else []
    # Read from an hour before, so that what it had noted by then isn't new; counted from `since` on.
    before = sum(step["at"] < since for step in found)
    found, all_deeds = found[before:], [(n - before, *one) for n, *one in all_deeds if n >= before]
    table, seconds = judge(found, all_deeds, kept)
    many = sum(step["id"] in kept for step in found)
    hours = (found[-1]["at"] - found[0]["at"]) / HOUR or 1
    share = lambda n, of: f"{100 * n / of:.0f}" if of else "–"  # noqa: E731
    print(f"{len(found)} whole thoughts in {hours:.2f} h, {many} would be asked, {len(found) - many} not: {share(len(found) - many, len(found))} of 100 fewer")
    brings = {found[n]["id"] for n, kind, _, new in all_deeds if new and kind != "a feeling that shows"}
    print(f"of the {many} asked {sum(name in kept for name in brings)} brought something new, a feeling not counted; of the {len(found) - many} others {sum(name not in kept for name in brings)}")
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
    if those:
        gone, chance = rests(those, kept), sorted(rests(those, some) for some in draws)
        middle = chance[DRAWS // 2]
        lucky = not middle or middle < 2 * gone or gone >= chance[DRAWS // 20]
        said["what it said by one"] = how = "too few" if len(those) < 40 else "MISSED: lost" if gone * 20 > len(those) else "MISSED: no better than luck" if lucky else "held"
        print(f"| what it said by one | {len(those)} | {gone} | {share(gone, len(those))} | 5 | {share(middle, len(those))} | **{how}** |")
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
    # A design's times: a call stands for the next thought within 15 s, two may stand for one, and one with none behind it is told.
    assert called([{"id": n, "at": at} for n, at in (("a", 10_000), ("b", 14_000), ("c", 60_000))], [10_000, 10_001, 12_000, 30_000, 50_000, 61_000]) == ({"a", "b", "c"}, 2, [0.0, 2.0, 3.999, 10.0])
    given = calls(["15:51:07 turned to it", "", '{"at": 1000, "by": "touch", "events": ["touch"]}', '{"by": {"touch": {"n": 1}}, "thoughts": 1}', "500"], lambda clock: 2_000 if clock == "15:51:07" else None)
    assert given == [(500, "not told"), (1_000, "touch"), (2_000, "turned to it")], given
    # Two reasons for one thought, one for another; what the third did nobody would have called for.
    three = [{"id": f"t-{n}", "at": at, "deeds": deeds} for n, (at, deeds) in enumerate(((10_000, [("a move", "nod")]), (60_000, [("a note", "today: a red cup came")]), (90_000, [("a note", "today: rain on the window")])))]
    assert by_reason(three, [(9_000, "touch"), (9_500, "the air"), (59_000, "the air"), (200_000, "the air")], {("t-0", "a move")}) == {"the air": (3, 2, 2, 1, 1), "touch": (1, 1, 1, 1, 0)}
    # It says "cup": the first thought alone saw one, and nobody spoke of it. "Rain" somebody had said, "moon" no thought had.
    saw = lambda name, at, *words: {"id": name, "at": at, "over": at + 1_000, "sensed": frozenset(words), "heard": frozenset()}  # noqa: E731
    seen = [saw("a", 0, "cup", "rain"), saw("b", 10_000, "lamp"), saw("c", 30_000, "cup")]
    talk = [(15_000, None, frozenset({"rain"}), None), (20_000, frozenset({"cup", "rain", "moon"}), frozenset(), None), (40_000, frozenset({"cup"}), frozenset(), "b-1"), (45_000, frozenset({"rain"}), frozenset(), None)]
    assert grounds(seen, talk, 0) == [([["a"]], None), ([["a", "c"]], "b")] and len(grounds(seen, talk, 30_000)) == 1
    assert [rests(grounds(seen, talk, 0), kept) for kept in ({"a", "b"}, {"b", "c"}, {"b"}, {"c"})] == [0, 1, 2, 1]
    # A call for every thought loses nothing, also of what it had seen before the time asked about; as many calls as before, and that is still missed by a design without them.
    day_ = [{**saw(f"s-{n}", n * 60_000, *([word(n) + "cup"] if n % 2 else [])), "cause": "clock", "page": "", "facts": "", "where": "nobody", "deeds": [], "thought": frozenset()} for n in range(180)]
    its = [(one["at"] + 40 * 60_000, next(iter(one["sensed"])), one["at"]) for one in day_ if one["sensed"]]
    talk, begin = [(at, frozenset({name}), frozenset(), None) for at, name, _ in its], 60 * 60_000
    whole, half = (with_before(day_, called(day_, [one["at"] for one in day_[60::step]])[0], begin) for step in (1, 2))
    those = grounds(day_, talk, begin)
    assert rests(those, whole) == 0 and rests(those, half) == sum(begin <= seen_ for *_, seen_ in its) > 40 and tell(day_, whole, None, begin, None, talk)["what it said by one"] == "MISSED: no better than luck", "nothing is left out, so nothing is saved"
    # In a record: what was seen, what was heard in a thought's page, and what the talk was asked and said.
    page = 'Heard since the last moment:\n  - {"words": "a \\"cup\\" of tea"}\n'
    about = {"by": "talker", "id": "d-1", "at_ms": 9_000}
    with tempfile.TemporaryDirectory() as folder:
        rows = [{"by": "stream", "id": "s-1", "at_ms": 1_000, "what": "asked", "facts": {"round": 1, "cause": "clock"}, "words": {"messages": [{"role": "user", "content": page}]}}, {"by": "stream", "id": "s-1", "at_ms": 2_000, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": "seeing: a red kettle\nthe people: nobody\nactions: none"}},
                {**about, "what": "asked", "facts": {"cause": "line", "cause_id": "h-1"}, "words": {"messages": [{"role": "user", "content": "what stands there?"}]}}, {**about, "what": "ended", "facts": {"cause": "line", "cause_id": "h-1", "said": True}, "words": {"sent": "A red kettle, for tea!"}}]
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        told = []
        those = steps(folder, 0, 10**13, told)
        assert {"cup", "tea"} <= those[0]["heard"] and grounds(those, told, 0) == [([["s-1"], ["s-1"]], None)], (those, told, grounds(those, told, 0))
    # A note of before the time asked for is none that's new in it.
    again = day([("", base, note(1))] + [("", base, record())] * 5 + [("", base, note(1)), ("", base, note(2))])
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        tell(again, {"s-0"}, None, again[3]["at"])
    assert "5 whole thoughts" in out.getvalue() and "| a note | 2 | 1 | 1 | 0 | 0 | 0 | 1 | 100 |" in out.getvalue(), out.getvalue()
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default=datetime.datetime.now(with_me.ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--kept")
    given.add_argument("--times")
    given.add_argument("--bus", nargs="+")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000)
    begin = ms(given.begin)
    talk = []
    found = steps(given.record, begin - HOUR, ms(given.to), talk)
    talk.sort(key=lambda one: one[0])
    if sum(step["at"] >= begin for step in found) < 2:
        sys.exit(f"NOTHING READ from {given.begin} to {given.to}: is it the record of the memory the lamp was on?")
    lost_remarks.real_talk.WANTED = ("act/request", "act/progress", "mind/decision", "voice/line")
    began = carried([row for file in given.bus for row in lost_remarks.real_talk.rows(file) if begin - HOUR <= row[0] < ms(given.to) + MINUTE]) if given.bus else None
    if given.times:
        given_calls = calls(open(given.times), ms)
        inside = [one for one in given_calls if begin <= one[0] < ms(given.to)]
        times = [at for at, _ in inside]
        kept, none, waits = called(found, times)
        if not kept:
            sys.exit(f"none of the {len(given_calls)} times in {os.path.basename(given.times)} lies up to 15 s before a whole thought of that time")
        print(f"{len(times)} calls between {given.begin} and {given.to}; {len(waits)} stand for {len(kept)} thoughts, {none} for none: nothing is known of those. The thought began {waits[len(waits) // 2]:.1f} s behind its call in the middle, nine in ten within {waits[len(waits) * 9 // 10]:.1f} s\n")
        by_reason([one for one in found if one["at"] >= begin], inside, began)
        return tell(found, with_before(found, kept, begin), None, begin, began, talk)
    if not given.kept:
        kept, _ = stand_in(found)
        by = stand_in([step for step in found if step["at"] >= begin])[1]
        return tell(found, kept, by, begin, began, talk)
    kept = set(open(given.kept).read().split())
    known = sum(step["id"] in kept for step in found if step["at"] >= begin)
    if not known:
        sys.exit(f"none of the {len(kept)} ids in {os.path.basename(given.kept)} is a whole thought of that time")
    return tell(found, with_before(found, kept, begin), None, begin, began, talk)


if __name__ == "__main__":
    main()
