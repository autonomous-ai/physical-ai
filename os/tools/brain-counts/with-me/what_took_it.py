#!/usr/bin/env python3
"""The thinking names a thing and the head turns to it. In 26 to 42 of 100 it stood there, and within 5 s something had the head again (`seen_what_it_attends.py`, print 3394). What? (Light on #13165, 30 Dec; the PM's row 4, "moves less by itself".)
No model, no word, no name of a thing.

    what_took_it.py --day YYYY-MM-DD --from HH:MM --to HH:MM FILE...      with body/gaze_command, body/joint_states, mind/state, act/progress, act/request, attention/focus
    what_took_it.py --test

A look counts when the head is sent to a thing of a *new name* and turns (as there, *another place* by the program's own measure). It *stood* where it first came to rest. Then, up to `WITHIN` ms after the sending and before the next sending to a thing, what had the head when it left that place:
- *an act*: a move under way (`act/progress`), by who asked for it (`act/request`'s `from`), and of the thinking's by which thought (Arena on #13165, 30 Dec): *the one that named the thing*, by the ids both carry (`act/request`'s `cause`, `mind/state`'s `attends.step`), else *an earlier* or *a later* one, by whether it was asked for before the name was said. `asked_by`: a person asked for it, and that is apart
- *a face*: the head sent to no thing, by `attention/focus`'s own reason in that moment
Only what was under way as the head began to leave counts (Arena, 30 Dec, 1:28): *over before it left* is a row of its own. Were it several at once, nobody can tell by this which had the head: *more than one at once*, with both names, and in no kind's favour. Both stay among those the half is of. And for how long it had stood.

**First run, 29 Dec, 8:02 to 17:49 (print 3410): missed,** 70 of 139 were taken, no kind had half. But 33 of them were "an act, nobody known", and that was this script: a move that belongs to a larger act has that act's id with an ending, and `act/progress` names a cause itself.
So the owner is looked up by the id, then by the id without its endings, then by the act its cause names, then by the thought it names; what has none even so is listed by the move's own name. *A miss stays a miss:* a kind that has half by this over the same day is a guess for the next day and no more.

Second run, the same day (print 3425): 50 of the 70 had "more than one at once", and in 42 of those one of the two was `move.drawn` with no owner. That is what an act of the library's asks of the body, so the act itself, told twice; now it is one.

**Bar, set before the run, over twenty taken and more: one kind has at least half of them.** Held: it goes to its owner, with the number an hour. Missed: the table is said, and nothing is built by it.
"""
import argparse, bisect, collections, datetime, pathlib, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import seen_what_it_attends as seen  # noqa: E402

sp, ot, WITHIN = seen.sp, seen.ot, seen.WITHIN
ASK, FOCUS = "act/request", "attention/focus"


