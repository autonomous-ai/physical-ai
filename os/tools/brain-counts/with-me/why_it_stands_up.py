#!/usr/bin/env python3
"""A folded lamp stands up. What had been told in the seconds before? (Light on #13165, 30 Dec: in the hour alone it stood up five times "and nobody had told it to", print 3513; each is a move of 12 cm, and then it stays up.)
No model, no word anybody said, no name but the lamp's own moves'.

    why_it_stands_up.py --day YYYY-MM-DD --from HH:MM --to HH:MM FILE...      with world/state, act/request, act/progress, call/verdict, attention/focus, thought/step, speaker/played
    why_it_stands_up.py --test

*It stands up*: `world/state`'s `self.posture.stand` is `rising` for the first time after it was `folded`. By the body's code (`body.rs`, at `bdf4432363`) three things lift one that had been asked down: any gesture, whoever asks for it ("a move stands a folded lamp up first, and it
then stays up until one asks it down"), a line taken for the lamp's (`addressed`), and a tap (`woken`). So, for each: everything of these kinds that was told in the `BEFORE` s before, and how long before.

And *by chance*: how often the same kind was told in the `BEFORE` s before any second in which it lay folded. **First run, the hour alone of 30 Dec (print 3538):** seven times. By the letter of the bar the light `pai-expression` asks for held it, 6 of 7, and that comes with the waking, not before it: *so the bar can be held by what goes along.* A line taken for the lamp's stood before 5 of 7, by chance 0 of 100, and the other two had an act or a skill of the thinking's own half a second before.
So the summary says now what of the three the code names came first: *a line taken for the lamp's*, else *a wish of its own for the body* (`act`, `body`, `skill`), else *neither*.

And of the times behind a line taken for the lamp's: *by its name* (`name_confirmed`, in any word on that line so far) or not, and *a face in view* (`people_in_view`) in the `BEFORE` s before or within `BEFORE` s after, or none (added 30 Dec, 3:25). One with neither is a lamp that gets up for words from nowhere:
that it answers them is right, but does anybody there see it stand?

*The other lamp's* (added 30 Dec, 7:40): a second lamp stands in that room and says its trouble sentences over and over, and ours takes them for calls, 109 of 142 in one hour. Told by their words, as hear-m2 does (`their_lines.py`, 8bbb8ad3d8): for sorting a count alone, never for the lamp, and no word is printed.
With it in the room the times it got up for a person are those *without* these.

And of those behind a wish of its own (added 30 Dec, 5:35): how many within `BEFORE` s of a `move.fold` that began before that wish, so *it had just begun to lie down*. By prints 3559 and 3560 six of eight. A thought that waits until it has seen what its last act did (`turning.rs`, contract 0.558) shouldn't do that:
And for each of these (Brain Loop's question, 5:39): how it stood as the thought *began* that the wish came from (`act/request`'s `cause` is its id), by the last `world/state` before, and whether the clock or something that happened had begun it. *Folding* or *standing*: it couldn't know, and the wait mends it if the clock had begun it. *Folded*: it knew.
*But the wait steps aside where something new is there* (Quiet 2, 30 Dec, 5:51), and outside a talk that is just when it is asked what it wants to do. So a row for each: whether a talk was open as that thought began, and, with `--record` (the folder with `day.*.jsonl`), whether its page said "Something is new since you last chose".
**The wait mends those by the clock, not lying yet, with nothing new, and no others.** The step's id stands beside it, for whoever wants to look what the new thing was.
**bar for the first day with it: at most 1 in 10 of the times it got up by its own wish, over ten and more.**

**Bar, set before the run: a kind stands before at least 4 of 5 of the times, and at least three times as often as by chance.** Held: that kind lifts it, and its owner gets it with the times. Missed: the list is said and no more.
"""
import argparse, bisect, collections, datetime, json, pathlib, re, sys  # noqa: E401

HERE = pathlib.Path(__file__).resolve()
sys.path.insert(0, str(HERE.parents[1] / "who-it-turns-to"))
import one_thing as ot  # noqa: E402
import with_me  # noqa: E402

