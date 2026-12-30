#!/usr/bin/env python3
"""Row 3: when the head follows by itself, what did it come from and what did it go to? A look at a face and straight back to the thing it had looked at is two large moves for one glance.

    python3 -B -I there_and_back.py --day YYYY-MM-DD --from HH:MM --to HH:MM FILE...     the bus's record, as for `how_big.py`, with `body/gaze_command` in it
    python3 -B -I there_and_back.py --test

`pai-attention` says on `body/gaze_command` what the head is to follow: a thing the thinking attends to, a face, or nothing. Each of the thing's looks has a number: another one is the thing placed anew, or another
thing. From the third head on (31 December) the same thing is told anew each second with the newest picture's time, and has a new number each time though nobody placed it otherwise: it is placed anew only where
it lies elsewhere in the picture, by more than 4 of its 160 points, before that head as well. The first table takes `how_big.py`'s moves of 5 cm or more that nobody told or that `pai-attention` asked for, and says of each from what to what the head was turning. The second counts the changes
themselves, moved or not, and how long a face was followed between two looks at a thing.

**Bar, written before any run:** there and back between a thing and a face, or a thing placed anew, for half of these moves or more: then the cause is that the thinking's thing and the glances take turns, and not
the glances alone.

**Its way back:** a large move to nothing, or while it was to follow nothing, is the way back from a glance if the head ends at most half as far from where it stood before that glance as it began, and nobody
else moved it by 5 cm in between. **Bar, before any run:** two thirds of them, then a glance that swings the head far costs a second large move. It prints counts: no word, no name, nobody's number."""
import argparse, bisect, collections, datetime, math, os, statistics, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import how_big, restless  # noqa: E402

NONE, FACE, THING, ANEW = "nothing", "a face", "a thing", "the thing, placed anew"
# It is said several times a second; not said for so long, nothing is followed.
GOOD_S = 1.0
# A move belongs to a change of what is followed that came at most so long before it began.
NEAR_S = 2.0
SHORT_S = 3.0
# A thing is said from -1 to 1 across the picture: 4 of its 160 points.
ELSEWHERE = 0.05
BACK = "the way back from a glance"
OWN = (how_big.UNTOLD, "attention")


def followed(found):
    """[(since s, until s, what, the thing's look)], one after another."""
    out, lies = [], None
    for at, topic, body in found:
        if topic != how_big.GAZE:
            continue
        at, thing = at / 1000, body.get("thing")
        if thing and lies and out and out[-1][2] == THING and all(abs(thing.get(way, 0) - lies[way]) <= ELSEWHERE for way in ("x", "y")):
            thing = {**thing, "look": out[-1][3]}
        lies = {way: thing.get(way, 0) for way in ("x", "y")} if thing else None
        now = (THING, thing.get("look")) if thing else (FACE, None) if body.get("face") and not body.get("let_go") else (NONE, None)
        if out and at - out[-1][1] > GOOD_S:
            out.append((out.pop()[0] if out[-1][2] == NONE else out[-1][1], at, NONE, None))
        if out and out[-1][2:] == now:
            out[-1] = (out[-1][0], at, *now)
        else:
            out = out[:-1] + [(out[-1][0], at, *out[-1][2:])] if out else []
            out.append((at, at, *now))
    return out


def change(before, now):
    return (THING, ANEW) if before[2] == now[2] == THING else (before[2], now[2])


def laid(parts, moves):
    """Each of the large moves of its following, with the change it went with: [(s, s it took, (from, to))]."""
    out = []
    for at, by, _, size, _, _, took in moves:
        if by not in OWN or size < how_big.SEEN_CM:
            continue
        near = [n for n in range(1, len(parts)) if at - NEAR_S <= parts[n][0] <= at + took]
        # The newest that came before it, or else the first within it.
        n = max((n for n in near if parts[n][0] <= at + 0.3), default=min(near, default=None))
        if n is None:
            here = next((part[2] for part in reversed(parts) if part[0] <= at), NONE)
            out.append((at, took, ("the same", here)))
        else:
            out.append((at, took, change(parts[n - 1], parts[n])))
    return out


