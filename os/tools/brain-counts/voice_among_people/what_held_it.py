#!/usr/bin/env python3
"""An answer that the voice gave up before its first word ("expired"): what held it, second by second? tests-9674 found 25 in 2,869, and in 18 of them a silence of a second and more (#13270, 8240419290).

    python3 -B -I what_held_it.py [--without] RUN...      RUN: a played list, its bus and the lamp's own files in `lamp` beside it; no model, no word printed
    python3 -B -I what_held_it.py --test

By `Desk::quiet` of `pai-speak`, an answer to a line waits for each of these, and here each moment of its wait goes to the first that holds:
  a call        a line in which somebody seems to have called the lamp, not settled yet, whether it's over or not; taken back, it's a line like any other
  they speak    somebody else's line is open and speaking
  a pause       somebody else's line is open and pausing: nobody speaks, but the line isn't over
  its own line  the caller's own line is open and spoken on in, by them or by others beside them
  no word yet   the newest line is over and `call/verdict` hasn't settled it
  nothing       none of these: its sound wasn't there, or something else sounded, or the gate held
It waits for no line that goes on beside the caller (`goes_on`), that has no word so far, or of which `call/pause` says that it's said to others, nor for its own.
Beside each kind: whether that line was the lamp's in the end. A pause of one that never was is a silence it could have had, had anybody known by then.
Of a line that leaves the older answer alone (`leaves`), of a mind that came anew and of an ear that says nothing more for half a second it knows nothing: all three hold less than is told here.
Topics: hearing/turn, act/progress, mind/decision, call/verdict, call/pause. --without: counts a list without call/pause as well; then "a pause" is told too long."""
import collections, importlib.util, json, os, re, sys, tempfile

spec = importlib.util.spec_from_file_location("voice", os.path.join(os.path.dirname(os.path.abspath(__file__)), "voice_among_people.py"))
V = importlib.util.module_from_spec(spec)
spec.loader.exec_module(V)
V.TOPICS = TOPICS = ("hearing/turn", "act/progress", "mind/decision", "call/verdict", "call/pause")
CALL, SPEAK, PAUSE, OWN, UNJUDGED, NOTHING = KINDS = ("a call", "they speak", "a pause", "its own line", "no word yet", "nothing")
SILENT = (PAUSE, UNJUDGED)
LONG_MS = 1_000


def told_by(run, without=False):
    """By one clock: the lamp's own files alone where they have it all."""
    beside, missing = os.path.join(run, "lamp"), None
    for folder in (beside, run):
        if os.path.isdir(folder) or folder == run:
            rows = sorted(V.messages(folder), key=lambda row: row[0])
            missing = set(TOPICS) - {topic for _, topic, _ in rows} - ({"call/pause"} if without else set())
            if not missing:
                return rows
    raise LookupError(", ".join(sorted(missing)))


root = lambda ask: re.sub(r"(-p\d+)?(-s\d+)?$", "", ask)


def given_up(rows):
    """The first try of an answer to a line: (its decision, its lines, from, to) where it ended "expired" with nothing heard; and how many answers there are."""
    lines, tries = collections.defaultdict(set), {}
    for at, topic, body in rows:
        if topic == "mind/decision" and body.get("cause") == "line":
            lines[body["id"]] |= {body.get("cause_id"), *(body.get("also") or [])} - {None}
        elif topic == "act/progress" and body.get("kind") == "speech" and body.get("what") == "say" and body.get("status") in ("stopped", "done", "failed"):
            tries.setdefault(root(body["id"]), (at, body))
    found = [(of, lines[of], at - (body.get("took_ms") or 0), at) for of, (at, body) in tries.items()
             if of in lines and body.get("why") == "expired" and not body.get("heard") and not body.get("began")]
    return found, sum(of in lines for of in tries)