def count(rows):
    """(looks at a new name behind which the head turned, [(what took it, ms it had stood)], hours of joints)"""
    poses, looks, away, focus, asks, moves, look, name, named, had, hours = [], [], [], [], {}, {}, None, None, None, None, 0.0
    for at, topic, body in rows:
        if topic == ot.JOINTS:
            pose = dict(zip(body.get("name") or [], body.get("position") or []))
            if {"base_yaw", *sp.ARM} <= pose.keys():
                speeds = dict(zip(body.get("name") or [], body.get("velocity") or []))
                if poses and at - poses[-1][0] < 1_000:
                    hours += (at - poses[-1][0]) / 3_600_000
                poses.append((at, {**pose, "speeds": speeds if pose.keys() <= speeds.keys() else None}))
        elif topic == ot.GAZE:
            now = (body.get("thing") or {}).get("look")
            if now is None:
                away.append(at)
            elif now != look:
                looks.append((at, name != had, name, named))
                had, look = name, now
        elif topic == ot.MIND:
            said = body.get("attends") or {}
            if said.get("to") == "thing" and said.get("step") != name:
                name, named = said.get("step"), at
        elif topic == FOCUS:
            focus.append((at, body.get("why") or "none"))
        elif topic == ASK and body.get("id"):
            asks.setdefault(body["id"], (at, body.get("from") or "not said", body.get("cause")))
        elif topic == sp.ACT and body.get("kind") == "move" and body.get("id"):
            one = moves.setdefault(body["id"], {"began": None, "ended": float("inf"), "person": False, "from": body.get("from"), "cause": body.get("cause"), "what": body.get("what")})
            one["person"] |= bool(body.get("asked_by"))
            if body.get("status") == "started":
                one["began"] = at
            elif body.get("status") in ("done", "stopped", "failed"):
                one["ended"] = at
                one["began"] = one["began"] or at - (body.get("took_ms") or 0)
    def whole(key):
        """The ask a move belongs to: its own, the one whose id it has with an ending, or the act its cause names. Itself, where there is none."""
        part = key
        while part:
            if part in asks:
                return part
            part = part.rpartition("-")[0]
        return moves[key]["cause"] if moves[key]["cause"] in asks else key

    people = {whole(key) for key, one in moves.items() if one["person"]}
    thoughts = {cause for _, whose, cause in asks.values() if whose == "thought" and cause}

    def owner(ask):
        """(when it was asked for, by whom, the cause)"""
        if ask in asks:
            return asks[ask]
        one = moves[ask]
        return None, "thought" if one["cause"] in thoughts else one["from"], one["cause"]

    def mover(ask, step, said_at):
        if ask in people:
            return "an act a person asked for"
        asked, whose, cause = owner(ask)
        which = "" if whose != "thought" else ", of no known thought" if cause is None or said_at is None else ", of the one that named the thing" if cause == step else ", of another one" if asked is None else ", of an earlier one" if asked < said_at else ", of a later one"
        return f"an act, {whose}{which}" if whose else f"an act, no owner found: {moves[ask]['what'] or 'no name'}"
    times, turned, out = [at for at, _ in poses], 0, []
    began = sorted((one["began"], one["ended"], key) for key, one in moves.items() if one["began"])
    for (sent, new, step, said_at), after in zip(looks, [*(at for at, *_ in looks[1:]), float("inf")]):
        if not new or after - sent < 500:
            continue
        way = poses[max(bisect.bisect_right(times, sent) - 1, 0):bisect.bisect_right(times, min(sent + WITHIN, after))]
        if len(way) < 5 or sent - way[0][0] > sp.FRESH or sp.moved(way[0][1], way[-1][1]) <= sp.SAME_PLACE:
            continue
        turned += 1
        elsewhere = [at for at, pose in way if sp.moved(pose, way[-1][1]) > sp.SAME_PLACE]
        arrived = next(at for at, _ in way if at > elsewhere[-1])
        busy = [one for one in began if one[1] >= sent and one[0] <= way[-1][0]]
        gone = away[bisect.bisect_left(away, sent):bisect.bisect_right(away, way[-1][0])]
        stood = seen.stood(way, arrived, [(a, b) for a, b, _ in busy], gone)
        if stood == arrived:
            continue
        n = next(n for n, (at, _) in enumerate(way) if at == stood)
        left = next((at for at, pose in way[n:] if sp.moved(way[n][1], pose) > sp.SAME_PLACE), None)
        if left is None:
            continue
        # It begins to leave with the last reading at which it didn't turn.
        off = max((k for k in range(n, len(way)) if way[k][0] <= left and not seen.turning(way, k)), default=n)
        near = [(b, whole(key)) for a, b, key in busy if a <= left and b >= stood]
        # By the asks and not by their names: two acts of one kind are two (Arena, 30 Dec, 1:58).
        active = [mover(ask, step, said_at) for ask in sorted({ask for b, ask in near if b >= way[off][0]})]
        k = bisect.bisect_right(focus, (left, "~")) - 1
        if any(stood <= at <= left for at in gone):
            active.append("a face or a call: " + (focus[k][1] if k >= 0 else "not said"))
        what = "over before it left: " + " + ".join(sorted(mover(ask, step, said_at) for ask in {ask for _, ask in near})) if not active else "more than one at once: " * (len(active) > 1) + " + ".join(sorted(active))
        out.append((what, left - stood))
    return turned, out, hours


def show(turned, taken, hours):
    kinds = collections.Counter(what for what, _ in taken)
    print(f"{turned} looks at a new name behind which the head turned, in {hours:.1f} h · {len(taken)} stood and were taken elsewhere\n")
    print("| what had the head then | times | an hour | it had stood, the middle |\n|---|---:|---:|---:|")
    for what, times in kinds.most_common():
        long = sorted(ms for one, ms in taken if one == what)
        print(f"| {what} | {times} | {times / max(hours, 0.01):.1f} | {long[len(long) // 2] / 1000:.1f} s |")
    most = collections.Counter({what: times for what, times in kinds.items() if not what.startswith(("more", "over"))}).most_common(1)
    held = len(taken) >= 20 and bool(most) and most[0][1] * 2 >= len(taken)
    several, over = (sum(times for what, times in kinds.items() if what.startswith(word)) for word in ("more", "over"))
    print(f"\n- more than one at once {several}, over before it left {over}, of {len(taken)}")
    print("\n- one kind has at least half: " + ("too few to say" if len(taken) < 20 else f"held, {most[0][0]}" if held else "**missed**"))
    return held


