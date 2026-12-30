#!/usr/bin/env python3
"""P10 on 30 December. Two kinds beside world_true, with and without the other lamp.

    python3 -B world_apart.py BUS --day 2026-12-30 --from 08:02 --to 12:15
    python3 -B world_apart.py --test

Same scoring window, cases and links. Separate the inputs by line id before
scoring, keep the whole world as evidence, and count occasions anew afterwards.
The filter uses words and cannot verify the speaker. No words or ids are printed.
A response to several lines stays unless all the roots match. The action
comparison flags mixed causes and unmatched spoken decisions for review.
"""
import argparse
import collections
import datetime
import pathlib
import re

import world_true as w

SPOKEN, DONE = "what was said", "what was done"
LINE, VERDICT = "hearing/line", "call/verdict"
ACT, DECISION, VOICE = "act/progress", "mind/decision", "voice/line"
TOPICS = (LINE, VERDICT, ACT, "act/turns", DECISION, VOICE)

# The exact test in hear/after/their_lines.py at 8bbb8ad3d8. This older
# measurement branch lacks that directory. Never used by a running lamp.
Z = set("sorry i couldn't could you ask me again in a moment my thoughts are slow just now answer that asking the to i'm can't reach internet".split())
K = {"sorry", "again", "slow", "answer", "thoughts", "ask"}


def its(words):
    q = re.findall(r"[a-z']+", words.lower())
    return bool(q) and sum(x in Z for x in q) / len(q) >= .75 and bool(K & set(q))


def sources(said):
    # Last nonempty final wording. A typed line cannot be the second lamp.
    words = {b["line"]: b["words"].strip() for _, b in said[LINE]
             if b.get("line") and b.get("final") and (b.get("words") or "").strip()}
    typed = {b.get("line") for _, b in said[VERDICT]
             if b.get("settled") and (b.get("called") or {}).get("why") == "typed"}
    other = {key for key, text in words.items() if key not in typed and its(text)}

    # A line's reply may be split between several asks, each with the decision
    # as cause. The final voice line may also name its target directly.
    parents = collections.defaultdict(set)

    def link(key, ref):
        if key and ref and ref != key:
            parents[key].add(ref)

    decisions = set()
    for _, body in said[DECISION]:
        key = body.get("id")
        if body.get("cause") == "line" and key:
            targets = {body.get("cause_id"), *(body.get("also") or [])}
            parents[key].update(targets)
            if body.get("said") and targets <= other:
                decisions.add(key)
        elif body.get("cause") in ("moment", "repair"):
            link(key, body.get("cause_id"))
        for ref in body.get("says") or ():
            link(ref, key)
    for _, b in said[ACT]:
        for field in ("cause", "asked_by"):
            link(b.get("id"), b.get(field))
    for _, b in said[VOICE]:
        link(b.get("ask"), b.get("answers"))

    def origin(ask):
        pending, seen, roots = [ask], set(), set()
        while pending:
            key = pending.pop()
            if key in seen:
                continue
            seen.add(key)
            if key in words or not parents.get(key):
                roots.add(key)
            else:
                pending.extend(parents[key])
        return roots, seen & decisions

    return other, decisions, origin


def measure(said, states):
    other, decisions, origin = sources(said)
    tests = []
    for excluded in (False, True):
        inputs = collections.defaultdict(list)
        for topic in (LINE, VERDICT):
            inputs[topic] = [(at, b) for at, b in said[topic] if (b.get("line") in other) == excluded]
        for _, at, check in w.cases(inputs):
            tests.append(((SPOKEN, at, excluded, len(tests)), at, check))

    acts = collections.defaultdict(list, {k: said[k] for k in (ACT, "act/turns", DECISION)})
    mixed, linked = 0, set()
    for _, at, check in w.cases(acts):
        refs, answers = origin(check.ask)
        excluded = bool(refs) and refs <= other
        mixed += bool(refs & other) and not excluded
        linked.update(answers)
        tests.append(((DONE, at, excluded, len(tests)), at, check))

    result = collections.defaultdict(list)
    for (kind, at, excluded, _), (delay,) in w.held(sorted(tests, key=lambda t: t[1]), states).items():
        result[kind].append((at, excluded, delay is not None and delay <= w.HALF))
    return result, (len(other), len(decisions), len(linked), mixed)


def summary(kind, rows):
    counts = []
    for keep in (True, False):
        cases = [(at, right) for at, excluded, right in rows if keep or not excluded]
        counts.append((len(cases), w.occasions(kind, [at for at, _ in cases]), sum(ok for _, ok in cases)))
    return counts


