#!/usr/bin/env python3
"""Somebody says something to the lamp. How long until it does anything about it that they can see or hear: its first move, light or word? Row Qwen of #13122.

    python3 -B first_of_all.py [--from HH:MM] [--to HH:MM] RUN...      RUN as slow.py reads it: a folder with bus.jsonl(.gz), or a file of the record
    python3 -B first_of_all.py --test

By the PM's ruling of 29 Dec, 10:54 (#13080): from the end of their words to its first move or word, **nine of ten within two seconds**; a thought that nobody waits for may take its time.

A line counts once it is known for good that it was for the lamp. From its last sound until 15 s after, or until the next line for the lamp:
- *a word*: the first sound of what its voice says about it
- *a move*, *a light*: the first that the body or the ring begins, asked by the thinking or by the talk. The head that looks up at its name, before the words are over, isn't among them: that is a reflex, and
  has a row of its own
- *what was under way* as their words ended, and began while they spoke, counts for nothing: it was about something else, or nobody can say
Beside it: how often each was first, and the same with the words alone, which is what row 2 counts.

Beside it, by the PM's word of 12:24 and without a bar: **until its head is on them,** by the look that the reflex asked for that very line (`act/request` from `attention`, its `line`) and that the body did. "On them already" is before
their words were over. It says "I heard you" and not what it does about it.

**Bar: 9 of 10 within two seconds, not shown under 30 lines.** Lines with nothing at all in 15 s count as missed: whoever waits, waits.
**Where the seconds go** (added after the first run, 29 Dec: 8 of 31 within two seconds, the first move after 3.4 s in the middle): for each line whose first move or light the thinking asked for, in the order they lie in
- *heard*: from its last sound until the line is over and read (`hearing/line`, final)
- *waits*: until the thought that moved was begun. A thought under way isn't cut, so the next one waits for it
- *thinks*: until it asked for the move. That is what acting first is for (`baf1eca0fd`)
- *begins*: until the body or the ring began
Set before that run: the longest in the middle is where the next mend goes. If it is *waits*, then a thought that nobody waits for holds up one that somebody does.
**Taken in too early** (added after twelve plays of `thought-acts-first`, one of them red): a line goes out before anybody has said whom it's for. A thought that begins by itself just then takes it in as anybody's, looks at ten
pictures and takes its time, and the next has nothing new to answer. How many of the lines for the lamp that befalls. *Set before that run: one in ten or more, and it has to be mended before the row can be green.*
**Read, 29 Dec 12:12, 57 lines:** 18 within two seconds. *thinks* is the longest, 2.3 s in the middle (*heard* 0.9, *waits* 0.5, *begins* 0.1), so acting first is the right mend; taken in too early 2 of 57.
**What it would bring** (reckoned, not measured): the same lines with *thinks* no longer than `ACTS_S`, what it took from a Mac on 29 Dec, nine in ten 0.8 and once 1.8. And the same with *heard*, or *waits*, at the best quarter
of what they are, so that one sees what comes next. A word that came sooner stays the first.
**Read, 29 Dec 12:32, the same 57:** 20 with acting first alone, 33 with no longer wait on top, 37 with the quickest hearing as well. So the wait comes next.
**What the wait is made of:** which thought behind the line moved, the first one or a later one. Behind a later one nothing stood in the way: the first had the words, and did nothing. And for the first: what was left of the thought
under way. *Set before the run:* if in more than half of the lines with a wait of a second and more it was a later thought, then it isn't the queue. Then it's what the thought about their words does, and a quicker
start mends nothing. If it was the first, a thought that nobody waits for is let go when somebody has said something to the lamp.
**Read, 29 Dec 12:48, and what it showed of the count itself:** of 14 lines that waited, 8 by a later thought, so by the rule above the queue stays. But of the 28 "first" thoughts most had begun before the words were over: their
moves were about something else, and had been counted as if they answered. **Since then only what is about these words counts:** the voice by the decision on this very line, a move of the thinking by a thought begun once the line was
over. The number of before stands beside it. So the parts and the split are of other lines now, and the rule is set anew, with what is known by then said openly (the first thought behind a line began 1.3 s after it in the middle):
a thought under way is let go for theirs if that, reckoned on top of acting first, brings five more of the 57 within two seconds. Else it isn't worth it.
**29 Dec, 17:10, played on the virtual lamp with Wednesday's build before that build has a day:** of twelve plays it left out four. A line with the lamp's name in it is settled at once, the record had the verdict in front of
the line, and then the line went uncounted. Mended.
**Read, 29 Dec 17:16:** on the real day that changed nothing: 58 lines in the morning as before, 81 until 14:53, as row 2 has. 5 of 81 within two seconds.
**29 Dec, 17:30 (Customize on #13122):** a yes that better words take back counted as a line that waited, and ended the wait of the line before it. The last word on a line holds now, and how many were taken back stands above the table.
**Read, 29 Dec 17:29, 71 lines, 5 within two seconds:** in 31 the thinking moved about their words. So however quick it gets, it can't be the first in the other 40, and with all that is reckoned above 17 of 71 are in time. *Hence the last
table, set before its run:* what the row is once the voice comes sooner too. If two seconds sooner isn't nine of ten either, no mend of speed alone makes this row green, and the PM is told so.
It prints counts and seconds: no word, name, place, line id or time of day."""
import argparse
import collections
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bisect
import datetime
import json
import tempfile

