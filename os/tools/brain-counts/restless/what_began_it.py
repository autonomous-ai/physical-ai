#!/usr/bin/env python3
"""Alone, a thought shall say how long it stays before the next begins, and whatever happens begins one at once (`brain-loop/alone-it-stays-with-a-thought`). What could that cost of what it does by itself (E7)? Its deeds, by what had begun the
thought they came of.

    python3 -B what_began_it.py --from "YYYY-MM-DD HH:MM" --to "YYYY-MM-DD HH:MM" BUS...        BUS: as in by_itself.py
    python3 -B what_began_it.py --test

Topics: act/request, act/progress, thought/step. No model, no word, nothing written. A deed is what `by_itself.py` takes for one, and hours are its hours.
- *something that happened*: the step's `cause` is `change`. A pause ends with it, so such a deed stays
- *the clock*: its `cause` is `clock`. These are what a pause makes rarer, as there are fewer such thoughts
- *not known*: the thought isn't in the record
Below it, for the same piece (Brain Loop, 29 Dec, 22:03: any end of a move ends the stay as well): how many moves of its body ended, whoever had asked for them, by the program's own measure (`outcome_told`: one that had begun, done or cut, and not
what an act is drawn with), and in how many minutes none did.
And how many thoughts a minute it had, with the minutes in which it had fewer than twelve: there the model was slow or away, and that it did little is no calm (the PM, 30 Dec, 0:24).
Beside it how many thoughts an hour of each kind, so that one sees how many of the clock's it takes for one deed.

**Set before any run (29 Dec, 22:00), for the hour alone:** with N thoughts an hour under the pause, as Brain Loop's count gives it, what's left is the deeds of the first kind and, of the clock's, their share per thought times N. 6 an hour or more: the
pause costs E7 nothing it needs. Fewer: said so before it's built in. It supposes that a thought that comes later wishes as often as one today, and nobody knows whether it does: so it's a reckoning and no proof. Fewer than ten deeds: too few."""
import argparse
import collections
import datetime
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import by_itself  # noqa: E402

HAPPENED, CLOCK, UNKNOWN = KINDS = ("something that happened", "the clock", "not known")
FEW = 12
OF = {"change": HAPPENED, "clock": CLOCK}


def count(told, begin, end):
    """({kind: [thoughts, deeds]}, hours)"""
    told = list(told)
    done, _, hours = by_itself.deeds(told, begin, end)
    causes = {body.get("id"): OF.get(body.get("cause"), UNKNOWN) for _, topic, body in told if topic == "thought/step"}
    # A skill it picked by itself names the question about the skill, `s-7-fits`, and not the thought it came of.
    step_of = {body.get("id"): (body.get("cause") or "").removesuffix("-fits") for _, topic, body in told if topic == "act/request"}
    began = {}
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        if topic == "act/progress" and body.get("status") in ("started", "done"):
            began.setdefault(body.get("id"), at)
    out = {kind: [0, 0] for kind in KINDS}
    for at, topic, body in told:
        if topic == "thought/step" and begin <= at < end:
            out[causes[body.get("id")]][0] += 1
    times = collections.Counter(one["at"] for one in done)
    for name, at in began.items():
        # The deeds are by_itself's: an act of that moment that isn't among them is a feeling, a note, or somebody else's.
        if times[at] and name in step_of and at >= begin:
            times[at] -= 1
            out[causes.get(step_of[name], UNKNOWN)][1] += 1
    return out, hours, len(done)


