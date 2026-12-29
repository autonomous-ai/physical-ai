#!/usr/bin/env python3
"""The answer is there, and its first word waits because somebody else has begun to speak. How long, what lets it go, and could it have gone sooner? Row 2 of #13080, "it answers without a wait".

    python3 -B waits_behind.py [--day YYYY-MM-DD --from HH:MM --to HH:MM] RUN...        RUN as slow.py reads it
    python3 -B waits_behind.py --test

At 8:57:50 on 29 Dec that was 4.2 of 17.2 s, at 16:43 on the 28th 7.9 of 9.3 (Mood 2). Both times the answer began the moment the mind said that the other line was `to_others`. That is meant so: `pai-speak` doesn't
answer over somebody who may be the one who asked, going on (`desk.rs`, `quiet`). But the mind is asked whom a line is for at a pause that is long enough to be read, and who talks on makes none.

An answer counts here if between the time it was asked for and its first sound another line than its own was open, or over and not judged yet. Of each: how long; what came just before it began; with how many words of
that line read it could have been asked sooner; and whom that line was for in the end. **That last one is the harm:** where it was for the lamp, whoever asked was going on, and an answer let go sooner speaks over them.
Told apart: answers that ended while they waited, as the person did go on. For those the wait was right.

**What follows, set before any run:**
- fewer than 10 such answers over both days: too few, nothing is built
- `could have gone sooner`, reckoned with 3 words read and 0.5 s for the question, in the middle less than 1 s: the words come too late as well, nothing is built, and I say so
- 1 s or more, and of the lines waited for at most 1 in 10 for the lamp: the question is asked as soon as such words are read, while an answer waits; counted on the models before it is built
- 1 s or more, and more of them for the lamp: the wait is right as often as not. Then only the question can tell them apart, and its count comes first, with those lines as the hard half

It prints counts and seconds: no word, name, place, line id or time of day."""
import argparse
import collections
import datetime
import json
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import slow as S

S.WANTED += ("call/pause",)
ZONE = datetime.timezone(datetime.timedelta(hours=7))
JUST, ASKS_MS, ENOUGH = 250, 500, (1, 2, 3, 5)


def read(told):
    """Every answer that waited behind another line."""
    lines, decided, begun, ended = {}, {}, [], []
    of = lambda name: lines.setdefault(name, {"open": None, "over": None, "judged": None, "for_it": None, "words": [], "told": []})
    for at, topic, body in told:
        if topic == "hearing/turn":
            line = of(body["line"])
            line["open"] = line["open"] or at
            if body["state"] == "ended":
                line["over"] = line["over"] or at
            line["told"].append((at, "it is over" if body["state"] == "ended" else "it was there already" if body["state"] == "goes_on" else body["state"]))
        elif topic == "hearing/line":
            line = of(body["line"])
            line["open"] = line["open"] or at
            line["words"].append((at, len((body.get("words") or "").split())))
            if body.get("final"):
                line["over"] = line["over"] or at
                line["told"].append((at, "it is over"))
        elif topic == "call/verdict":
            line = of(body["line"])
            if body.get("settled", True):
                line["judged"], line["for_it"] = at, bool((body.get("called") or {}).get("open"))
                line["told"].append((at, "it is judged"))
        elif topic == "call/pause":
            if body.get("to_others"):
                of(body["line"])["told"].append((at, "it is said to others"))
            if body.get("leaves"):
                of(body["line"])["told"].append((at, "it leaves the answer alone"))
        elif topic == "mind/decision" and body.get("cause") == "line":
            decided[body["id"]] = {body["cause_id"], *(body.get("also") or [])}
        elif topic == "act/progress" and body.get("kind") == "speech" and body.get("cause"):
            if body["status"] == "started":
                begun.append((at, at - (body.get("took_ms") or 0), body["cause"]))
            elif body.get("began") is False and body["status"] != "waits":
                ended.append((at, at - (body.get("took_ms") or 0), body["cause"], body.get("why")))
    waited, let_go = [], []
    seen = set()
    for at, asked, cause, *why in sorted([*begun, *ended]):
        own = decided.get(cause) or {cause}
        if not own & lines.keys() or cause in seen:      # a remark of its own, or a later sentence of the same answer
            continue
        behind = [line for name, line in lines.items() if name not in own and line["open"] and line["open"] < at and (line["over"] or at) >= asked and (line["judged"] or at) > asked
                  and line["open"] > max(lines[name]["open"] or 0 for name in own if name in lines)]
        if not behind:
            seen.add(cause)
            continue
        last = max(behind, key=lambda line: line["open"])
        if why:
            let_go.append({"wait": at - asked, "for_it": last["for_it"], "why": why[0]})
            seen.add(cause)
            continue
        seen.add(cause)
        just = [what for when, what in sorted(last["told"]) if at - JUST <= when <= at + 50]
        order = ("it is said to others", "it leaves the answer alone", "it was there already", "it is judged", "it is over")
        sooner = {}
        for enough in ENOUGH:
            had = next((when for when, words in last["words"] if words >= enough), None)
            sooner[enough] = None if had is None or had > at else max(0, at - max(asked, had + ASKS_MS))
        waited.append({"wait": at - asked, "by": next((what for what in order if what in just), "nothing of it"), "sooner": sooner, "for_it": last["for_it"], "words": max((words for when, words in last["words"] if when <= at), default=0)})
    return waited, let_go, len(seen)


