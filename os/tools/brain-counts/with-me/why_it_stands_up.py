#!/usr/bin/env python3
"""A folded lamp stands up. What had been told in the seconds before? (Light on #13165, 30 Dec: in the hour alone it stood up five times "and nobody had told it to", print 3513; each is a move of 12 cm, and then it stays up.)
No model, no word anybody said, no name but the lamp's own moves'.

    why_it_stands_up.py --day YYYY-MM-DD --from HH:MM --to HH:MM FILE...      with world/state, act/request, act/progress, call/verdict, attention/focus, thought/step, speaker/played
    why_it_stands_up.py --test

*It stands up*: `world/state`'s `self.posture.stand` is `rising` for the first time after it was `folded`. By the body's code (`body.rs`, at `bdf4432363`) three things lift one that had been asked down: any gesture, whoever asks for it ("a move stands a folded lamp up first, and it
then stays up until one asks it down"), a line taken for the lamp's (`addressed`), and a tap (`woken`). So, for each: everything of these kinds that was told in the `BEFORE` s before, and how long before.

And *by chance*: how often the same kind was told in the `BEFORE` s before any second in which it lay folded. **Bar, set before the run: a kind stands before at least 4 of 5 of the times, and at least three times as often as by chance.** Held: that kind lifts it, and its owner gets it with the times. Missed: the list is said and no more.
"""
import argparse, bisect, collections, datetime, pathlib, sys  # noqa: E401

HERE = pathlib.Path(__file__).resolve()
sys.path.insert(0, str(HERE.parents[1] / "who-it-turns-to"))
import one_thing as ot  # noqa: E402

WORLD, ASK, ACT, VERDICT, STEP, PLAYED = "world/state", "act/request", "act/progress", "call/verdict", "thought/step", "speaker/played"
BEFORE = 10


def ours(what):
    """The name of a move, if it is one of the lamp's own; a person may have given one of theirs a name."""
    name = (what or "").rpartition(".")[2]
    source = "".join(path.read_text() for path in sorted((HERE.parents[3] / "crates/body/src").rglob("*.rs"))) if not ours.text else ours.text
    ours.text = source
    return what if name and f'"{name}"' in source else "a name not in this repository"


ours.text = ""


def told(rows):
    """([(ms, kind)], [ms of standing up], [(from, to) it lay folded]) in order"""
    out, up, down, stand, since, was = [], [], [], None, None, {}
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
            state = {"a talk opens": body.get("conversation_open") is True, "a hand is felt": ((body.get("self") or {}).get("hand") or {}).get("pushed") is True,
                     "somebody is told as there": (body.get("here") or {}).get("someone") is True, "somebody comes into view": (body.get("people_in_view") or 0) > 0}
            out += [(at, kind) for kind, so in state.items() if so and was.get(kind) is False]
            was = state
        elif topic == ASK:
            out.append((at, f"asked: {(body.get('action') or {}).get('kind')}, by {body.get('from')}"))
        elif topic == ACT and body.get("kind") == "move" and body.get("status") in ("waits", "started"):
            out.append((at, f"a move {body['status']}: {ours(body.get('what'))}, {body.get('from') or 'asked by an id'}"))
        elif topic == VERDICT:
            called = body.get("called") or {}
            out.append((at, "a line, " + ("taken for the lamp's" if called.get("open") else "not the lamp's") + (", settled" if body.get("settled") else ", not settled yet")))
        elif topic == ot.FOCUS and body.get("why") in ("called", "heard"):
            out.append((at, f"it turns its mind to somebody: {body['why']}"))
        elif topic == PLAYED:
            out.append((at, "it sounds itself"))
    if stand == "folded" and rows:
        down.append((since, rows[-1][0]))
    return sorted(out), up, down


def show(rows):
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
    assert ours("move.my grandmother's wave") == "a name not in this repository" and ours("move.fold") == "move.fold"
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
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    since, until = (datetime.datetime.combine(datetime.date.fromisoformat(args.day), datetime.time.fromisoformat(at), ot.ZONE).timestamp() * 1000 for at in (args.since, args.to))
    until += 86_400_000 * (until < since)     # past midnight
    show(ot.need(sorted((one for name in args.files for one in ot.messages(name, (WORLD, ASK, ACT, VERDICT, PLAYED)) if since <= one[0] <= until), key=lambda one: one[0]), WORLD, ASK, ACT, VERDICT))


if __name__ == "__main__":
    main()