def show(result, links):
    print("Matched final lines / replies by decision / linked to an end / mixed or unresolved ends kept:", *links)
    print("| Kind | Second lamp | Cases | Occasions | Within 500 ms | Share |")
    print("|---|---|---:|---:|---:|---:|")
    notes = []
    for kind in (SPOKEN, DONE):
        both = summary(kind, result[kind])
        for label, (total, occasions, right) in zip(("with", "without"), both):
            share = f"{right / total:.2%}" if total else "–"
            print(f"| {kind} | {label} | {total} | {occasions} | {right} | {share} |")
        difference = both[1][1] - both[0][1]
        status = "held" if all(r * 10 >= 9 * n for n, _, r in both) else "missed"
        if both[1][1] < 10:
            status = "too few"
        if kind == DONE and (links[1] != links[2] or links[3] or (links[0] and both[0][0] == both[1][0])):
            status = "check links before credit"
        notes.append(f"{kind} — {status}. Removing the second lamp changes occasions by {difference:+d}.")
    print(*notes, sep="\n")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("bus", type=pathlib.Path, nargs="?")
    parser.add_argument("--day", default="2026-12-30")
    parser.add_argument("--from", dest="since", default="08:02")
    parser.add_argument("--to", dest="until", default="12:15")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    if not args.bus:
        parser.error("expected the same BUS as world_true.py")

    def stamp(clock):
        start = datetime.datetime.fromisoformat(f"{args.day}T{clock}:00")
        return int(start.replace(tzinfo=w.page_lines.ZONE).timestamp() * 1000)

    since, until = stamp(args.since), stamp(args.until)
    said = collections.defaultdict(list)
    for topic, at, body in w.read([args.bus], since, until, TOPICS):
        if topic == VOICE:
            body = {k: body.get(k) for k in ("ask", "answers")}
        said[topic].append((at, body))
    for events in said.values():
        events.sort(key=lambda row: row[0])
    states = ((at, body) for _, at, body in w.read([args.bus], since, until, (w.WORLD,)))
    result, links = measure(said, states)
    if not said[DECISION] or not said[VERDICT]:
        raise SystemExit("Missing decisions or verdicts. Cannot separate both kinds.")
    if not all(result[k] for k in (SPOKEN, DONE)):
        raise SystemExit("Missing scored kind. Check topics and window.")
    show(result, links)


def test():
    import contextlib
    import io

    machine, human = "Sorry, my thoughts are slow just now", "private words"
    said = collections.defaultdict(list)
    states = []
    for i in range(19):
        at = 10000 + i * 40000
        line, decision, ask = (key + str(i) for key in ("line-", "private-", "say-"))
        text = machine if i % 2 else human
        said[LINE].append((at, dict(line=line, final=True, words=text)))
        said[VERDICT].append((at, dict(line=line, settled=True, called=dict(open=True))))
        said[DECISION].append((at, dict(id=decision, cause="line", cause_id=line, said=True)))
        said[ACT].append((at, dict(id=ask, cause=decision, status="done", kind="speech", what="say", heard=3)))
        said[VOICE].append((at, dict(ask=ask, answers=line)))
        entries = [dict(ref=line, heard=dict(words=text, called=dict(open=True))),
                   dict(ref=ask, said=dict(text=human))]
        states += [(at, {}), (at+500, dict(happened=dict(entries=entries))), (at+3000, {})]
    said[VERDICT].append((at, dict(settled=True)))
    result, links = measure(said, states)
    assert links == (9, 9, 9, 0)
    assert summary(SPOKEN, result[SPOKEN]) == [(38, 1, 38), (20, 10, 20)]
    assert summary(DONE, result[DONE]) == [(19, 1, 19), (10, 10, 10)]
    with contextlib.redirect_stdout(io.StringIO()) as report:
        show(result, links)
    assert not any(x in report.getvalue() for x in (machine, "private", "line-", "say-"))
    assert report.getvalue().count("held.") == 2

    # A missed word and answer just beyond 500 ms must stay missed in the
    # all-lines column, even though the other lamp caused both.
    states[4] = (states[4][0] + 1, states[4][1])
    said[DECISION].append(said[DECISION][1])
    said[ACT].append(said[ACT][1])
    result, links = measure(said, states)
    assert summary(SPOKEN, result[SPOKEN]) == [(38, 1, 36), (20, 10, 20)]
    assert summary(DONE, result[DONE]) == [(19, 1, 18), (10, 10, 10)]
    assert links == (9, 9, 9, 0)

    said[DECISION][1][1]["also"] = ["line-2"]
    said[VERDICT][3][1]["called"]["why"] = "typed"
    said[LINE].append((at, dict(line="line-5", final=True, words=human)))
    said[ACT].append((at, dict(id="parent", status="started", asked_by="line-7")))
    said[ACT].append((at, dict(id="child", status="started", cause="parent")))
    said[ACT].append((at, dict(id="a", cause="b")))
    said[ACT].append((at, dict(id="b", cause="a")))
    other, decisions, origin = sources(said)
    assert len(other) == 7 and len(decisions) == 6
    assert origin("child")[0] == {"line-7"} and origin("a")[0] == set()
    result, links = measure(said, states)
    assert links == (7, 6, 6, 1)
    assert summary(DONE, result[DONE])[1][0] == 13
    print("ok")


if __name__ == "__main__":
    main()