def held(rows, own, since, to):
    """The wait in pieces: (kind, line, ms), one behind the other."""
    talks = newest = before = others = wordless = None
    goes_on, called, open_, out, last = set(), [], [], [], since

    def now():
        there = lambda line: line in goes_on or line in (others, wordless)
        call = next((line for line in called if line not in own), None)
        if call:
            return CALL, call
        if talks and not there(talks[0]) and not (talks[0] in own and talks[1] == "pausing"):
            return (OWN if talks[0] in own else PAUSE if talks[1] == "pausing" else SPEAK), talks[0]
        for line in (newest, before if newest in goes_on else None):
            if line in open_ and line not in own and not there(line):
                return UNJUDGED, line
        return NOTHING, None

    for at, topic, body in rows:
        if at > to:
            break
        if at > last:
            out.append((*now(), at - last))
            last = at
        line = body.get("line")
        if topic == "hearing/turn":
            if body.get("words") is False:
                wordless = line
            elif body.get("words") and wordless == line:
                wordless = None
            if body["state"] == "ended":
                talks = None if talks and talks[0] == line else talks
                if body.get("words") is False and line in open_:
                    open_.remove(line)
                continue
            if newest != line:
                before = newest if newest not in goes_on else before
                newest = line
                open_.append(line)
            goes_on.discard(line)
            if body["state"] == "goes_on":
                goes_on.add(line)
            talks = (line, body["state"])
        elif topic == "call/pause":
            if body.get("to_others"):
                others = line
            elif body.get("to_others") is False and others == line:
                others = None
        elif topic == "call/verdict":
            is_open = body["called"]["open"]
            if is_open:
                others, wordless = (None if one == line else one for one in (others, wordless))
            if is_open and not body.get("settled") and body.get("again") is None and body.get("kind") not in ("stop", "pause") and line not in called:
                called.append(line)
            if body.get("settled") or not is_open and body.get("again") is None:
                called = [one for one in called if one != line]
            if body.get("settled"):
                open_ = [one for one in open_ if one != line]
    if to > last:
        out.append((*now(), to - last))
    # What stands behind each other of one kind and one line is one piece.
    joined = []
    for kind, line, ms in out:
        if joined and joined[-1][:2] == (kind, line):
            joined[-1] = (kind, line, joined[-1][2] + ms)
        else:
            joined.append((kind, line, ms))
    return joined


def count(rows):
    found, answers = given_up(rows)
    ours = {}
    for _, topic, body in rows:
        if topic == "call/verdict" and body.get("settled"):
            ours[body["line"]] = body["called"]["open"]
    return answers, [(of, held(rows, own, since, to), ours) for of, own, since, to in found]


def tell(lists, out=print):
    every = [(name, of, pieces, ours) for name, _, some in lists for of, pieces, ours in some]
    whole = sum(ms for *_, pieces, _ in every for _, _, ms in pieces) or 1
    out(f"{len(lists)} lists, {sum(answers for _, answers, _ in lists)} answers to a line; given up before a word at the first try: {len(every)}\n")
    out("| what held it | seconds in all | of 100 | the longest single piece | in how many a second and more at a stretch | that line was somebody else's in the end, seconds |\n|---|---:|---:|---:|---:|---:|")
    for kind in KINDS:
        its = [(line, ms, ours) for *_, pieces, ours in every for one, line, ms in pieces if one == kind]
        long = sum(any(one == kind and ms >= LONG_MS for one, _, ms in pieces) for *_, pieces, _ in every)
        theirs = "" if kind == NOTHING else f"{sum(ms for line, ms, ours in its if ours.get(line) is False) / 1000:.1f}"
        out(f"| {kind} | {sum(ms for _, ms, _ in its) / 1000:.1f} | {100 * sum(ms for _, ms, _ in its) / whole:.0f} | {max((ms for _, ms, _ in its), default=0) / 1000:.1f} | {long} | {theirs} |")
    silent = [any(kind in SILENT and ms >= LONG_MS and ours.get(line) is False for kind, line, ms in pieces) for *_, pieces, ours in every]
    out(f"\nA pause or no word yet, a second and more at a stretch, of a line that was somebody else's: **{sum(silent)} of {len(every)}**")
    out("\n| list | answer | " + " | ".join(KINDS) + " |\n|---|---|" + "---:|" * len(KINDS))
    for name, of, pieces, _ in every:
        out(f"| {name} | {of} | " + " | ".join(f"{sum(ms for one, _, ms in pieces if one == kind) / 1000:.1f}" for kind in KINDS) + " |")


