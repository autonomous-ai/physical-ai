#!/usr/bin/env python3
"""Check missed ends beside the approved world_true score. No score changes.

    python3 ends_after_forget.py --day 2026-12-30 --from 02:28 --to 05:00 BUS
    python3 ends_after_forget.py --test

Only an observed link qualifies. A final heard line must be in the last state
before a forget mark advances, gone in the next state, and named as the answer's
target on voice/line. A forget event must accompany that change. Count distinct
marks too. The clock for the ordering is the recorder's, never another
program's since_us. See world/happened.rs::is_forgotten.

Only fixed labels and counts leave the reader. No field values or identifiers.
"""
import argparse
import collections
import datetime
import pathlib

import page_lines
import world_true as w

FORGET = ("memory/forgot", "memory/forgot_one")
TOPICS = ("act/progress", "act/turns", "mind/decision", "hearing/line", "voice/line", *FORGET)
# ActProgress in msgs/act_progress.rs. Include flags even if their value is false.
FIELDS = frozenset("id status kind what cause asked_by from task heard effect changes why by by_ask began undone at_us took_ms".split())


def count(said, states):
    todo = w.cases(collections.defaultdict(list, {k: said[k] for k in ("act/progress", "act/turns", "mind/decision")}))
    # Same tests and order, a distinct output key per end.
    checks = [(test, at, test) for _, at, test in todo]
    ends = {}
    for _, body in said["act/progress"]:
        if w.went(body):
            ends.setdefault(body.get("id"), body)
    answers = collections.defaultdict(set)
    for at, line in said["voice/line"]:
        if line.get("ask") and line.get("answers") and not line.get("cut"):
            answers[line["ask"]].add((at, line["answers"]))
    heard = {}
    for at, line in said["hearing/line"]:
        if line.get("final") and line.get("line"):
            heard.setdefault(line["line"], at)
    events = sorted(at for topic in FORGET for at, _ in said[topic])
    gone = collections.defaultdict(list)

    def observed():
        previous, last = None, None
        for at, state in states:
            now = state.get("happened") or {}
            mark = now.get("forgot_us")
            if previous is not None and mark is not None and mark > (previous.get("forgot_us") or 0):
                before = {e.get("ref") for e in previous["entries"] if e.get("heard") is not None}
                after = {e.get("ref") for e in now.get("entries") or () if e.get("heard") is not None}
                nearby = [f for f in events if last - w.BEFORE <= f <= at + w.BEFORE]
                if now.get("entries") is not None and len(nearby) == 1 and 0 <= at - last <= w.HALF:
                    for ref in before - after:
                        if ref in heard and heard[ref] < nearby[0]:
                            gone[ref].append((nearby[0], at, mark))
            previous = now if now.get("entries") is not None else None
            last = at
            yield at, state

    scores = w.held(checks, observed())
    speech, marks, other = collections.Counter(), set(), collections.Counter()
    for test, end, _ in checks:
        if test not in scores:
            continue
        delay, = scores[test]
        missed = delay is None or delay > w.HALF
        if test.speech:
            if not missed:
                continue
            refs = {ref for at, ref in answers[test.ask] if at <= end + w.HALF and at >= heard.get(ref, at)}
            proof = {mark for ref in refs for f, at, mark in gone[ref] if f < end and at <= end}
            if test.what == "say" and test.end == "did" and (test.heard or 0) > 0 and len(refs) == 1 and len(proof) == 1:
                marks.update(proof)
                speech["let go with forget"] += 1
            elif not refs:
                speech["no voice link"] += 1
            elif not refs.intersection(heard):
                speech["no final line"] += 1
            else:
                speech["unproven transition"] += 1
            continue
        body = ends[test.ask]
        if body["kind"] in ("move", "light"):
            other[body["kind"], test.end, missed, tuple(sorted(FIELDS.intersection(body)))] += 1
    return speech, len(marks), other