def moved(parts, moves):
    """Which change how many of the large moves went with."""
    return collections.Counter(pair for *_, pair in laid(parts, moves))


def ways_back(parts, moves, places):
    """What the large moves to nothing were: the way back from a large glance or not. `places`: [(s, where the front of the head was, cm)]."""
    times, out, before = [at for at, _ in places], collections.Counter(), None
    where = lambda at: places[min(bisect.bisect_left(times, at), len(places) - 1)][1]
    others = [at for at, by, _, size, *_ in moves if by not in OWN and size >= how_big.SEEN_CM]
    for at, took, (_, to) in laid(parts, moves):
        if to == FACE:
            before = before or (at, where(at))
        elif to == NONE:
            if not before:
                out["no large glance before it"] += 1
            elif any(before[0] < other < at for other in others):
                out["somebody else moved it in between"] += 1
            else:
                out[BACK if math.dist(where(at + took), before[1]) <= math.dist(where(at), before[1]) / 2 else "it went elsewhere"] += 1
            before = None
    return out


def glances(parts):
    """How long, in s, a face was followed between two looks at a thing."""
    short = [part for part in parts if part[1] - part[0] >= 0.05 or part[2] != NONE]
    return [now[1] - now[0] for before, now, then in zip(short, short[1:], short[2:]) if (before[2], now[2], then[2]) == (THING, FACE, THING)]


def show(parts, moves, seconds, places):
    hours, turned = max(seconds, 1e-9) / 3600, moved(parts, moves)
    every = sum(turned.values())
    print(f"joints for {seconds / 60:.1f} min · large moves of its following: {every}, {every / hours:.0f} an hour\n\n| from | to | moves of {how_big.SEEN_CM} cm or more | an hour |\n|---|---|---:|---:|")
    for (before, now), n in turned.most_common():
        print(f"| {before} | {now} | {n} | {n / hours:.0f} |")
    changes, said = collections.Counter(change(a, b) for a, b in zip(parts, parts[1:])), max(sum(until - since for since, until, *_ in parts), 1e-9) / 3600
    print("\n| what it was to follow, from | to | changes an hour |\n|---|---|---:|")
    for (before, now), n in changes.most_common():
        print(f"| {before} | {now} | {n / said:.0f} |")
    held = collections.Counter()
    for since, until, what, _ in parts:
        held[what] += until - since
    print("\nminutes with each: " + " · ".join(f"{what} {s / 60:.0f}" for what, s in held.most_common()))
    between = glances(parts)
    if between:
        print(f"a face between two looks at a thing: {len(between)}, {len(between) / said:.0f} an hour, for {statistics.median(between):.1f} s in the middle, {sum(s < SHORT_S for s in between)} of them under {SHORT_S:.0f} s")
    turns = sum(n for pair, n in turned.items() if pair in ((THING, FACE), (FACE, THING), (THING, ANEW)))
    print(f"\n**There and back between a thing and a face, or a thing placed anew: {turns} of {every}, bar half: " + ("too few to say**" if every < 10 else "held, that's the cause**" if turns * 2 >= every else "missed, it isn't**"))
    backs, there = ways_back(parts, moves, places) if places else {}, sum(n for (_, to), n in turned.items() if to == FACE)
    if every_back := sum(backs.values()):
        given = sum(n for (_, to), n in changes.items() if to == FACE)
        print(f"\n**The large moves to nothing, {every_back}:** " + " · ".join(f"{what} {n}" for what, n in backs.most_common()) + f". Bar two thirds: " + ("too few to say" if every_back < 10 else "held" if backs[BACK] * 3 >= every_back * 2 else "missed"))
        print(f"- faces it was given to follow: {given}, large moves to a face: {there}, ways back: {backs[BACK]}" + (f". *So {(there + backs[BACK]) / given:.2f} large moves for each face given*" if given else ""))