def test():
    s, names = 1000, ["base_yaw", *sp.ARM]

    def day(*more, on=0.3):
        """Sent at 10 s, there by 11 s, and from 13 s on elsewhere by `on`."""
        yaw = lambda at: 0.5 * min(max((at - 10 * s) / s, 0), 1) + (on if at >= 13 * s else 0)  # noqa: E731
        rows = [(at, ot.JOINTS, {"name": names, "position": [yaw(at), 0.0, 0.0, 0.0, 0.0]}) for at in range(0, 20 * s, 80)]
        rows += [(1, ot.MIND, {"attends": {"to": "thing", "step": "s-1"}}), (8 * s, ot.MIND, {"attends": {"to": "thing", "step": "s-2"}}), (10 * s, ot.GAZE, {"thing": {"look": 2}})]
        return count(sorted([*rows, *more], key=lambda row: row[0]))

    def act(asked, began, by="thought", cause="s-3", **more):
        return [(asked, ASK, {"id": "a", "from": by, "cause": cause}), (began, sp.ACT, {"id": "a", "kind": "move", "status": "started", **more}), (15 * s, sp.ACT, {"id": "a", "kind": "move", "status": "done"})]
    face = [(12_500, ot.GAZE, {}), (12_400, FOCUS, {"why": "heard"}), (3 * s, FOCUS, {"why": "none"})]
    of = lambda *more, **how: [what for what, _ in day(*more, **how)[1]]  # noqa: E731
    named, later, earlier = (f"an act, thought, of {which}" for which in ("the one that named the thing", "a later one", "an earlier one"))
    # Out early, before the name is said, or behind the sending: the id says whose it is, and not the time.
    assert all(of(*act(asked, 12_900, cause="s-2")) == [named] for asked in (7_900, 9 * s, 12 * s))
    assert of(*act(7 * s, 12_900, cause="s-1")) == [earlier] and of(*act(9 * s, 12_900)) == of(*act(12 * s, 12_900)) == [later]
    assert of(*act(12 * s, 12_900, cause=None)) == ["an act, thought, of no known thought"]
    part = lambda name, **more: [(12_900, sp.ACT, {"id": name, "kind": "move", "status": "started", "what": "move.nod", **more})]  # noqa: E731
    assert of((9 * s, ASK, {"id": "a", "from": "thought", "cause": "s-2"}), *part("a-1-m2")) == [named], "a part of an act has its id with an ending"
    assert of((3 * s, ASK, {"id": "b", "from": "thought", "cause": "s-2"}), *part("own", cause="s-2")) == [named], "or it names the cause"
    whole = [(9 * s, ASK, {"id": "s-2-1", "from": "thought", "cause": "s-2"}), (12_850, sp.ACT, {"id": "s-2-1", "kind": "move", "status": "started"})]
    assert of(*whole, *part("act-77.1-0", cause="s-2-1")) == [named], "an act and the move it asks of the body are one"
    assert of(*part("own")) == ["an act, no owner found: move.nod"] and of(*part("own", **{"from": "reflex"})) == ["an act, reflex"]
    assert of(*act(12 * s, 12_900, asked_by="x")) == ["an act a person asked for"] and of(*act(12 * s, 12_900, "attention")) == ["an act, attention"]
    assert of(*face) == ["a face or a call: heard"]
    both = lambda one, other: [f"more than one at once: {' + '.join(sorted((one, other)))}"]  # noqa: E731
    assert of(*face, *act(12 * s, 12_900)) == both("a face or a call: heard", later)
    # Arena's: the same begin and end, and only the ids swapped; and one that was over before the head left.
    for a, b in ("ab", "ba"):
        two = [row for key, cause in ((a, "s-2"), (b, "s-3")) for row in ((9 * s, ASK, {"id": key, "from": "thought", "cause": cause}), (12_900, sp.ACT, {"id": key, "kind": "move", "status": "started"}), (15 * s, sp.ACT, {"id": key, "kind": "move", "status": "done"}))]
        assert of(*two) == both(named, later)
    short = [(9 * s, ASK, {"id": "z", "from": "thought", "cause": "s-2"}), (12_200, sp.ACT, {"id": "z", "kind": "move", "status": "started"}), (12_400, sp.ACT, {"id": "z", "kind": "move", "status": "done"})]
    assert of(*short, *act(12 * s, 11_500)) == [later] and of(*short) == ["over before it left: " + named]
    assert day()[:2] == (1, []) and day(*act(12 * s, 12_900), on=0.0)[:2] == (1, []), "it went on by itself, or it stayed"
    # Arena's: two acts of one kind are two; whoever asked for the whole asked for its part; and the order of the rows decides nothing.
    two = [row for key in "ab" for row in ((9 * s, ASK, {"id": key, "from": "thought", "cause": f"s-{key}"}), (12_900, sp.ACT, {"id": key, "kind": "move", "status": "started"}))]
    assert of(*two) == both(later, later)
    assert of(*[(at, topic, {**body, "asked_by": "x"} if topic == sp.ACT else body) for at, topic, body in whole], *part("act-77.1-0", cause="s-2-1")) == ["an act a person asked for"]
    ten, twins = [(named, 1)] * 10, [("more than one at once: x + y", 1)] * 10
    assert show(20, ten + twins, 1.0) and show(20, twins + ten, 1.0) and not show(20, twins + ten[1:] + [(later, 1)], 1.0)
    turned, taken, hours = day(*face)
    assert turned == 1 and 1_900 <= taken[0][1] <= 2_300, taken
    assert not show(turned, taken, hours) and show(20, taken * 20, hours)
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
    show(*count(ot.need(sorted((one for name in args.files for one in ot.messages(name, (sp.ACT, ASK, FOCUS)) if since <= one[0] <= until), key=lambda one: one[0]), ot.GAZE, ot.JOINTS, ot.MIND, sp.ACT, ASK)))


if __name__ == "__main__":
    main()