def test():
    turn = lambda at, line, state, words=None: (at, "hearing/turn", {"line": line, "state": state, "words": words})
    verdict = lambda at, line, is_open, done=True, **more: (at, "call/verdict", {"line": line, "settled": done, "called": {"open": is_open}, **more})
    say = lambda at, ask, why="expired", heard=0: (at, "act/progress", {"kind": "speech", "what": "say", "status": "stopped", "id": ask, "why": why, "heard": heard, "took_ms": 10_000})
    mind = lambda ask, line: (0, "mind/decision", {"id": ask, "cause": "line", "cause_id": line})
    sofar = lambda at, line, others: (at, "call/pause", {"line": line, "to_others": others})
    base = [mind("d-1", "q"), turn(0, "q", "speaking"), turn(900, "q", "ended", True), verdict(950, "q", True)]
    rows = base + [turn(3000, "x", "speaking"), turn(5000, "x", "pausing", True), turn(6500, "x", "resumed"), turn(8000, "x", "ended", True), verdict(9500, "x", False), say(11_000, "d-1-s1")]
    answers, [(of, pieces, ours)] = count(rows)
    assert answers == 1 and of == "d-1" and pieces == [(NOTHING, None, 2000), (SPEAK, "x", 2000), (PAUSE, "x", 1500), (SPEAK, "x", 1500), (UNJUDGED, "x", 1500), (NOTHING, None, 1500)], pieces
    # Known by its first pause to be said to others, it holds nothing from there on.
    known = sorted(rows + [sofar(5200, "x", True)], key=lambda row: row[0])
    assert count(known)[1][0][1] == [(NOTHING, None, 2000), (SPEAK, "x", 2000), (PAUSE, "x", 200), (NOTHING, None, 5800)], count(known)
    # Nor does a voice that goes on, or a cough.
    for state, words in (("goes_on", None), ("speaking", False)):
        assert count(base + [turn(3000, "x", state, words), say(11_000, "d-1-s1")])[1][0][1] == [(NOTHING, None, 10_000)], state
    # A call that isn't settled holds until it is, over or not.
    called = base + [turn(2000, "y", "speaking"), verdict(3000, "y", True, False), turn(4000, "y", "ended", True), verdict(7000, "y", False), say(11_000, "d-1-s1")]
    assert count(called)[1][0][1] == [(NOTHING, None, 1000), (SPEAK, "y", 1000), (CALL, "y", 4000), (NOTHING, None, 4000)], count(called)
    # Taken back before it's settled, it's no call any more, but still a line without a word.
    back = sorted(called + [verdict(4500, "y", False, False)], key=lambda row: row[0])
    assert count(back)[1][0][1] == [(NOTHING, None, 1000), (SPEAK, "y", 1000), (CALL, "y", 1500), (UNJUDGED, "y", 2500), (NOTHING, None, 4000)], count(back)
    on = base + [turn(2000, "q", "resumed"), turn(5000, "q", "pausing"), say(11_000, "d-1-s1")]
    assert count(on)[1][0][1] == [(NOTHING, None, 1000), (OWN, "q", 3000), (NOTHING, None, 6000)], count(on)
    # Its own line's pause holds nothing; one that was heard, or ended otherwise, isn't counted.
    own = base + [turn(2000, "q", "pausing"), say(11_000, "d-1-s1")]
    assert count(own)[1][0][1] == [(NOTHING, None, 10_000)], count(own)
    assert count(base + [say(11_000, "d-1-s1", heard=4)]) == (1, []) and count(base + [say(11_000, "d-1-s1", "user_interrupted")]) == (1, [])
    said = []
    tell([("a", *count(rows))], said.append)
    assert any("**1 of 1**" in one for one in said) and "| a pause | 1.5 | 15 | 1.5 | 1 | 1.5 |" in said, said
    # The bus alone has no call/pause: it's told, and the lamp's files beside it have all.
    with tempfile.TemporaryDirectory() as run:
        write = lambda name, some: open(os.path.join(run, name), "w").writelines(json.dumps({"t": topic, "at": at, "b": body}) + "\n" for at, topic, body in some)
        write("bus.jsonl", rows)
        try:
            told_by(run)
            raise AssertionError("no call/pause, and not said")
        except LookupError as why:
            assert str(why) == "call/pause", why
        assert count(told_by(run, True))[0] == 1
        os.mkdir(os.path.join(run, "lamp"))
        write("lamp/all.jsonl", known)
        assert count(told_by(run)) == count(known)
    print("ok")


def main():
    runs, without = [one for one in sys.argv[1:] if not one.startswith("--")], "--without" in sys.argv
    if "--test" in sys.argv:
        return test()
    if not runs:
        sys.exit(__doc__)
    lists = []
    for run in runs:
        name = os.path.basename(run.rstrip("/"))
        try:
            lists.append((name, *count(told_by(run, without))))
        except LookupError as why:
            print(f"{name}: NOT COUNTED, not in it: {why}")
    tell(lists)


if __name__ == "__main__":
    main()
