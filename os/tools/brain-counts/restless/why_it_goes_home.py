#!/usr/bin/env python3
"""Row 3: 42 of 85 large moves of the head go back to the face it had just left (`stayed.py`). Why had it left? Had they gone out of the picture, or had the lamp let go of somebody who still sat there?

    python3 -B -I why_it_goes_home.py --day YYYY-MM-DD --from HH:MM --to HH:MM FILE...     the bus's record, as for `stayed.py`, with `humans/faces/tracked` in it
    python3 -B -I why_it_goes_home.py --test

`pai-body` goes back to where its seat points 2.5 s after the last look, also from a face still in view, so that nobody is stared at (`gaze.rs`, `LET_GO_US`), and 6 s after the last sight of one. For each large move to "the same place again" this takes what
`body/gaze_command` and the eyes said as the look before it ended:

- **let go:** a face is still told, with `let_go`: the thinking attends to something else, or the people are busy with each other
- **no reason any more:** none is told, and within a second the eyes still have a face where it was
- **out of the picture:** and there's none there any more
- **not known:** the eyes said nothing in that second

Beside it: how far off the picture's middle that face had been when the look *began*, which is how far they sit from where the head rests; and by what reason `pai-attention` looked again.

**Bar, before any run:** in two thirds of them the face was still there (the first two together): then it's the lamp's own way home that swings the head, and staying nearer to them would spare it. Under a third the eyes had lost them, and it's
the eyes' to mend. **Beside it all moves of its following, whatever their size** (Moves): are these as many as before, it's calmer to look at and no less busy. It prints counts: no word, no name, no place."""
import argparse, bisect, collections, datetime, os, statistics, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import how_big, restless, stayed, there_and_back  # noqa: E402
from there_and_back import FACE  # noqa: E402

FACES, FOCUS = "humans/faces/tracked", "attention/focus"
LET_GO, NO_REASON, GONE, UNKNOWN = "let go, and still in view", "no reason any more, and still in view", "out of the picture", "not known"
# Across the picture, from -1 to 1: a face so near where it was is the same one. The head stands still that soon after a look.
THERE, SOON_S = 0.3, 1.0


def across(body):
    return [face["xmin"] + face["xmax"] - 1 for face in body.get("faces") or []]


def ended(aims, looks, since):
    """Why the look that was last at a face at `since` (s) was over."""
    times = [at for at, _ in aims]
    n = bisect.bisect_right(times, since + 0.001)
    last = next((body["face"] for _, body in reversed(aims[:n]) if body.get("face")), None)
    if n < len(aims) and aims[n][0] - since <= SOON_S and aims[n][1].get("face") and aims[n][1].get("let_go"):
        return LET_GO
    after = [body for at, body in looks if since < at <= since + SOON_S]
    if not after or last is None:
        return UNKNOWN
    return NO_REASON if any(abs(x - last["x"]) <= THERE for body in after for x in across(body)) else GONE


def why(found):
    """[(why it had left, s since, how far off the middle the look before began, the reason of the new one)] of each large move to the same place again; how many large moves to a face there are; all moves of its following and the large ones among them, an hour"""
    moves, seconds, _ = how_big.measure(found)
    parts, places = there_and_back.followed(found), [(at, how_big.front(counts)[0]) for at, counts in how_big.joints(found)]
    said = lambda topic: [(at / 1000, body) for at, one, body in found if one == topic]  # noqa: E731
    aims, looks, focus = said(how_big.GAZE), said(FACES), said(FOCUS)
    to_a_face = [at for at, _, (_, to) in there_and_back.laid(parts, moves) if to == FACE]
    out = []
    for at, (what, ago) in zip(to_a_face, stayed.again(parts, moves, places)):
        if what != stayed.AGAIN:
            continue
        since = at - ago
        before = next((part for part in reversed(parts) if part[2] == FACE and abs(part[1] - since) < 0.01), None)
        first = next((body["face"] for when, body in aims if before and when >= before[0] - 0.01 and body.get("face")), None)
        # By the look that it went with: the move itself is measured up to a second early.
        anew = next((part[0] for part in parts if part[2] == FACE and part[0] > since + 0.01), at)
        reason = next((body.get("why") for when, body in reversed(focus) if when <= anew + 0.3 and body.get("track")), None)
        out.append((ended(aims, looks, since), ago, abs(first["x"]) if first else None, reason or "not known"))
    its = [size for _, by, _, size, *_ in moves if by in there_and_back.OWN]
    hours = max(seconds, 1e-9) / 3600
    return out, len(to_a_face), (len(its) / hours, sum(size >= how_big.SEEN_CM for size in its) / hours)


