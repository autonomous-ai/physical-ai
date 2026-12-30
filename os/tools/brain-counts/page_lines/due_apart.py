#!/usr/bin/env python3
"""How much could scheduled deliveries or mixed causes change P10 action occasions?

    python3 -B due_apart.py BUS --day 2026-12-30 --from 08:02 --to 12:15
    python3 -B due_apart.py --test

Diagnostic only. Match the same ends, evidence and second-lamp filter as
world_apart. A scheduled delivery does not establish who set it. Hold out
even genuine ones and bound every subset of the flagged ends. Only links
visible in this window count. Print neither ids nor words.
"""
import argparse
import bisect
import collections
import datetime
import pathlib
import re
from typing import NamedTuple

import world_apart as a
import world_true as w


# ScheduleDue::asks_begin in msgs/src/schedule.rs. Includes a retry or a
# prewritten turn. The initial ask to set a timer and due-call are different.
DUE = re.compile(r"^due-[0-9a-f]{8}-[0-9]+-[0-9]+-")


def deliveries(said):
    children = collections.defaultdict(set)
    due = set()

    def link(key, *parents):
        if key:
            if DUE.match(key):
                due.add(key)
            for parent in parents:
                if parent:
                    children[parent].add(key)
                    if DUE.match(parent):
                        due.add(parent)

    for topic in (a.ACT, "act/turns"):
        for _, b in said[topic]:
            link(b.get("id"), b.get("cause"), b.get("asked_by"), b.get("of"))
    for _, b in said[a.DECISION]:
        if b.get("cause") in ("moment", "repair"):
            link(b.get("id"), b.get("cause_id"))
        for ask in b.get("says") or ():
            link(ask, b.get("id"))
    for _, b in said[a.VOICE]:
        link(b.get("ask"), b.get("answers"))

    pending = list(due)
    while pending:
        for child in children.get(pending.pop(), ()):
            if child not in due:
                due.add(child)
                pending.append(child)
    return due


class End(NamedTuple):
    at: int
    right: bool
    excluded: bool
    mixed: bool
    due: bool


def measure(said, states):
    other, _, origin = a.sources(said)
    due = deliveries(said)
    acts = collections.defaultdict(list, {k: said[k] for k in (a.ACT, "act/turns", a.DECISION)})
    tests = [(check, at, check) for _, at, check in w.cases(acts)]
    scores = w.held(tests, states)
    rows = []
    for check, at, _ in tests:
        if check not in scores:
            continue
        delay, = scores[check]
        refs, _ = origin(check.ask)
        excluded = bool(refs) and refs <= other
        mixed = bool(refs & other) and not excluded
        rows.append(End(at, delay is not None and delay <= w.HALF, excluded, mixed, check.ask in due))
    return rows, len(tests) - len(rows)


def range_of_occasions(rows):
    """Rows are (time, optional). For the lower bound, retain every possible
    bridge between required cases. Discard islands with no required case.
    For the upper bound keep the required cases, then greedily pack isolated
    optional ones, earliest first. A point within a minute of a required one
    cannot add an occasion. Moving an isolated choice earlier cannot exclude
    a later one that would have fit.
    """
    fixed = [at for at, optional in rows if not optional]
    low, active, last = 0, False, None
    high, chosen = w.occasions(a.DONE, fixed), None
    for at, optional in rows:
        if last is None or at - last > 60_000:
            active = False
        if not optional and not active:
            low += 1
            active = True
        last = at
        if optional and (chosen is None or at - chosen > 60_000):
            i = bisect.bisect_left(fixed, at - 60_000)
            if i == len(fixed) or fixed[i] > at + 60_000:
                chosen = at
                high += 1
    return low, high


def totals(rows):
    return len(rows), w.occasions(a.DONE, [e.at for e in rows]), sum(e.right for e in rows)


