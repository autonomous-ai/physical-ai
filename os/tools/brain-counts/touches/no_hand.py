#!/usr/bin/env python3
"""The body says "a hand", and nobody is at the lamp: how often, which joint was it, and what does the lamp do then? (#13470, 8298633097, 2; for row 5 of Wednesday)

    python3 -B -I no_hand.py FILE_OR_FOLDER... [--day YYYY-MM-DD --from HH:MM --to HH:MM] [--empty]
    python3 -B -I no_hand.py --test

FILES as for `touches.py`, packed or not, one for all topics or one each: `body/hand`, `body/joint_states`, `act/progress`, `act/request`, `thought/step`,
`controls/touch`, `hearing/line`, `world/state`. No model, nothing is written, and no word, name or time of day is printed.

**Nobody there** is a second in which for 2 minutes before and 15 s behind the eyes had nobody in view (`world/state`), the pads felt nothing and no line had words.
With `--empty` whoever has the pictures says so of the whole stretch, and then only the pads and lines are looked at. `world/state`'s own "someone" is not asked:
a hand makes that stay longer, so it would be judged by itself. The rest is told beside it, as "somebody, or not known".
**The joint:** of the three that can say a hand the one that pushed hardest for its own bound (`BOUNDS`, `pai-body`'s) as it's said. *Taken:* it had gone away from its goal, as by a hand. *Stood:* its goal went on and it didn't.
**What it does then:** what begins in the 10 s behind, beside the 10 s that began 40 s before the same hand. **That flatters nobody:** a hand
comes while it moves, and where it moves more goes on anyway. So for those that came in a move the last column has the same point of the same move where no hand came,
on average: only what's more than that is the hand's.
A move ended `hand` within a second of it is what it broke off. *Another within a minute:* it may be the move that the first one brought.
**No bar:** it's a count. Under ten of them, no rate."""
import argparse, base64, bisect, collections, datetime, json, math, os, re, sys  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import touches  # noqa: E402

WANTED = ("body/hand", "act/progress", "act/request", "thought/step", "controls/touch", "hearing/line", "world/state")
JOINTS, STATES = ("base_yaw", "head_roll", "head_pitch"), "body/joint_states"
BOUNDS = (220, 150, 240)
COUNTS = 4096 / (2 * math.pi)
ALONE_S, BEHIND_S, THEN_S, CHANCE_S, AGAIN_S, LASTS_S = 120, 15, 10, 40, 60, 3.0
AT = re.compile(r'"(?:at_unix_ms|at)"\s*:\s*(\d{12,})')


def files_of(paths, topics):
    """The files that may hold one of `topics`: one for each topic is named by it, any other may hold all."""
    names = {topic.replace("/", "_") for topic in (*WANTED, STATES)}
    wanted = {topic.replace("/", "_") for topic in topics}
    for path in paths:
        for file in ([os.path.join(where, name) for where, _, of in os.walk(path) for name in sorted(of)] if os.path.isdir(path) else [path]):
            stem = os.path.basename(file).split(".")[0]
            known = next((name for name in names if stem == name or stem.startswith(name + "-")), None)
            if known in wanted or known is None and (stem in ("bus", "rec", "state") or not os.path.isdir(path)):
                yield file


def rows(paths, topics, near=lambda at: True):
    for file in files_of(paths, topics):
        try:
            lines = touches.opened(file)
        except ValueError as why:
            print(f"NOT READ: {why}")
            continue
        with lines:
            for text in touches.as_far(file, lines):
                found, at = touches.TOPIC.search(text[:600]) or touches.TOPIC.search(text[-300:]), AT.search(text[:700]) or AT.search(text[-300:])
                if not found or found[1] not in topics or not at or not near(int(at[1]) / 1e3):
                    continue
                try:
                    one = json.loads(text)
                    yield int(at[1]) / 1e3, found[1], json.loads(base64.b64decode(one["payload_b64"])) if "payload_b64" in one else one["payload"] if "payload" in one else one["b"]
                except (ValueError, KeyError, TypeError):
                    pass