def test():
    say = lambda at, thing=None, face=False, let_go=False: (int(at * 1000), how_big.GAZE, {"thing": thing and {"x": thing / 10, "y": 0, "look": thing}, "face": {"x": 0} if face else None, "let_go": let_go})
    span = lambda since, until, **what: [say(since + n / 5, **what) for n in range(round((until - since) * 5))]
    found = span(0, 10, thing=1, face=True, let_go=True) + span(10, 11, face=True) + span(11, 20, thing=1) + span(20, 25, thing=2) + span(25, 30, let_go=True, face=True) + span(33, 40, face=True)
    parts = followed(found)
    assert [(round(a), round(b), what) for a, b, what, _ in parts] == [(0, 10, THING), (10, 11, FACE), (11, 20, THING), (20, 25, THING), (25, 33, NONE), (33, 40, FACE)], parts
    assert [round(s) for s in glances(parts)] == [1]
    # Told anew each second where it was, or a hair beside it: one look. Moved across the picture bit by bit it is that, too, and no new place at each step.
    kept = followed([(n * 200, how_big.GAZE, {"thing": {"x": -0.2 + n % 2 * 0.03, "y": 0.3, "look": 1 + n // 5}}) for n in range(300)])
    assert len(kept) == 1, kept
    assert len(followed([(n * 200, how_big.GAZE, {"thing": {"x": n // 100 * 0.2, "y": 0.3, "look": 1 + n // 5}}) for n in range(300)])) == 3
    move = lambda at, by=how_big.UNTOLD, size=8: (at, by, "x", size, size, 9, 1.0)
    turned = moved(parts, [move(10.2), move(11.3, "attention"), move(20.5), move(15), move(33.4), move(10.2, "thought"), move(11.3, size=2)])
    assert turned == {(THING, FACE): 1, (FACE, THING): 1, (THING, ANEW): 1, ("the same", THING): 1, (NONE, FACE): 1}, turned
    # To a face and back to where it stood; to a face and on to elsewhere; to a face, then an act; and with no glance before.
    faces = followed([(n * 200, how_big.GAZE, {"thing": None, "face": {"x": 0} if n % 100 < 10 else None}) for n in range(400)])
    line = [(0, 0), (1, 8), (8, 8), (9, 1), (20, 1), (21, 9), (28, 9), (29, 18), (40, 18), (41, 26), (48, 26), (49, 18), (55, 18), (56, 9), (80, 9)]
    there = lambda at: next(y0 + (y1 - y0) * (at - x0) / (x1 - x0) for (x0, y0), (x1, y1) in zip(line, line[1:]) if x0 <= at <= x1)
    places = [(n / 10, (there(n / 10), 0, 0)) for n in range(800)]
    big = [move(0), move(8), move(20), move(28), move(40), move(44, "thought"), move(48), move(55)]
    backs = ways_back(faces, big, places)
    assert backs == {BACK: 1, "it went elsewhere": 1, "somebody else moved it in between": 1, "no large glance before it": 1}, backs
    show(parts, [move(10.2)] * 6 + [move(15)] * 5, 40, [])
    show(faces, big, 80, places)
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(restless.ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    restless.TOPICS = tuple({*restless.TOPICS, how_big.JOINTS, how_big.GAZE})
    files = [os.path.join(one, name) for one in given.files if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name] + [one for one in given.files if os.path.isfile(one)]
    if not files:
        sys.exit("no file")
    begin, end = (int(datetime.datetime.fromisoformat(f"{given.day}T{time}").replace(tzinfo=restless.ZONE).timestamp() * 1000) for time in (given.begin, given.to))
    end += 86_400_000 * (end < begin)     # past midnight
    found = sorted((row for file in files for row in restless.rows(file) if begin - 60_000 <= row[0] < end and (row[0] >= begin or row[1] not in (how_big.JOINTS, how_big.GAZE))), key=lambda row: row[0])
    found = list(restless.by_start(found))
    if not any(row[1] == how_big.GAZE for row in found):
        sys.exit(f"not one {how_big.GAZE} in this record")
    moves, seconds, _ = how_big.measure(found)
    show(followed(found), moves, seconds, [(at, how_big.front(counts)[0]) for at, counts in how_big.joints(found)])


if __name__ == "__main__":
    main()