import slow as S

WITHIN, LONGEST = 2_000, 15_000
ANEW = 30_000        # ms: no message is told this much later than it was stamped, and no lamp is up again so soon
ASKED_BY = ("thought", "talk")
S.WANTED += ("act/request", "thought/step")
PARTS = ("heard", "waits", "thinks", "begins")
ACTS_S = 600
SOONER = (0, 500, 1_000, 1_500, 2_000)


def boots(told):
    """The record cut where the lamp began anew: its clock starts from nothing there, and ids may come again (the power cut of 29 Dec, 10:04)."""
    told = sorted(told, key=lambda one: one[0])
    began = [(n, at - body["at_us"] / 1000) for n, (at, topic, body) in enumerate(told) if topic in ("call/verdict", "act/progress") and body.get("at_us")]
    parts, since, new = [], 0, 0
    for k in range(1, len(began)):
        # By the next few and not by one: a verdict that is kept is told again as it was, with the stamp of then.
        before, behind = ([ms for _, ms in some] for some in (began[max(new, k - 5):k], began[k:k + 5]))
        if S.middle(behind) - S.middle(before) > ANEW and began[k][1] - S.middle(before) > ANEW:
            # Cut where it was silent longest: what has no stamp may come before the first that has one.
            cut = max(range(began[k - 1][0] + 1, began[k][0] + 1), key=lambda n: told[n][0] - told[n - 1][0])
            parts.append(told[since:cut])
            since, new = cut, k
    parts.append(told[since:])
    return parts


def firsts(told):
    return [one for part in boots(told) for one in of_one_boot(part)]


