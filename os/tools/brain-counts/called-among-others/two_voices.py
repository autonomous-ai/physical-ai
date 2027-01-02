#!/usr/bin/env python3
"""An answer is ready and waits for somebody else's sentence. Could the lamp tell by the sound that this isn't the one who asked, and how much sooner than today? (#13470, 8299836126, 2 January.) No model is asked, no sound read and no word printed.

    python3 -B two_voices.py RUN
    python3 -B two_voices.py --test

RUN: the folder of a played list, as for `where_it_lies.py` beside it, which says when each answer was ready. Who spoke when is the list's own, so this is the BEST CASE: an ear that hears where each voice begins and ends. A lamp does no better.
Held back: the answer was ready inside a sentence of somebody else, and waited over a second.
  the caller's piece   the longest stretch of the request with no other voice in it. Under 1.2 s the lamp keeps none to compare with; nine's numbers are for 1.8 s (8296344882)
  the newer piece      the first 0.8 s of that other sentence, once the caller is done, with no third voice in it
  told at              the end of the newer piece, from when the answer was ready; below zero: it was known before
  won                  the wait less what is left of it until then; nothing where a piece is missing, or where it was the caller who spoke on or somebody who called the lamp: there the wait was right
THE WAY IS OPEN, if both pieces are there in over half of those held back for somebody else's line; else it is CLOSED. Set before any run."""
import contextlib, io, json, os, pathlib, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import where_it_lies as lies  # noqa: E402

HELD_MS, KEPT_MS, COUNTED_MS, NEW_MS = 1_000, 1_200, 1_800, 800


def alone(since, until, others):
    """The stretches of [since, until] in which none of the others speaks."""
    out, at = [], since
    for a, b in sorted(others):
        if b <= at or a >= until:
            continue
        if a > at:
            out.append((at, a))
        at = max(at, b)
    return out + ([(at, until)] if at < until else [])


def look(case, one):
    """What could be told of an answer that was held back, or None where it was not. All in the list's own ms."""
    since, until, others = lies.request_of(case["said"])
    ready = until + sum(one[x] for x in lies.STATIONS[:lies.STATIONS.index("turn")])
    held = next((x for x in sorted(others, key=lambda x: x["from"]) if x["from"] <= ready < x["to"]), None)
    if one["turn"] <= HELD_MS or held is None:
        return None
    call = next(x for x in sorted((x for x in case["said"] if x.get("from") and x.get("to")), key=lambda x: x["from"]) if lies.CALL.search(x.get("words") or ""))
    span = lambda its: [(x["from"], x["to"]) for x in its]  # noqa: E731
    # The request may be more than one sentence of the caller's; the silence between them is no sound of theirs.
    own = [x for x in case["said"] if x.get("from") and x.get("to") and x not in others]
    piece = max((b - a for x in own for a, b in alone(x["from"], x["to"], span(others))), default=0)
    third = span(x for x in others if x is not held and x.get("voice") != held.get("voice"))
    new = next((a + NEW_MS for a, b in alone(max(held["from"], until), held["to"], third) if b - a >= NEW_MS), None)
    right = held.get("voice") == call.get("voice") or bool(lies.CALL.search(held.get("words") or ""))
    can = piece >= KEPT_MS and new is not None
    won = 0 if right or not can else max(0, one["turn"] - max(0, new - ready))
    return {"id": one["id"], "all": one["all"], "turn": one["turn"], "right": right, "piece": piece, "new": new is not None, "told": None if new is None else new - ready, "can": can, "won": won}