def show(cases, faces, all_=(0, 0)):
    print(f"all moves of its following: {all_[0]:.0f} an hour · of these {how_big.SEEN_CM:g} cm and more: {all_[1]:.0f}")
    print(f"large moves to a face: {faces} · to the same place again: {len(cases)}\n\n| the look before it ended, as they were | moves | of 100 | s till it looked again, the middle | off the picture's middle as that look began, of 100, the middle |\n|---|---:|---:|---:|---:|")
    for what in (LET_GO, NO_REASON, GONE, UNKNOWN):
        its = [case for case in cases if case[0] == what]
        off = [case[2] for case in its if case[2] is not None]
        print(f"| {what} | {len(its)} | {100 * len(its) / max(len(cases), 1):.0f} | " + (f"{statistics.median(case[1] for case in its):.0f}" if its else "–") + " | " + (f"{100 * statistics.median(off):.0f}" if off else "–") + " |")
    print("\nlooked again as somebody was: " + (" · ".join(f"{name} {n}" for name, n in collections.Counter(case[3] for case in cases).most_common()) or "–"))
    known = [case for case in cases if case[0] != UNKNOWN]
    still = sum(case[0] in (LET_GO, NO_REASON) for case in known)
    verdict = "too few to say" if len(known) < 10 else "held, it's its own way home" if 3 * still >= 2 * len(known) else "missed, the eyes had lost them" if 3 * still < len(known) else "between, no verdict"
    print(f"\n**Still in view as it went home: {still} of {len(known)}, bar two thirds: {verdict}**")
    return verdict


def test():
    face = lambda x: {"xmin": (x + 1) / 2 - 0.05, "xmax": (x + 1) / 2 + 0.05}  # noqa: E731
    aim = lambda x, let_go=False: {"thing": None, "face": None if x is None else {"x": x}, "let_go": let_go}  # noqa: E731
    looks = [(n / 4, {"faces": [face(0.5)]}) for n in range(80)]
    assert ended([(1, aim(0.5)), (1.25, aim(0.5, True))], looks, 1) == LET_GO
    assert ended([(1, aim(0.5)), (1.25, aim(None))], looks, 1) == NO_REASON
    assert ended([(1, aim(-0.4)), (1.25, aim(None))], looks, 1) == GONE, "somebody else sits there"
    assert ended([(1, aim(0.5)), (1.25, aim(None))], [(1.25, {"faces": []})], 1) == GONE
    assert ended([(1, aim(0.5)), (1.25, aim(None))], [(9, {"faces": [face(0.5)]})], 1) == UNKNOWN
    # Let go of much later is another end: it was over before.
    assert ended([(1, aim(0.5)), (1.25, aim(None)), (1.5, aim(0.5, True))], looks, 1) == NO_REASON
    assert show([(NO_REASON, 3, 0.5, "heard")] * 6 + [(LET_GO, 3, 0.5, "heard")] * 3 + [(GONE, 9, None, "called")] * 4, 20).startswith("held")
    assert show([(NO_REASON, 3, 0.5, "heard")] * 3 + [(GONE, 9, 0.2, "called")] * 9, 20).startswith("missed")
    assert show([(NO_REASON, 3, 0.5, "heard")] * 6 + [(GONE, 9, 0.2, "called")] * 6, 20).startswith("between")
    assert show([(NO_REASON, 3, 0.5, "heard")] * 9 + [(UNKNOWN, 9, 0.2, "called")] * 9, 20).startswith("too few")
    # The whole way: the base turns 300 counts to a face at 10 s and back, and again at 20 s.
    turned = lambda s: 300 * max(0, min(1, s - 10, 15 - s)) + 300 * max(0, min(1, s - 20, 25 - s))  # noqa: E731
    stand = {"head_pitch": -276, "head_roll": 0, "base_yaw": 0, "shoulder": 609, "elbow": 554}
    found = [(int(at * 1000), how_big.JOINTS, {"name": list(how_big.idle.JOINTS), "position": [(stand[name] + (turned(at) if name == "base_yaw" else 0)) / how_big.idle.COUNTS_A_RADIAN for name in how_big.idle.JOINTS]}) for at in (n / 10 for n in range(400))]
    seen = lambda s: any(start <= s < start + 2 for start in (10, 20))  # noqa: E731
    found += [(n * 200 + 1, how_big.GAZE, aim(0.5 if seen(n / 5) else None)) for n in range(200)]
    found += [(n * 250 + 2, FACES, {"faces": [face(0.5)]}) for n in range(160)] + [(20_000, FOCUS, {"track": "a", "why": "heard"})]
    found.sort(key=lambda row: row[0])
    try:
        cases, faces, (every, large) = why(found)
    except (KeyError, TypeError) as error:
        sys.exit(f"test: the record's form isn't as thought: {error!r}")
    assert (faces, len(cases)) == (2, 1), (faces, cases)
    assert every == large and every * 40 / 3600 > 3, (every, large)   # there and back, twice, all of them large
    assert cases[0][0] == NO_REASON and cases[0][2:] == (0.5, "heard") and 7 < cases[0][1] < 9, cases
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
    restless.TOPICS = tuple({*restless.TOPICS, how_big.JOINTS, how_big.GAZE, FACES})
    files = [os.path.join(one, name) for one in given.files if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name] + [one for one in given.files if os.path.isfile(one)]
    if not files:
        sys.exit("no file")
    begin, end = (int(datetime.datetime.fromisoformat(f"{given.day}T{time}").replace(tzinfo=restless.ZONE).timestamp() * 1000) for time in (given.begin, given.to))
    end += 86_400_000 * (end < begin)     # past midnight
    early = (how_big.JOINTS, how_big.GAZE, FACES)
    found = sorted((row for file in files for row in restless.rows(file) if begin - 60_000 <= row[0] < end and (row[0] >= begin or row[1] not in early)), key=lambda row: row[0])
    found = list(restless.by_start(found))
    for topic in (how_big.GAZE, FACES, how_big.JOINTS):
        if not any(row[1] == topic for row in found):
            sys.exit(f"not one {topic} in this record")
    show(*why(found))


if __name__ == "__main__":
    main()