def moves(told, begin, end):
    """(ends of moves, whole minutes from `begin` to `end`, those in which none ended, the longest stretch without one in s)"""
    began, ends = set(), {}
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        if topic != "act/progress" or body.get("kind") != "move" or body.get("what") == "move.drawn":
            continue
        if body.get("status") == "started":
            began.add(body.get("id"))
        elif body.get("status") in ("done", "stopped") and (body.get("id") in began or body.get("status") == "done") and begin <= at < end:
            ends.setdefault(body.get("id"), at)
    whole, times = int((end - begin) // 60_000), sorted(ends.values())
    edges = [begin, *times, end]
    return len(times), whole, whole - len({int((at - begin) // 60_000) for at in times if at < begin + whole * 60_000}), max(b - a for a, b in zip(edges, edges[1:])) / 1_000


def pace(told, begin, end):
    """(thoughts a minute in the middle, the whole minutes, which of them had fewer than `FEW`)"""
    each = collections.Counter(int((at - begin) // 60_000) for at, topic, _ in told if topic == "thought/step" and begin <= at < end)
    whole = int((end - begin) // 60_000)
    many = [each[n] for n in range(whole)]
    return sorted(many)[whole // 2] if whole else 0, whole, [n for n, its in enumerate(many) if its < FEW]


def tell_pace(middle, whole, slow, begin):
    when = " ".join(datetime.datetime.fromtimestamp(begin / 1_000 + 60 * n, by_itself.ZONE).strftime("%H:%M") for n in slow[:20])
    print(f"\nthoughts a minute, in the middle: {middle} · minutes with fewer than {FEW}: {len(slow)} of {whole}{': ' + when if slow else ''}")
    if len(slow) * 4 > whole:
        print("more than a quarter of the time it could hardly think: no number of this hour says that it is calm")


def tell_moves(ended, whole, still, longest):
    print(f"\nmoves of its body that ended: {ended} · minutes without any: {still} of {whole} · longest stretch without one: {longest:.0f} s")


def tell(out, hours, deeds):
    if not hours:
        return print("nothing recorded in that time")
    print(f"{hours:.2f} h, {deeds} deeds of its own\n\n| what had begun the thought | thoughts an hour | deeds | an hour | thoughts for one deed |\n|---|---:|---:|---:|---:|")
    for kind, (thoughts, did) in out.items():
        print(f"| {kind} | {thoughts / hours:.0f} | {did} | {did / hours:.1f} | {thoughts / did if did else 0:.0f} |")
    if deeds < 10:
        return print("\nfewer than ten deeds: too few")
    print("\n| thoughts of the clock's an hour, under a pause | deeds an hour left | six or more |\n|---:|---:|---|")
    each = out[CLOCK][1] / out[CLOCK][0] if out[CLOCK][0] else 0
    for many in (720, 360, 120, 60, 30):
        left = out[HAPPENED][1] / hours + each * min(many, out[CLOCK][0] / hours)
        print(f"| {many} | {left:.1f} | {'yes' if left >= 6 else 'NO'} |")
    return None


def test():
    begin, hour = 10_000_000, 3_600_000
    ask = lambda at, step, n, kind="act": [(at + 100, "act/request", {"id": f"{step}-{n}", "from": "thought", "cause": step, "action": {"kind": kind, "what": "nod"}}), (at + 200, "act/progress", {"id": f"{step}-{n}", "status": "started"})]
    told = [(begin + 3_600 * n, "thought/step", {"id": f"c-{n}", "cause": "clock"}) for n in range(1_000)] + [(begin + 60_000 * n + 7, "thought/step", {"id": f"h-{n}", "cause": "change"}) for n in range(20)]
    for n in range(10):
        told += ask(begin + 3_600 * 90 * n, f"c-{90 * n}", 0)
    for n in range(4):
        told += ask(begin + 60_000 * n + 7, f"h-{n}", 0) + ask(begin + 60_000 * n + 1_007, f"h-{n}", 1, "feel")
    told += ask(begin + 3_500_000, "gone", 0)
    told += [(begin + 3_400_000, "act/request", {"id": "h-9-fits-0", "from": "thought", "cause": "h-9-fits", "action": {"kind": "skill", "what": "stretch-hint"}}), (begin + 3_400_100, "act/progress", {"id": "h-9-fits-0", "status": "started"})]
    out, hours, deeds = count(told, begin, begin + hour)
    assert out == {HAPPENED: [20, 5], CLOCK: [1_000, 10], UNKNOWN: [0, 1]} and deeds == 16 and abs(hours - 1) < 1e-9, (out, hours, deeds)
    tell(out, hours, deeds)
    move = lambda at, name, status, what="move.look_left", kind="move": (at, "act/progress", {"id": name, "status": status, "kind": kind, "what": what})
    walked = [move(begin + 5_000, "a", "started"), move(begin + 9_000, "a", "done"), move(begin + 9_500, "a", "done"), move(begin + 20_000, "b", "started"), move(begin + 21_000, "b", "stopped"), move(begin + 90_000, "c", "stopped"),
              move(begin + 95_000, "d", "started", "move.drawn"), move(begin + 96_000, "d", "done", "move.drawn"), move(begin + 97_000, "e", "done", "light.warm", "light"), move(begin + 200_000, "f", "started"), move(begin + 230_000, "f", "done")]
    assert moves(walked, begin, begin + 300_000) == (3, 5, 3, 209.0), moves(walked, begin, begin + 300_000)
    tell_moves(*moves(walked, begin, begin + 300_000))
    thinks = [(begin + 60_000 * n + 1_000 * k, "thought/step", {"id": f"p-{n}-{k}"}) for n in range(5) for k in range((15, 15, 11, 0, 20)[n])]
    assert pace(thinks, begin, begin + 300_000) == (15, 5, [2, 3]), pace(thinks, begin, begin + 300_000)
    tell_pace(*pace(thinks, begin, begin + 300_000), begin)
    tell({HAPPENED: [9, 1], CLOCK: [900, 3], UNKNOWN: [0, 0]}, 1, 4)
    print("ok")


if __name__ == "__main__":
    given = argparse.ArgumentParser()
    given.add_argument("--from", dest="begin")
    given.add_argument("--to")
    given.add_argument("--test", action="store_true")
    given.add_argument("bus", nargs="*")
    given = given.parse_args()
    if given.test:
        test()
    elif not (given.begin and given.to):
        sys.exit("--from and --to, both")
    else:
        ms = lambda text: datetime.datetime.fromisoformat(text).replace(tzinfo=by_itself.ZONE).timestamp() * 1000
        begin, end = ms(given.begin), ms(given.to)
        told = [row for name in given.bus for row in by_itself.rows(name) if row[1] != "world/state" and begin - by_itself.NEAR_MS * (row[1] == "thought/step") <= row[0] < end]
        tell(*count(told, begin, end))
        tell_moves(*moves(told, begin, end))
        tell_pace(*pace(told, begin, end), begin)