def show(speech, marks, other):
    print("| Speech misses | Let go with forget | Distinct forget marks | No voice link | No final line | Unproven transition |")
    print("|---:|---:|---:|---:|---:|---:|")
    print(f"| {sum(speech.values())} | {speech['let go with forget']} | {marks} | {speech['no voice link']} | {speech['no final line']} | {speech['unproven transition']} |")
    print("\n| Kind | Outcome | ActProgress fields present | In time | Missed |")
    print("|---|---|---|---:|---:|")
    for kind, end, fields in sorted({(kind, end, fields) for kind, end, _, fields in other}):
        print(f"| {kind} | {end} | {', '.join(fields)} | {other[kind, end, False, fields]} | {other[kind, end, True, fields]} |")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("bus", type=pathlib.Path, nargs="?")
    parser.add_argument("--day", default="2026-12-30")
    parser.add_argument("--from", dest="since", default="02:28")
    parser.add_argument("--to", dest="until", default="05:00")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test or not args.bus:
        return test()

    def stamp(clock):
        start = datetime.datetime.fromisoformat(f"{args.day}T{clock}:00")
        return int(start.replace(tzinfo=page_lines.ZONE).timestamp() * 1000)

    since, until = stamp(args.since), stamp(args.until)
    said = collections.defaultdict(list)
    for topic, at, body in w.read([args.bus], since, until, TOPICS):
        if topic == "voice/line":
            body = {k: body.get(k) for k in ("ask", "answers", "cut")}
        elif topic == "hearing/line":
            body = {k: body.get(k) for k in ("line", "final")}
        elif topic in FORGET:
            body = {}
        said[topic].append((at, body))
    for events in said.values():
        events.sort(key=lambda pair: pair[0])
    states = ((at, b) for _, at, b in w.read([args.bus], since, until, (w.WORLD,)))
    result = count(said, states)
    if not result[2] and not result[0]:
        raise SystemExit("No scored moves, lights or missed speech in this window")
    show(*result)


def test():
    import contextlib
    import io
    line, ask = "private-line", "private-ask"
    heard = {"ref": line, "heard": {"words": "private-words"}}
    end = dict(kind="speech", what="say", status="done", id=ask, heard=4, cause=line)

    def replay(event=300, target=line, advanced=True, retained=False, gap=False, cut=False, duplicate=False, ended=800):
        said = collections.defaultdict(list)
        said["hearing/line"] = [(100, {"line": line, "final": True})]
        if event is not None:
            said[FORGET[0]] = [(event, {})]
        said["voice/line"] = [(ended, dict(ask=ask, answers=target, cut=cut))]
        said["act/progress"] = [(ended, end), (ended + 1, end)]
        if duplicate:
            said["act/progress"].append((ended + 10, dict(end, id="another")))
            said["voice/line"].append((ended + 10, dict(ask="another", answers=target)))
        states = [(at, {"happened": {"entries": [heard] if retained or at < 300 else [],
                                     "forgot_us": 2 if advanced and at >= 300 else 1}})
                  for at in range(100, 4000, 100) if not gap or not 300 <= at < 1000]
        return count(said, states)[:2]

    assert replay() == ({"let go with forget": 1}, 1)
    assert replay(duplicate=True) == ({"let go with forget": 2}, 1)
    for change in (dict(event=None), dict(event=100), dict(event=800), dict(advanced=False),
                   dict(retained=True), dict(gap=True), dict(target="unrelated"), dict(cut=True), dict(ended=300)):
        result, marks = replay(**change)
        assert not marks and sum(result.values()) == 1 and not result["let go with forget"], (change, result)

    move = dict(id=ask, kind="move", status="done", what="move.private", cause=line, by="private")
    light = dict(id="light", kind="light", status="stopped", what="private", began=False)
    said = collections.defaultdict(list)
    said["act/progress"] = [(100, move), (101, move), (200, dict(move, id="ok")), (300, light)]
    samples = [(at, {"happened": {"entries": [{"ref": "ok", "went": {"outcome": "did"}}]}})
               for at in range(100, 4000, 100)]
    result = count(said, samples)
    assert sum(result[2].values()) == 3
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        show(*result)
    text = out.getvalue()
    assert "private" not in text and "| 1 | 1 |" in text and "| light | dropped |" in text
    print("ok")


if __name__ == "__main__":
    main()