WORLD, ASK, ACT, VERDICT, STEP, PLAYED = "world/state", "act/request", "act/progress", "call/verdict", "thought/step", "speaker/played"
BEFORE = 10


def ours(what):
    """The name of a move, if it is one of the lamp's own; a person may have given one of theirs a name."""
    name = (what or "").rpartition(".")[2]
    crates = HERE.parents[3] / "crates"
    if ours.text is None:
        ours.text = "".join(path.read_text() for crate in ("body", "act", "expression", "msgs") for path in sorted((crates / crate / "src").rglob("*.rs")))
    if not ours.text:
        return "a move, its name not looked up"       # only this folder was taken along, as on the PM's Mac (print 3537)
    return what if name and f'"{name}"' in ours.text else "a name not in this repository"


ours.text = None


def told(rows):
    """([(ms, kind)], [ms of standing up], [(from, to) it lay folded]) in order"""
    out, up, down, stand, since, was = [], [], [], None, None, {}
    by_name, faces, stands, steps, asks, ahead = {}, [], [], {}, [], None
    lines, theirs = {}, {}
    for at, topic, body in rows:
        if topic == WORLD:
            now = ((body.get("self") or {}).get("posture") or {}).get("stand")
            if now == "folded" and stand != "folded":
                since = at
            if stand == "folded" and now not in ("folded", None):
                down.append((since, at))
                if now == "rising":
                    up.append(at)
            stand = now or stand
            stands.append((at, stand, body.get("conversation_open") is True))
            if body.get("people_in_view"):
                faces.append(at)
            state = {"a talk opens": body.get("conversation_open") is True, "a hand is felt": ((body.get("self") or {}).get("hand") or {}).get("pushed") is True,
                     "somebody is told as there": (body.get("here") or {}).get("someone") is True, "somebody comes into view": (body.get("people_in_view") or 0) > 0}
            out += [(at, kind) for kind, so in state.items() if so and was.get(kind) is False]
            was = state
        elif topic == LINE and body.get("words"):
            lines[body.get("line")] = other_lamps(body["words"])
        elif topic == STEP and body.get("id"):
            steps[body["id"]] = (body.get("at_us"), body.get("cause") or "not said")
        elif topic == ASK:
            if body.get("at_us"):
                ahead = at - body["at_us"] / 1000      # it is said as it is stamped
            if body.get("from") == "thought" and (body.get("action") or {}).get("kind") in ("act", "body", "skill"):
                asks.append((at, body.get("cause"), ahead))
            out.append((at, f"asked: {(body.get('action') or {}).get('kind')}, by {body.get('from')}"))
        elif topic == ACT and body.get("kind") == "move" and body.get("status") in ("waits", "started"):
            out.append((at, f"a move {body['status']}: {ours(body.get('what'))}, {body.get('from') or 'asked by an id'}"))
        elif topic == VERDICT:
            called = body.get("called") or {}
            if called.get("open"):
                theirs[at] = body.get("line")
                by_name[at] = bool(body.get("name_confirmed"))      # `why: name` can be a sound alone
            out.append((at, "a line, " + ("taken for the lamp's" if called.get("open") else "not the lamp's") + (", settled" if body.get("settled") else ", not settled yet")))
        elif topic == ot.FOCUS and body.get("why") in ("called", "heard"):
            out.append((at, f"it turns its mind to somebody: {body['why']}"))
        elif topic == PLAYED:
            out.append((at, "it sounds itself"))
    if stand == "folded" and rows:
        down.append((since, rows[-1][0]))
    told.other = {at for at, line in theirs.items() if lines.get(line)}
    told.by_name, told.faces, told.stands, told.steps, told.asks = by_name, faces, stands, steps, asks
    return sorted(out), up, down


LINE = "hearing/line"
ITS = set("sorry i couldn't could you ask me again in a moment my thoughts are slow just now answer that asking the to i'm can't reach internet".split())
SURE = {"sorry", "again", "slow", "answer", "thoughts", "ask"}