def tell(run):
    some, none = lies.read(run)
    cases = {}
    for case in lies.rows_of(os.path.join(run, "cases.jsonl")):
        if case.get("id") in cases:
            sys.exit("a case stands twice in the list: no count")
        cases[case.get("id")] = case
    unnamed = sum(not x.get("voice") for one in some for x in cases[one["id"]]["said"])
    held = [x for x in (look(cases[one["id"]], one) for one in some) if x]
    theirs, s = [x for x in held if not x["right"]], lambda ms: "-" if ms is None else f"{ms / 1000:.1f}"
    won = {x["id"]: x["won"] for x in held}
    print(f"## {len(some)} answered, {len(none)} not; held back over {HELD_MS / 1000:.0f} s inside another's sentence: {len(held)}, of them rightly {len(held) - len(theirs)}; sentences without a voice's name: {unnamed}\n")
    print("| | s in all | waited | the wait was right | the caller's piece alone | the newer piece | told at | won |\n|---|---:|---:|---|---:|---|---:|---:|")
    for x in sorted(held, key=lambda x: -x["all"]):
        print(f"| {x['id'][-12:]} | {s(x['all'])} | {s(x['turn'])} | {'yes' if x['right'] else 'no'} | {s(x['piece'])} | {'yes' if x['new'] else 'no'} | {s(x['told'])} | {s(x['won'])} |")
    both = sum(x["can"] for x in theirs)
    print(f"\nof the {len(theirs)} for somebody else: the caller's piece from {KEPT_MS / 1000} s {sum(x['piece'] >= KEPT_MS for x in theirs)}, from {COUNTED_MS / 1000} s {sum(x['piece'] >= COUNTED_MS for x in theirs)}; the newer piece {sum(x['new'] for x in theirs)}; **both {both}**")
    print(f"of the {len(held) - len(theirs)} where the wait was right, both pieces: {sum(x['can'] for x in held if x['right'])} (there a mistake talks over them)")
    print(f"later than {lies.SLOW_MS / 1000:.0f} s: {sum(one['all'] > lies.SLOW_MS for one in some)} today, {sum(one['all'] - won.get(one['id'], 0) > lies.SLOW_MS for one in some)} at best")
    print("**" + ("NONE HELD BACK" if not theirs else "THE WAY IS OPEN" if 2 * both > len(theirs) else "CLOSED") + "**")
    return held


def test():
    W, cases, bus = 1_800_000_000_000, [], []

    def case(n, others, more=()):
        """The caller speaks for 2 s, the answer is ready 1 s later, and the voice begins 100 ms behind the first of the others."""
        t, line, sound = n * 60_000, f"l{n}", others[0][1] + 100
        say = lambda a, b, voice, words="y": {"from": W + t + a, "to": W + t + b, "voice": voice, "words": words}  # noqa: E731
        cases.append({"id": f"c{n}", "said": [say(0, 2000, "a", "Hey Lamp, x?"), *(say(*x) for x in [*others, *more])], "events": []})
        put = lambda topic, at, **b: bus.append({"t": topic, "at": W + t + at, "b": {**b, "at_us": (t + at) * 1000}})  # noqa: E731
        put("hearing/line", 300, line=line, start_us=t * 1000, final=False)
        put("hearing/turn", 2500, line=line, state="ended")
        put("hearing/line", 2600, line=line, start_us=t * 1000, final=True, sound={"for_ms": 2000})
        put("call/verdict", 2700, line=line, called={"open": True}, settled=True)
        put("mind/decision", 3000, id=f"d{n}", cause="line", cause_id=line)
        put("act/progress", sound, kind="speech", status="started", cause=f"d{n}", took_ms=sound - 3000)

    case(1, [(2500, 6000, "b")])                                  # told at 3.3 s, 0.3 behind ready: 2.7 of 3.0 won
    case(2, [(2100, 6000, "b")])                                  # told before the answer was ready: all of it won
    case(3, [(2500, 6000, "b")], [(900, 1400, "b")])              # the caller is never alone for 1.2 s
    case(4, [(2500, 6000, "b")], [(2600, 6000, "c")])             # a third voice all along the newer piece
    case(5, [(2500, 6000, "b", "Lamp, and me?")])                 # for the lamp: the wait was right
    case(6, [(2500, 3600, "b")])                                  # waited 0.6 s: not held back
    case(7, [(1500, 6000, "b")])                                  # begins over the caller: the newer piece counts from their end
    with tempfile.TemporaryDirectory() as run:
        for name, its in (("cases.jsonl", cases), ("bus.jsonl", bus)):
            pathlib.Path(run, name).write_text("\n".join(map(json.dumps, its)))
        shown = io.StringIO()
        with contextlib.redirect_stdout(shown):
            got = {x["id"]: x for x in tell(run)}
    assert list(got) == ["c1", "c2", "c3", "c4", "c5", "c7"], got
    assert {name: round(x["won"]) for name, x in got.items()} == {"c1": 2700, "c2": 3000, "c3": 0, "c4": 0, "c5": 0, "c7": 3000}, got
    assert [x["can"] for x in got.values()] == [True, True, False, False, True, True] and [x["right"] for x in got.values()] == [False] * 4 + [True, False]
    assert got["c3"]["piece"] == 900 and got["c7"]["piece"] == 1500 and got["c4"]["told"] is None, got
    assert "**both 3**" in shown.getvalue() and "THE WAY IS OPEN" in shown.getvalue() and "6 today, 3 at best" in shown.getvalue(), shown.getvalue()
    print("the test is green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) == 2:
        tell(sys.argv[1])
    else:
        sys.exit(__doc__)