def joint(states):
    """(which, how far off its goal, whether it was taken or stood, its load of 1,000) from the (at, goals, places, loads) around one hand."""
    if len(states) < 4:
        return None
    off = lambda s, k: abs(s[1][k] - s[2][k])
    k = max(range(3), key=lambda k: max(s[3][k] for s in states) * 1000 / BOUNDS[k])
    far = max(states, key=lambda s: off(s, k))
    near = min((s for s in states if s[0] <= far[0]), key=lambda s: off(s, k))
    place, goal = (far[2][k] - near[2][k]) * COUNTS, (far[1][k] - near[1][k]) * COUNTS
    away = (far[2][k] - far[1][k]) * COUNTS
    taken = place if away > 0 else -place
    return JOINTS[k], abs(away), "taken" if taken > abs(goal) else "stood", max(s[3][k] for s in states) * 1000


def count(paths, since=0.0, until=float("inf"), empty=False, say=print):
    at_hand, felt, signs, eyes, things, moves = [], [], [], [], [], {}
    for at, topic, body in rows(paths, WANTED, lambda at: since - ALONE_S <= at <= until + THEN_S + BEHIND_S):
        if topic == "body/hand":
            at_hand.append((at, bool(body.get("pushed"))))
        elif topic == "world/state":
            eyes.append(at)
            if body.get("people_in_view"):
                signs.append(at)
        elif topic == "controls/touch":
            signs.append(at)
        elif topic == "hearing/line":
            if body.get("final") and body.get("words"):
                signs.append(at)
        elif topic == "thought/step":
            things.append((at, "a thought"))
        elif topic == "act/progress":
            if body.get("kind") == "move" and body.get("id"):
                if body.get("status") == "started":
                    moves.setdefault(body["id"], [at, body.get("what"), None])
                elif body["id"] in moves and body.get("status") in ("done", "stopped", "failed"):
                    moves[body["id"]][2] = at
            if body.get("status") == "started" and body.get("kind") == "speech":
                things.append((at, "it speaks"))
            elif body.get("status") == "stopped" and body.get("why") == "hand":
                things.append((at, "ended"))
        elif body.get("from") in ("thought", "expression", "skill") and (body.get("action") or {}).get("kind") in ("act", "body", "sound"):
            things.append((at, "a move or sound it asks for itself"))
    for events in (at_hand, signs, eyes, things):
        events.sort()
    at_hand = list(dict.fromkeys(at_hand))

    def nobody(at):
        k = bisect.bisect_left(signs, at - ALONE_S)
        if k < len(signs) and signs[k] <= at + BEHIND_S:
            return False
        j = bisect.bisect_left(eyes, at - LASTS_S)
        return empty or j < len(eyes) and eyes[j] <= at + LASTS_S

    hours, was = collections.Counter(), None
    for at, pushed in at_hand:
        if since <= at <= until:
            if was and at - was[0] <= LASTS_S:
                hours[nobody(at)] += at - was[0]
                hours["pushed", nobody(at)] += (at - was[0]) * was[1]
            if pushed and not (was and was[1] and at - was[0] <= LASTS_S):
                felt.append(at)
        was = at, pushed
    near = lambda at: (k := bisect.bisect_left(felt, at - 0.2)) < len(felt) and felt[k] - 0.7 <= at
    states = sorted((at, *([dict(zip(body["name"], body[key])).get(j, 0) for j in JOINTS] for key in ("commanded", "position")), [abs(dict(zip(body["name"], body["effort"])).get(j, 0)) for j in JOINTS])
                    for at, _, body in rows(paths, (STATES,), near) if {"name", "commanded", "position", "effort"} <= set(body))
    times = [s[0] for s in states]
    began = lambda a, b, what: any(name == what for _, name in things[bisect.bisect_right(things, (a, "~")):bisect.bisect_right(things, (b, "~"))])
    ran = sorted((a, what, b) for a, what, b in moves.values() if b)
    same = collections.defaultdict(list)
    for a, what, b in ran:
        if not any(a - 1 <= at <= b + 1 for at in felt[bisect.bisect_left(felt, a - 1):][:1]):
            same[what, nobody(a)].append((a, b))

    def like(at):
        """The same moment in every move of this name that no hand came into, in the same kind of hour; none if it came in no move, or there's no other."""
        its = next(((a, what) for a, what, b in reversed(ran[:bisect.bisect_right(ran, (at, "~", 0))]) if at <= b + 0.5), None)
        return [a + at - its[0] for a, b in same[its[1], nobody(at)] if a + at - its[0] <= b + 0.5] if its else []
    out = {}
    for alone, name in ((True, "nobody there"), (False, "somebody, or not known")):
        its = [at for at in felt if nobody(at) == alone]
        h = hours[alone] / 3600
        say(f"\n**{name}: {h:.1f} h, a hand {len(its)} times" + (f", {len(its) / h:.1f} an hour" if h and len(its) >= 10 else "") + f"; said for {hours['pushed', alone]:.0f} s in all**")
        out[name] = {"h": h, "n": len(its)}
        if not its:
            continue
        which = collections.Counter()
        loads = collections.defaultdict(list)
        for at in its:
            one = joint(states[bisect.bisect_left(times, at - 0.7):bisect.bisect_right(times, at + 0.04)])
            which[one and (one[0], one[2])] += 1
            if one:
                loads[one[0], one[2]].append(one[1:4:2])
        say("| joint | times | off its goal, counts | load, of 1,000 |\n|---|---:|---:|---:|")
        for key, n in which.most_common():
            of = sorted(loads.get(key, []))
            mid = lambda k: sorted(x[k] for x in of)[len(of) // 2]
            say(f"| {' '.join(key).replace('_', ' ') if key else 'no joints on the record'} | {n} | {f'{mid(0):.0f}' if of else ''} | {f'{mid(1):.0f}' if of else ''} |")
        fair = [(at, others) for at in its for others in [like(at)] if others]
        out[name]["fair"] = len(fair)
        say(f"| what begins within 10 s | behind the hand | 40 s before it | of the {len(fair)} that came in a move: behind the hand | at the same point of the same move, no hand |\n|---|---:|---:|---:|---:|")
        out[name]["which"] = which
        for what in ("a thought", "a move or sound it asks for itself", "it speaks"):
            behind, chance = sum(began(at, at + THEN_S, what) for at in its), sum(began(at - CHANCE_S, at - CHANCE_S + THEN_S, what) for at in its)
            out[name][what] = behind, chance
            with_it = sum(began(at, at + THEN_S, what) for at, _ in fair)
            without = sum(sum(began(at, at + THEN_S, what) for at in others) / len(others) for _, others in fair)
            out[name]["fair", what] = with_it, without
            say(f"| {what} | {behind} of {len(its)} | {chance} | {with_it} | {without:.1f} |")
        out[name]["ended"] = sum(began(at - 1, at + 1, "ended") for at in its)
        out[name]["again"] = sum(0 < b - a <= AGAIN_S for a, b in zip(felt, felt[1:]) if a in set(its))
        say(f"it broke off a move: {out[name]['ended']} of {len(its)} · another hand within a minute: {out[name]['again']}")
    seen = {name for _, name in things}
    say(f"\n(on the record: {len(at_hand)} words of `body/hand`, {len(states)} places of the joints near one, {len(eyes)} of `world/state`, {len(signs)} signs of somebody; " + ("no thought, no ask and no act at all, so what it does then isn't shown)" if not seen else "what it did: " + ", ".join(sorted(seen)) + ")"))
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("files", nargs="+")
    parser.add_argument("--day")
    parser.add_argument("--from", dest="since", default="00:00")
    parser.add_argument("--to", dest="until", default="23:59")
    parser.add_argument("--empty", action="store_true", help="by the pictures nobody was there in all this time")
    asked = parser.parse_args()
    when = lambda time: datetime.datetime.strptime(f"{asked.day} {time}", "%Y-%m-%d %H:%M").replace(tzinfo=touches.ZONE).timestamp()
    count(asked.files, *((when(asked.since), when(asked.until)) if asked.day else (0.0, float("inf"))), asked.empty)


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        import no_hand_test
        sys.exit(no_hand_test.main())
    main()