def other_lamps(words):
    """Whether three in four of these words are of the other lamp's trouble sentences (hear-m2's measure: 8 of 2,988 lines of a day without it)."""
    said = re.findall(r"[a-z']+", (words or "").lower())
    return bool(said) and sum(word in ITS for word in said) / len(said) >= 0.75 and bool(SURE & set(said))


NEW = "Something is new since you last chose"


def pages(record, ids):
    """{id: whether its page said that something was new} of these steps; no word of a page goes on from here."""
    out, anywhere = {}, 0
    for row in with_me.rows(record):
        new = NEW in json.dumps(row, ensure_ascii=False)
        anywhere += new
        if row.get("id") in ids:
            out[row["id"]] = out.get(row["id"], False) or new
    print(f"\n*In the record {anywhere} rows say that something was new.*" + ("" if anywhere else " **None at all, so by this nothing can be said of it.**"))
    return out if anywhere else {}


def show(rows, record=None):
    events, up, down = told(rows)
    kinds = collections.defaultdict(list)
    for at, kind in events:
        kinds[kind].append(at)

    def last(kind, at):
        """How long before `at`, in s, the last of its kind was told; None if longer than `BEFORE`."""
        n = bisect.bisect_right(kinds[kind], at) - 1
        return (at - kinds[kind][n]) / 1000 if n >= 0 and at - kinds[kind][n] <= BEFORE * 1000 else None
    lay = [at for since, until in down for at in range(int(since) + BEFORE * 1000, int(until), 1000)]
    print(f"it stood up {len(up)} times, and lay folded {sum(b - a for a, b in down) / 60_000:.0f} min\n")
    print(f"| it stood up at | what had been told in the {BEFORE} s before, and how long before |\n|---|---|")
    for at in up:
        near = sorted((ago, kind) for kind in kinds if (ago := last(kind, at)) is not None)
        print(f"| {datetime.datetime.fromtimestamp(at / 1000, ot.ZONE):%H:%M:%S} | " + (" · ".join(f"{kind} {ago:.1f}" for ago, kind in near) or "**nothing**") + " |")
    first = collections.Counter()
    for at in up:
        near = {kind for kind in kinds if last(kind, at) is not None}
        first["a line taken for the lamp's" if any(kind.startswith("a line, taken") for kind in near) else "a wish of its own, for an act, a move or a skill" if any(kind.startswith(("asked: act,", "asked: body,", "asked: skill,")) and kind.endswith("by thought") for kind in near) else "neither"] += 1
    print("\n- **what the code names as lifting it:** " + " · ".join(f"{kind} {n}" for kind, n in first.most_common()) + f", of {len(up)}")
    show.first = first
    lifted = collections.Counter()
    for at in up:
        named = [so for when, so in told.by_name.items() if 0 <= at - when <= BEFORE * 1000]
        if named:
            lifted["by its name" if any(named) else "without its name", "a face in view" if any(abs(at - when) <= BEFORE * 1000 for when in told.faces) else "nobody in view"] += 1
    print("- of those behind a line: " + (" · ".join(f"{name}, {face} {n}" for (name, face), n in lifted.most_common()) or "none"))
    show.lifted = lifted
    show.other = sum(any(0 <= at - when <= BEFORE * 1000 for when in told.other) for at in up)
    print(f"- of those behind a line, the other lamp's by its words: {show.other}")
    own, again, how, cases = 0, 0, collections.Counter(), []
    for at in up:
        near = {kind: last(kind, at) for kind in kinds if last(kind, at) is not None}
        wishes = [ago for kind, ago in near.items() if kind.startswith(("asked: act,", "asked: body,", "asked: skill,")) and kind.endswith("by thought")]
        if wishes and not any(kind.startswith("a line, taken") for kind in near):
            own += 1
            folds = [ago for kind, ago in near.items() if kind.startswith("a move started: move.fold")]
            if folds and max(folds) > min(wishes):
                again += 1
                asked_at, cause, ahead = next(one for one in reversed(told.asks) if one[0] <= at)
                began_us, by = told.steps.get(cause, (None, "not known"))
                stood = None if began_us is None or ahead is None else bisect.bisect_right(told.stands, (began_us / 1000 + ahead, "~", True)) - 1
                known = stood is not None and stood >= 0
                how[told.stands[stood][1] if known else "not known", by] += 1
                cases.append((at, told.stands[stood][1] if known else "not known", by, told.stands[stood][2] if known else None, cause))
    print(f"- of the {own} for a wish of its own, just after it had begun to lie down: {again}")
    if again:
        print("  - as the thought of that wish began: " + " · ".join(f"it was {stand}, begun by {'the clock' if by == 'clock' else 'something that happened' if by == 'change' else by} {n}" for (stand, by), n in how.most_common()))
        fresh = pages(record, {case[4] for case in cases}) if record else {}
        say = lambda so: "not known" if so is None else "yes" if so else "no"  # noqa: E731
        print("\n| it got up again | as the thought of that wish began, it was | begun by | a talk open | told that something is new | the wait would hold it back | the step |\n|---|---|---|---|---|---|---|")
        for at, stand, by, talk, cause in cases:
            new = fresh.get(cause)
            held_back = False if by != "clock" or stand not in ("standing", "folding") or new else None if new is None else True
            print(f"| {datetime.datetime.fromtimestamp(at / 1000, ot.ZONE):%H:%M:%S} | {stand} | {by} | {say(talk)} | {say(new)} | {say(held_back)} | {cause} |")
        print()
    show.again, show.how, show.cases = (own, again), dict(how), cases
    print(f"\n| told in the {BEFORE} s before | of {len(up)} times | by chance, of 100 folded seconds | |\n|---|---:|---:|---|")
    held = []
    for kind in sorted(kinds, key=lambda kind: -sum(last(kind, at) is not None for at in up)):
        n, chance = sum(last(kind, at) is not None for at in up), sum(last(kind, at) is not None for at in lay) / max(len(lay), 1)
        if n:
            fits = len(up) >= 5 and n * 5 >= len(up) * 4 and n / len(up) >= 3 * chance
            held += [kind] * fits
            print(f"| {kind} | {n} | {100 * chance:.0f} | {'**held**' if fits else ''} |")
    print("\n- a kind before 4 of 5, and three times chance: " + ("too few to say" if len(up) < 5 else "; ".join(held) if held else "**missed**"))
    return held