def show(rows, unscored):
    kept = [e for e in rows if not e.excluded]
    fixed = [e for e in kept if not e.mixed and not e.due]
    print("Ends outside scoring / scored deliveries kept / mixed kept / both:",
          unscored, sum(e.due for e in kept), sum(e.mixed for e in kept), sum(e.mixed and e.due for e in kept))
    print("| Action ends | Cases | Occasions | Within 500 ms |")
    print("|---|---:|---:|---:|")
    for name, group in (("All", rows), ("Without second lamp", kept),
                        ("Also omit scheduled", [e for e in kept if not e.due]),
                        ("Instead omit mixed", [e for e in kept if not e.mixed]),
                        ("Omit both", fixed)):
        n, occasions, right = totals(group)
        print(f"| {name} | {n} | {occasions} | {right} |")
    # Dropping a bridge can split one occasion into two. Neither removing
    # everything nor keeping everything necessarily gives an extreme.
    low, high = range_of_occasions([(e.at, e.due or e.mixed) for e in kept])
    print(f"Any subset of scheduled and mixed retained after filtering: {low} to {high} occasions.")
    # The weakest share keeps all optional misses and no optional hits.
    hits = sum(e.right for e in fixed)
    worst = len(fixed) + sum(not e.right and (e.mixed or e.due) for e in kept)
    print(f"Timely even in the worst case: {hits}/{worst}." if fixed else "No fixed ends.")
    print("Scheduled does not identify who set it. Diagnostic only.")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("bus", type=pathlib.Path, nargs="?")
    p.add_argument("--day", default="2026-12-30")
    p.add_argument("--from", dest="since", default="08:02")
    p.add_argument("--to", dest="until", default="12:15")
    p.add_argument("--test", action="store_true")
    args = p.parse_args()
    if args.test:
        return test()
    if not args.bus:
        p.error("expected the same BUS as world_apart.py")

    def stamp(clock):
        start = datetime.datetime.fromisoformat(f"{args.day}T{clock}:00")
        return int(start.replace(tzinfo=w.page_lines.ZONE).timestamp() * 1000)

    since, until = stamp(args.since), stamp(args.until)
    said = collections.defaultdict(list)
    for topic, at, body in w.read([args.bus], since, until, a.TOPICS):
        if topic == a.VOICE:
            body = {k: body.get(k) for k in ("ask", "answers")}
        said[topic].append((at, body))
    for events in said.values():
        events.sort(key=lambda row: row[0])
    if not said[a.DECISION] or not said[a.VERDICT]:
        raise SystemExit("Missing decisions or verdicts. Cannot separate sources.")
    states = ((at, body) for _, at, body in w.read([args.bus], since, until, (w.WORLD,)))
    rows, unscored = measure(said, states)
    if not rows:
        raise SystemExit("Missing scored ends. Check topics and window.")
    show(rows, unscored)


def test():
    import contextlib
    import io

    # The middle two optional ends bridge two required ones. An optional
    # island can add a third. Exactly sixty seconds is still connected.
    assert range_of_occasions([]) == (0, 0)
    assert range_of_occasions([(0, True), (60000, True), (60001, True)]) == (0, 2)
    assert range_of_occasions([(0, False), (60000, True), (120000, True),
                               (180000, False), (240001, True)]) == (1, 3)
    said = collections.defaultdict(list)
    states = []
    due = "due-1234abcd-72-4-123"
    assert not any(DUE.match(x) for x in ("due-call-1-2", "due-1-2-3-4", "due-1234abcd-72-x-"))
    for line, text in (("other", "Sorry, my thoughts are slow just now"), ("mine", "private words")):
        said[a.LINE].append((1, dict(line=line, final=True, words=text)))
        said[a.VERDICT].append((1, dict(line=line, settled=True)))
    said[a.DECISION] = [
        (1, dict(id="both", cause="line", cause_id="mine", also=["other"], said=True)),
        (1, dict(id="reply", cause="moment", cause_id=due, says=["child"], said=True))]
    said["act/turns"].append((1, dict(id="gesture", of="child")))
    said[a.VOICE].append((1, dict(ask="part", answers="gesture")))
    said[a.ACT].append((1, dict(id="loop", cause="part", asked_by="loop")))
    for i, (ask, cause) in enumerate([("set", "mine"), (due, None), ("mixed", "both"),
                                      ("due-call-1-2", None), ("only", "other"),
                                      ("child", "reply"), ("part", "both"), ("missing", None)]):
        at = 10000 + i * 60000
        said[a.ACT].append((at, dict(id=ask, status="done", kind="speech", what="say", cause=cause, heard=1)))
        if ask != "missing":
            entry = dict(ref=ask, said=dict(text="private"))
            states += [(at, {}), (at + 500 + (ask == due), dict(happened=dict(entries=[entry])))]
    assert deliveries(said) == {due, "child", "part", "gesture", "loop", "reply"}
    rows, unscored = measure(said, states)
    assert unscored == 1 and [e.due for e in rows] == [False, True, False, False, False, True, True]
    assert [e.mixed for e in rows] == [False, False, True, False, False, False, True]
    approved, _ = a.measure(said, states)
    kept = [e for e in rows if not e.excluded]
    assert [totals(rows), totals(kept)] == a.summary(a.DONE, approved[a.DONE]) == [(7, 1, 6), (6, 2, 5)]
    with contextlib.redirect_stdout(io.StringIO()) as output:
        show(rows, unscored)
    report = output.getvalue()
    assert "1 to 3 occasions" in report and "2/3" in report
    assert not any(s in report for s in ("private", due, "gesture", "mine"))
    print("ok")


if __name__ == "__main__":
    main()