def show(waited, let_go, answers):
    second = lambda ms: f"{ms / 1000:.1f}"
    waits = [one["wait"] for one in waited]
    print(f"{answers} answers to a line. **{len(waited)} waited behind another line**" + (f": {second(S.middle(waits))} s in the middle, {second(S.middle(waits, 0.9))} at nine in ten, {second(sum(waits))} together" if waits else ""))
    print(f"{len(let_go)} ended while they waited: the other line was for the lamp {sum(one['for_it'] is True for one in let_go)}, for others {sum(one['for_it'] is False for one in let_go)}, never judged {sum(one['for_it'] is None for one in let_go)}"
          + "".join(f" · {why or 'no reason told'} {n}" for why, n in collections.Counter(one["why"] for one in let_go).most_common()))
    print("\n| what came of the other line just before it began | answers | waited, middle |\n|---|---:|---:|")
    for by, n in collections.Counter(one["by"] for one in waited).most_common():
        print(f"| {by} | {n} | {second(S.middle([one['wait'] for one in waited if one['by'] == by]))} |")
    print("\n| asked as soon as that line had … words read | they were read before it began | could have gone sooner, middle | together |\n|---|---:|---:|---:|")
    for enough in ENOUGH:
        some = [one["sooner"][enough] for one in waited if one["sooner"][enough] is not None]
        print(f"| {enough} | {len(some)} of {len(waited)} | {second(S.middle(some)) if some else '–'} | {second(sum(some))} |")
    known = [one for one in waited if one["for_it"] is not None]
    mine = sum(one["for_it"] for one in known)
    print(f"\nthe line it waited for was for the lamp in the end: **{mine} of {len(known)}**, and {len(waited) - len(known)} were never judged")
    print("\n| waited | words read of the other line by then | could have gone sooner, 3 words | for the lamp | let go by |\n|---:|---:|---:|---|---|")
    for one in sorted(waited, key=lambda one: -one["wait"])[:30]:
        print(f"| {second(one['wait'])} | {one['words']} | {'–' if one['sooner'][3] is None else second(one['sooner'][3])} | {'not judged' if one['for_it'] is None else 'yes' if one['for_it'] else 'no'} | {one['by']} |")
    gain = [one["sooner"][3] or 0 for one in waited]
    verdict = "too few" if len(waited) < 10 else "the words come too late as well, nothing is built" if S.middle(gain) < 1000 else "worth asking sooner" if mine * 10 <= len(known) else "worth it, and the wait is often right: the question's own count first"
    print(f"\nby the bars set before: **{verdict}**")
    return verdict


def test():
    base, rows = 1_798_000_000_000, []
    put = lambda at, topic, **body: rows.append(json.dumps({"t": topic, "at": base + at, "b": body}))

    def answer(n, at, wait, other=True, for_it=False, goes=True):
        a, b = f"a-{n}", f"b-{n}"
        put(at - 2000, "hearing/turn", line=a, state="speaking")
        put(at, "hearing/line", line=a, final=True, words="lamp who was it", start_us=1, sound={"for_ms": 1000})
        put(at + 100, "call/verdict", line=a, settled=True, called={"open": True, "why": "name"}, at_us=1)
        put(at + 900, "mind/decision", id=f"d-{n}", cause="line", cause_id=a, said=True)
        if other:
            put(at + 500, "hearing/turn", line=b, state="speaking")
            put(at + 1500, "hearing/line", line=b, words="and then we all")
            if goes:
                put(at + 1000 + wait - 10, "call/pause", line=b, finished="not_known", to_others=True, at_us=1)
            put(at + 9000, "call/verdict", line=b, settled=True, called={"open": for_it}, at_us=1)
        if goes:
            put(at + 1000 + wait, "act/progress", id=f"s-{n}", status="started", kind="speech", what="say", cause=f"d-{n}", took_ms=wait, at_us=1)
            put(at + 2000 + wait, "act/progress", id=f"s-{n}x", status="started", kind="speech", what="say", cause=f"d-{n}", took_ms=wait, at_us=1)
        else:
            put(at + 1000 + wait, "act/progress", id=f"s-{n}", status="failed", kind="speech", what="say", cause=f"d-{n}", took_ms=wait, began=False, why="user_interrupted", at_us=1)
    for n in range(12):
        answer(n, n * 20_000, 4000)
    answer(20, 400_000, 700, other=False)
    answer(21, 420_000, 1500, for_it=True, goes=False)
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as out:
            out.write("\n".join(rows))
        waited, let_go, answers = read(sorted(S.rows(folder), key=lambda one: one[0]))
    assert (len(waited), len(let_go), answers) == (12, 1, 14) and let_go[0]["for_it"] is True, (len(waited), let_go, answers)
    assert {(one["wait"], one["by"], one["sooner"][3], one["sooner"][5]) for one in waited} == {(4000, "it is said to others", 3000, None)}, waited
    assert show(waited, let_go, answers) == "worth asking sooner"
    print("\nthe script's own test: green")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--day")
    ask.add_argument("--from", dest="since", default="00:00")
    ask.add_argument("--to", dest="until", default="23:59")
    ask.add_argument("runs", nargs="+")
    asked = ask.parse_args()
    ms = lambda clock: datetime.datetime.fromisoformat(f"{asked.day} {clock}").replace(tzinfo=ZONE).timestamp() * 1000
    since, until = (ms(asked.since), ms(asked.until)) if asked.day else (0, 1 << 60)
    show(*read(sorted((row for run in asked.runs for row in S.rows(run) if since <= row[0] <= until), key=lambda one: one[0])))


if __name__ == "__main__":
    main()