def test():
    s = 1000
    say = lambda at, stand, **more: (at * s, WORLD, {"self": {"posture": {"stand": stand}, **more}, "conversation_open": False})  # noqa: E731
    rows = []
    for n in range(5):
        t = 200 * n
        rows += [say(t + at, "folded" if at < 100 else "rising" if at < 104 else "standing" if at < 190 else "folding") for at in range(200)]
        rows += [((t + 97) * s, ACT, {"kind": "move", "status": "started", "what": "move.called", "from": "reflex"})] + [((t + at) * s, VERDICT, {"settled": True}) for at in range(5, 200, 9)]
    rows.sort(key=lambda row: row[0])
    events, up, down = told(rows)
    assert up == [(200 * n + 100) * s for n in range(5)] and len(down) == 5, (up, down)
    assert show(rows) == [f"a move started: {ours('move.called')}, reflex"], "the lines come as often anyway"
    assert show([row for row in rows if row[1] != ACT]) == [] and show(rows[:300]) == []
    there, ours.text = ours.text, '"fold"'
    assert ours("move.my grandmother's wave") == "a name not in this repository" and ours("move.fold") == "move.fold"
    ours.text = ""
    assert "fold" not in ours("move.fold"), "without the sources no name is told"
    ours.text = there
    lifted = [*rows, *((row[0], VERDICT, {"called": {"open": True}}) for row in rows if row[1] == ACT and row[0] < 300 * s), (497 * s, ASK, {"from": "thought", "action": {"kind": "act"}})]
    show(sorted(lifted, key=lambda row: row[0]))
    assert dict(show.first) == {"a line taken for the lamp's": 2, "a wish of its own, for an act, a move or a skill": 1, "neither": 2}, show.first
    assert other_lamps("Sorry, my thoughts are slow just now. Ask me again in a moment.") and not other_lamps("Can you ask Tom about the answer?") and not other_lamps("in a moment") and not other_lamps(None)
    assert show.other == 0
    show([*((at, topic, {**body, "line": "v-1"} if topic == VERDICT and body.get("called") and at < 150 * s else body) for at, topic, body in sorted(lifted, key=lambda row: row[0])), (1000 * s, LINE, {"line": "v-1", "words": "Ask me again in a moment."})])
    assert show.other == 1, show.other
    seen = [(row[0], WORLD, {**row[2], "people_in_view": 1}) if row[1] == WORLD and row[0] < 150 * s else (row[0], VERDICT, {**row[2], "name_confirmed": True}) if row[1] == VERDICT and row[2].get("called") and row[0] > 150 * s else row for row in sorted(lifted, key=lambda row: row[0])]
    show(seen)
    assert dict(show.lifted) == {("without its name", "a face in view"): 1, ("by its name", "nobody in view"): 1}, show.lifted
    fold = [(496 * s, ACT, {"kind": "move", "status": "started", "what": "move.fold"}), (92 * s, ASK, {"from": "thought", "action": {"kind": "body"}})]
    show(sorted([row for row in sorted(lifted, key=lambda row: row[0]) if row[1] != ACT and not (row[1] == VERDICT and row[2].get("called"))] + fold, key=lambda row: row[0]))
    assert show.again == (2, 1), "one wish behind its own lying down, one without: %s of %s" % show.again[::-1]
    assert show.how == {("not known", "not known"): 1}
    knew = lambda began: [*sorted([row for row in sorted(lifted, key=lambda row: row[0]) if row[1] not in (ACT, ASK) and not (row[1] == VERDICT and row[2].get("called"))] + fold[:1] + [((began + 2.9) * s, STEP, {"id": "s-9", "at_us": int((began - 90) * 1e6), "cause": "clock"}), (497 * s, ASK, {"from": "thought", "cause": "s-9", "at_us": int((497 - 90) * 1e6), "action": {"kind": "act"}})], key=lambda row: row[0])]  # noqa: E731
    show(knew(494))
    assert show.how == {("folded", "clock"): 1}, show.how
    import tempfile
    with tempfile.TemporaryDirectory() as folder:
        for page, other, want in ((NEW, "x", {"s-9": True}), ("x", NEW, {"s-9": False}), ("x", "x", {})):
            (pathlib.Path(folder) / "day.1.jsonl").write_text("".join(json.dumps({"id": name, "by": "stream", "what": "facts", "words": {"text": f"a {text} what to do."}}) + "\n" for name, text in (("s-9", page), ("s-8", other))))
            assert pages(folder, {"s-9"}) == want, (page, other, want)
    show([(at, topic, {"self": {"posture": {"stand": "folding"}}}) if topic == WORLD and 493 * s <= at < 495.5 * s else (at, topic, body) for at, topic, body in knew(494)])
    assert show.how == {("folding", "clock"): 1} and show.cases[0][1:] == ("folding", "clock", False, "s-9"), show.cases
    # Standing already, or folding and up again before it was down, is no standing up from its fold.
    assert told([say(1, "standing"), say(2, "folding"), say(3, "rising")])[1] == []
    print("test: green")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser()
    ask.add_argument("--day", required=True)
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", required=True)
    ask.add_argument("--record", help="the folder with day.*.jsonl")
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    since, until = (datetime.datetime.combine(datetime.date.fromisoformat(args.day), datetime.time.fromisoformat(at), ot.ZONE).timestamp() * 1000 for at in (args.since, args.to))
    until += 86_400_000 * (until < since)     # past midnight
    if args.record:
        ot.need_thoughts(with_me.rows(args.record), since, until)
    show(ot.need(sorted((one for name in args.files for one in ot.messages(name, (WORLD, ASK, ACT, VERDICT, PLAYED, STEP, LINE)) if since <= one[0] <= until), key=lambda one: one[0]), WORLD, ASK, ACT, VERDICT), args.record)


if __name__ == "__main__":
    main()