def of_one_boot(told):
    """Of each line for the lamp: when its words ended, and ms to the first word, move and light, None for one that didn't come."""
    clocks = [(at, at * 1000 - body["at_us"]) for at, topic, body in told if topic in ("call/verdict", "act/progress") and body.get("at_us")]
    times = [at for at, _ in clocks]

    def wall(us, near):
        here = bisect.bisect(times, near)
        some = sorted(clock for _, clock in clocks[max(0, here - 10):here + 10])
        return (us + some[len(some) // 2]) / 1000

    lines, asked_by, begun, asked, steps, early, looks, on_them, decided, known, whole = {}, {}, [], {}, {}, {}, {}, {}, {}, {}, {}
    for at, topic, body in told:
        if topic == "hearing/line" and body.get("final"):
            line = lines.setdefault(body["line"], {"end": None, "for_it": False, "over": at, "known": None})
            if line["end"] is None and body.get("sound") and body.get("opened", "person") != "typed" and clocks:
                line["end"] = wall(body["start_us"] + body["sound"]["for_ms"] * 1000, at)
        elif topic == "call/verdict" and not body.get("settled") and (body.get("called") or {}).get("open") and body.get("line"):
            early.setdefault(body["line"], at)
        elif topic == "call/verdict" and body.get("settled") and body.get("line"):
            # The last word on it holds: better words may take a yes back, and then nobody waited for the lamp.
            if (body.get("called") or {}).get("open"):
                known.setdefault(body["line"], early.get(body["line"], at))
            else:
                known.pop(body["line"], None)
                early.pop(body["line"], None)
        elif topic == "mind/decision" and body.get("cause") == "line":
            decided.setdefault(body["id"], set()).update([body["cause_id"], *(body.get("also") or [])])
        elif topic == "act/request" and body.get("id"):
            asked_by[body["id"]] = body.get("from")
            asked[body["id"]] = at, body.get("cause")
            of = ((body.get("action") or {}).get("args") or {}).get("line")
            if body.get("from") == "attention" and of:
                looks[body["id"]] = of
        elif topic == "thought/step" and body.get("at_us"):
            steps[body["id"]], whole[body["id"]] = wall(body["at_us"], at), at
        elif topic == "act/progress" and body.get("status") == "done" and body.get("id") in looks:
            on_them.setdefault(looks[body["id"]], wall(body["at_us"], at) if body.get("at_us") else at)
        elif topic == "act/progress" and body.get("status") == "started" and body.get("kind") in ("speech", "move", "light"):
            who = body.get("from") or asked_by.get(body.get("id"))
            if body["kind"] == "speech" or who in ASKED_BY:
                begun.append((wall(body["at_us"], at) if body.get("at_us") else at, body["kind"], body.get("id"), body.get("cause") or asked.get(body.get("id"), (0, None))[1]))
    begun.sort(key=lambda one: one[:2])
    # By name only now: a line with its name in it is settled at once, and the record may have that before the line itself.
    for name, at in known.items():
        if name in lines:
            lines[name].update(known=at, for_it=True)
    waits = sorted((line["end"], name) for name, line in lines.items() if line["end"] is not None and line["for_it"])
    out = []
    for n, (end, name) in enumerate(waits):
        until = min([end + LONGEST] + [at for at, _ in waits[n + 1:n + 2]])
        over = lines[name]["over"]

        def about(cause):
            return steps[cause] >= over if cause in steps else name in decided.get(cause, {cause})

        came = {kind: next((at - end for at, what, _, cause in begun if what == kind and end < at <= until and about(cause)), None) for kind in ("speech", "move", "light")}
        came["anything"] = next((at - end for at, _, _, _ in begun if end < at <= until), None)
        # Cut short by their next words before two seconds were over: nobody can say what it would have done.
        if until - end < WITHIN and not any(came.values()):
            continue
        seen = next(((at, of) for at, what, of, cause in begun if what != "speech" and end < at <= until and cause in steps and about(cause)), None)
        if seen and asked[seen[1]][1] in steps:
            marks = [end, lines[name]["over"], steps[asked[seen[1]][1]], asked[seen[1]][0], seen[0]]
            for k in range(1, len(marks)):
                marks[k] = min(max(marks[k], marks[k - 1]), marks[-1])
            came["parts"] = [b - a for a, b in zip(marks, marks[1:])]
            mover = steps[asked[seen[1]][1]]
            began_at = sorted(steps.values())
            came["before it was whole"] = asked[seen[1]][0] < whole[asked[seen[1]][1]]
            came["which"] = sum(over <= at <= mover for at in began_at)
        came["queue"] = next((at - over for at in sorted(steps.values()) if over <= at <= until), None)
        line = lines[name]
        came["too early"] = any(line["over"] <= at < line["known"] for at in steps.values())
        came["head"] = round(on_them[name] - end) if name in on_them and on_them[name] <= until else None
        came["end"] = end
        came["known"] = max(0, line["known"] - line["over"])
        out.append(came)
    return out


def taken_back(told):
    """How many lines were settled as the lamp's and in the end as somebody else's."""
    out = 0
    for part in boots(told):
        ever, last = set(), {}
        for _, topic, body in part:
            if topic == "call/verdict" and body.get("settled") and body.get("line"):
                last[body["line"]] = bool((body.get("called") or {}).get("open"))
                ever |= {body["line"]} if last[body["line"]] else set()
        out += sum(not last[name] for name in ever)
    return out


def show(whole):
    out = [{kind: one[kind] for kind in ("speech", "move", "light")} for one in whole]
    second = lambda ms: "–" if ms is None else f"{ms / 1000:.1f}"
    first = [min((ms for ms in one.values() if ms is not None), default=None) for one in out]
    print("| from the end of their words to | lines | came at all | in the middle, s | nine in ten, s | within 2 s |\n|---|---:|---:|---:|---:|---:|")
    for name, of in (("its first move, light or word", first), ("its first word", [one["speech"] for one in out]), ("its first move", [one["move"] for one in out]), ("its first light", [one["light"] for one in out])):
        had = [ms for ms in of if ms is not None]
        soon = sum(ms <= WITHIN for ms in had)
        print(f"| {name} | {len(of)} | {len(had)} | {second(S.middle(had) if had else None)} | {second(S.middle(had, 0.9) if had else None)} | {soon} ({100 * soon / max(len(of), 1):.0f} of 100) |")
    heads = [one["head"] for one in whole if one["head"] is not None]
    late = [ms for ms in heads if ms > 0]
    print(f"\nbeside it, no bar: its head was on them already as their words ended in {len(heads) - len(late)} of {len(whole)}, after them in {len(late)}"
          + (f" ({second(S.middle(late))} s in the middle, {second(S.middle(late, 0.9))} nine in ten)" if late else "") + f", not by a look of its own for that line in {len(whole) - len(heads)}")
    anything = [one["anything"] for one in whole]
    print(f"\nthe number of before, anything it did behind their words whatever it was about: {sum(ms is not None and ms <= WITHIN for ms in anything)} of {len(whole)} within two seconds")
    which = collections.Counter(min((ms, kind) for kind, ms in one.items() if ms is not None)[1] for one in out if any(ms is not None for ms in one.values()))
    print("\nfirst was: " + " · ".join(f"{kind} {n}" for kind, n in which.most_common()))
    parts = [one["parts"] for one in whole if one.get("parts")]
    if parts:
        print(f"\n| of {len(parts)} lines whose first move or light the thinking asked for | " + " | ".join(PARTS) + " |\n|---|" + "---:|" * len(PARTS))
        for name, of in (("in the middle, s", 0.5), ("nine in ten, s", 0.9)):
            print(f"| {name} | " + " | ".join(second(S.middle(list(some), of)) for some in zip(*parts)) + " |")
    if parts:
        rows = [one for one in whole if one.get("parts")]
        quick = S.middle([one["parts"][0] for one in rows], 0.25)
        print("\n| the first move about their words came of | lines | waits, in the middle | waits a second or more |\n|---|---:|---:|---:|")
        for name, is_it in (("the first thought behind the line", lambda n: n == 1), ("the second", lambda n: n == 2), ("a later one", lambda n: n > 2)):
            some = [one["parts"][1] for one in rows if is_it(one["which"])]
            print(f"| {name} | {len(some)} | {second(S.middle(some) if some else None)} | {sum(ms >= 1000 for ms in some)} |")
        print(f"\nthe thinking's move went out before its thought was whole (acting first, from Wednesday's build on): {sum(one['before it was whole'] for one in rows)} of {len(rows)}")
        left = [one["queue"] for one in whole if one["queue"] is not None]
        print(f"\nuntil the first thought behind the line began, whether it moved or not, of {len(left)} lines: {second(S.middle(left))} s in the middle, {second(S.middle(left, 0.9))} nine in ten")

        def reckoned(one, let_go, heard):
            was = [one[kind] for kind in ("speech", "move", "light") if one[kind] is not None]
            if one.get("parts"):
                hears, waits, thinks, begins = one["parts"]
                was.append((min(hears, quick) if heard else hears) + (0 if let_go and one["which"] == 1 else waits) + min(thinks, ACTS_S) + begins)
            return min(was, default=None)

        print("\n| reckoned, of all lines | in the middle, s | within 2 s |\n|---|---:|---:|")
        for name, *how in (("as it is, by the parts", None), ("acting first", False, False), ("... and a thought under way is let go for theirs", True, False), ("... and heard as in the best quarter", True, True)):
            new = [min((one[kind] for kind in ("speech", "move", "light") if one[kind] is not None), default=None) if how == [None] else reckoned(one, *how) for one in whole]
            had = [ms for ms in new if ms is not None]
            print(f"| {name} | {second(S.middle(had) if had else None)} | {sum(ms <= WITHIN for ms in had)} of {len(new)} ({100 * sum(ms <= WITHIN for ms in had) / len(new):.0f} of 100) |")
        print("\n| reckoned: acting first and let go for theirs, and on top the voice's first word sooner by | in the middle, s | within 2 s |\n|---|---:|---:|")
        for sooner in SOONER:
            new = [min((ms for ms in (reckoned({**one, "speech": None}, True, False), None if one["speech"] is None else max(0, one["speech"] - sooner)) if ms is not None), default=None) for one in whole]
            had = [ms for ms in new if ms is not None]
            print(f"| {second(sooner)} s | {second(S.middle(had) if had else None)} | {sum(ms <= WITHIN for ms in had)} of {len(new)} ({100 * sum(ms <= WITHIN for ms in had) / len(new):.0f} of 100) |")
        none = sum(all(one[kind] is None for kind in ("speech", "move", "light")) for one in whole)
        print(f"\nthe thinking moved about their words in {len(rows)} of {len(whole)}; in the others only the voice, or a move of the talk's, can be the first · nothing at all in 15 s: {none}")
    too = sum(one["too early"] for one in whole)
    print(f"\ntaken in by a thought before it was known whom it's for: **{too} of {len(whole)}** · from the line until that is known: {second(S.middle([one['known'] for one in whole]))} s in the middle, {second(S.middle([one['known'] for one in whole], 0.9))} nine in ten")
    soon = sum(ms is not None and ms <= WITHIN for ms in first)
    verdict = "not shown, fewer than 30 lines" if len(out) < 30 else "held" if soon * 10 >= len(out) * 9 else "missed"
    print(f"\n**Bar, nine of ten within two seconds: {verdict}**")
    return verdict


def test():
    rows, base = [], 1_798_000_000_000
    put = lambda at, topic, **body: rows.append({"t": topic, "at": base + at, "b": body})

    def said(n, end, begins=(), for_it=True):
        name = f"l-{n}"
        put(end + 300, "hearing/line", line=name, final=True, start_us=(end - 1500) * 1000, sound={"for_ms": 1500})
        put(end + 500, "call/verdict", line=name, settled=True, at_us=(end + 500) * 1000, called={"open": for_it})
        for k, (at, kind, who) in enumerate(begins):
            cause = f"d-{n}" if who == "talk" else f"{who}-{n}-{k}"
            if who == "talk":
                put(end + at - 20, "mind/decision", id=cause, cause="line", cause_id=name)
            put(end + at - 10, "act/request", id=f"a-{n}-{k}", cause=cause, **{"from": who})
            if who == "thought":
                put(end + at + 5, "thought/step", id=cause, at_us=(end + at - 200) * 1000)
            put(end + at + 20, "act/progress", id=f"a-{n}-{k}", cause=cause, kind=kind, status="started", at_us=(end + at) * 1000, took_ms=5)
            if who == "attention":
                rows[-2]["b"]["action"] = {"kind": "body", "what": "look", "args": {"line": name}}
                put(end + at + 120, "act/progress", id=f"a-{n}-{k}", kind=kind, status="done", at_us=(end + at + 100) * 1000, took_ms=105)

    said(1, 10_000, [(-200, "move", "attention"), (900, "move", "thought"), (2_600, "speech", "talk")])
    said(2, 40_000, [(300, "move", "attention"), (2_600, "speech", "talk")])        # the reflex counts for nothing
    said(3, 70_000)                                                                 # nothing at all: missed
    said(4, 100_000, [(500, "speech", "talk")], for_it=False)
    said(5, 130_000, [(-400, "move", "thought"), (1_500, "light", "thought")])      # the move was under way
    put(130_000 + 400, "thought/step", id="s-by-itself", at_us=130_400 * 1000)       # between the line and its verdict
    said(6, 160_000)
    said(7, 161_000, [(1_000, "speech", "talk")])                                   # and 6 was cut short by it: left out
    said(8, 190_000, [(400, "move", "thought"), (3_000, "speech", "talk")])         # begun before the line was over: about something else
    with tempfile.TemporaryDirectory() as folder:
        name = os.path.join(folder, "bus.jsonl")
        with open(name, "w") as file:
            file.write("\n".join(json.dumps(one) for one in rows))
        out = firsts(list(S.rows(name)))
        # A yes that better words take back: the line isn't the lamp's, and doesn't end the wait of the one before it either.
        back = [{"t": "hearing/line", "at": base + 11_500, "b": {"line": "l-x", "final": True, "start_us": 10_800_000, "sound": {"for_ms": 400}}}] + [
            {"t": "call/verdict", "at": base + at, "b": {"line": "l-x", "settled": True, "at_us": at * 1000, "called": {"open": open_}}} for at, open_ in ((11_600, True), (12_300, False))]
        with open(name, "w") as file:
            file.write("\n".join(json.dumps(one) for one in rows + back))
        assert [one["speech"] for one in firsts(list(S.rows(name)))] == [one["speech"] for one in out]
        assert (taken_back(list(S.rows(name))), taken_back([(one["at"], one["t"], one["b"]) for one in rows])) == (1, 0)
        # Settled before the line is told, as one with its name in it is: it counts all the same.
        with open(name, "w") as file:
            file.write("\n".join(json.dumps({**one, "at": one["at"] - 250} if one["t"] == "call/verdict" else one) for one in rows))
        named = firsts(list(S.rows(name)))
        assert len(named) == len(out) and all(one["known"] == 0 for one in named), named
    # The lamp begins anew: the same names, its clock from nothing.
    anew = [{**one, "at": one["at"] + 3_600_000} for one in rows]
    with tempfile.TemporaryDirectory() as folder:
        name = os.path.join(folder, "bus.jsonl")
        with open(name, "w") as file:
            file.write("\n".join(json.dumps(one) for one in rows + anew))
        bare = lambda some: [{key: what for key, what in one.items() if key != "end"} for one in some]
        assert bare(firsts(list(S.rows(name)))) == bare(out + out) and len(boots(list(S.rows(name)))) == 2
    old = {"t": "call/verdict", "at": base + 135_000, "b": {"line": "l-1", "settled": True, "at_us": 10_500_000, "called": {"open": True}}}
    with tempfile.TemporaryDirectory() as folder:
        name = os.path.join(folder, "bus.jsonl")
        with open(name, "w") as file:
            file.write("\n".join(json.dumps(one) for one in rows + [old]))
        assert firsts(list(S.rows(name))) == out, "a kept verdict told again is no new start"
    first = [min((round(ms) for kind, ms in one.items() if kind in ("speech", "move", "light") and ms is not None), default=None) for one in out]
    assert all(abs(ms - told) <= 40 for ms, told in zip(out[0]["parts"], (300, 400, 190, 10))) and "parts" not in out[1] and "parts" in out[3], out
    assert out[0]["before it was whole"] and out[3]["before it was whole"], out
    assert out[0]["which"] == 1 and out[3]["which"] == 2 and abs(out[0]["queue"] - 400) <= 40 and abs(out[3]["queue"] - 100) <= 40, out
    assert out[5]["anything"] == 400 and out[5]["move"] is None and "parts" not in out[5], out
    assert [one["too early"] for one in out] == [False, False, False, True, False, False] and all(abs(one["known"] - 200) < 1 for one in out), out
    assert [None if one["head"] is None else round(one["head"]) for one in out] == [-100, 400, None, None, None, None], out
    assert first == [900, 2_600, None, 1_500, 1_000, 3_000], out
    import contextlib
    import io
    with contextlib.redirect_stdout(io.StringIO()) as said_so:
        show(out)
    # 1: moves after 0.9 s · 2: its word after 2.6 · 3: nothing · 5: its light after 1.5 · 7: its word after 1.0 · 8: its word after 3.0
    assert "| 0.0 s | 1.5 | 3 of 6 (50 of 100) |" in said_so.getvalue() and "| 1.0 s | 1.5 | 5 of 6 (83 of 100) |" in said_so.getvalue(), said_so.getvalue()
    assert "moved about their words in 2 of 6;" in said_so.getvalue() and "in 15 s: 1" in said_so.getvalue(), said_so.getvalue()
    assert show(out).startswith("not shown") and show(out[:1] * 30) == "held" and show(out[:1] * 26 + out[2:3] * 4) == "missed"
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins")
    asks.add_argument("--to", dest="ends")
    asks.add_argument("--day", default=None, help="YYYY-MM-DD, with --from and --to")
    asks.add_argument("--but", action="append", default=[], help="HH:MM-HH:MM left out: lines said then, or less than 15 s before. 12:38-12:58 on 29 Dec, as counts ran on the lamp's own model")
    asks.add_argument("--test", action="store_true")
    asks.add_argument("runs", nargs="*")
    args = asks.parse_args()
    if args.test:
        return test()
    day = args.day or datetime.datetime.now(S.ZONE).strftime("%Y-%m-%d")
    ends = [datetime.datetime.strptime(f"{day} {one}", "%Y-%m-%d %H:%M").replace(tzinfo=S.ZONE).timestamp() * 1000 if one else other for one, other in ((args.begins, 0), (args.ends, 10**13))]
    told = [one for name in args.runs for one in S.rows(name) if ends[0] <= one[0] <= ends[1]]
    print({topic: sum(one[1] == topic for one in told) for topic in S.WANTED}, "\n")
    clock = lambda one: datetime.datetime.strptime(f"{day} {one}", "%Y-%m-%d %H:%M").replace(tzinfo=S.ZONE).timestamp() * 1000
    gaps = [tuple(clock(one) for one in gap.split("-")) for gap in args.but]
    found = firsts(told)
    kept = [one for one in found if not any(begins - LONGEST <= one["end"] < over for begins, over in gaps)]
    if gaps:
        print(f"{len(found) - len(kept)} lines left out, said in {', '.join(args.but)}\n")
    print(f"settled as the lamp's and taken back by better words, so not among the lines: {taken_back(told)}\n")
    return show(kept)


if __name__ == "__main__":
    main()
