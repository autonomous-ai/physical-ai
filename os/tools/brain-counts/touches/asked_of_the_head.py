#!/usr/bin/env python3
"""The head pushes at nothing, 51 times a minute in an empty hour (`by_itself.py --tries`). Who asks it to, and is it a breath or a tilt that stays?

    python3 -B -I asked_of_the_head.py FILE... [--from HH:MM[:SS]] [--to HH:MM[:SS]]
    python3 -B -I asked_of_the_head.py --test

FILE as for `nobody.py`, with `expression/body` and `body/joint_states`. No model is asked, nothing is started or written. It prints counts and times of day: no word, no name, no id.

In each tenth of the time, for the roll and the pitch, all in the servo's counts (4,096 a turn):
- **Expression asks:** the least, the middle and the most of what `expression/body` adds to the pose. None said: a dash
- **the joint:** how far it went from its lowest to its highest place
- **tries,** as `by_itself.py` has them: a goal 15 counts or more from a joint that stands, and back by 10 or more at once
- **asked in a try:** what Expression added just then, the middle, and how far the goal was from the joint just before it jumped back
**How it's read, set before any run (31 December, 9:30):** in the tries Expression's part is within 5 counts of the goal's distance: *it's Expression's.* Expression's part is 5 at the most: *the body's own.* Else
neither, and it's looked at by eye. **It stays,** if within each tenth it changes by no more than 5 counts; else it goes to and fro."""
import argparse, collections, math, os, statistics, sys  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import by_itself  # noqa: E402
import nobody  # noqa: E402

ASKED = "expression/body"
nobody.WANTED += (ASKED,)
JOINTS, NEAR, FRESH_S = ("head_roll", "head_pitch"), 5, 0.2
COUNT = 2 * math.pi / 4096


def read(rows):
    """{joint: [(at, what Expression asks or None, goal, place)]} at each reading of the joints, and the tries, all in counts."""
    told, seen, tries, body = None, {name: [] for name in JOINTS}, [], by_itself.Body(True)
    for at, topic, what in rows:
        if topic == ASKED:
            told = None if what.get("hold") else (at, {name: what["offsets"][name] / COUNT for name in JOINTS})
        elif topic == by_itself.JOINTS and what.get("commanded"):
            n = len(body.tries)
            body.take(at, topic, what)
            for name, goal, place in zip(what["name"], what["commanded"], what["position"]):
                if name in seen:
                    seen[name].append((at, told[1][name] if told and at - told[0] <= FRESH_S else None, goal / COUNT, place / COUNT))
            tries += [(when, name) for when, name, _ in body.tries[n:] if name in seen]
    return seen, tries


def middle(row, text="{:+.0f}"):
    return text.format(statistics.median(row)) if row else "–"


def show(seen, tries):
    for name in JOINTS:
        rows = seen[name]
        if not rows:
            print(f"{name}: not in this record")
            continue
        first, last = rows[0][0], rows[-1][0]
        tenth = max((last - first) / 10, 1e-9)
        at_try, parts = {at for at, joint in tries if joint == name}, collections.defaultdict(list)
        for before, row in zip([None, *rows], rows):
            parts[min(int((row[0] - first) / tenth), 9)].append((before, row))
        print(f"\n{name}\n| from | Expression asks: least, middle, most | the joint went | tries | asked in a try | the goal's distance just before |\n|---|---|---:|---:|---:|---:|")
        all_asked, all_far, stays = [], [], True
        for n in sorted(parts):
            asked = [row[1] for _, row in parts[n] if row[1] is not None]
            places = [row[3] for _, row in parts[n]]
            hits = [(before, row) for before, row in parts[n] if row[0] in at_try and before]
            asks, far = [row[1] for _, row in hits if row[1] is not None], [before[2] - before[3] for before, _ in hits]
            all_asked, all_far = all_asked + asks, all_far + far
            stays &= not asked or max(asked) - min(asked) <= NEAR
            print(f"| {nobody.clock(parts[n][0][1][0])} | {f'{min(asked):+.0f}, {middle(asked)}, {max(asked):+.0f}' if asked else '–'} | {max(places) - min(places):.0f} | {len(hits)} | {middle(asks)} | {middle(far)} |")
        if not all_far:
            verdict = "no try"
        elif not all_asked:
            verdict = "Expression said nothing in them: the body's own"
        else:
            part, far = statistics.median(all_asked), statistics.median(all_far)
            verdict = "Expression's" if abs(part - far) <= NEAR else "the body's own" if abs(part) <= NEAR else "neither by the rule: look by eye"
            verdict += f" (asked {part:+.0f}, the goal {far:+.0f})"
        print(f"{name}: {verdict}; what Expression asks {'stays' if stays else 'goes to and fro'}")
        yield name, verdict.split(" (")[0].split(":")[0], stays


def test():
    t0, rows = 1_798_474_000, []
    for n in range(12 * 120):
        t = n / 12
        breath = -19 * (0.5 - 0.5 * math.cos(2 * math.pi * t / 5.2))
        # The roll: a tilt of 17 that Expression asks for all along. The pitch: the body's own, while Expression breathes a little beside it.
        rows.append((t0 + t - 0.01, ASKED, {"offsets": {"head_roll": 17 * COUNT, "head_pitch": breath / 10 * COUNT}, "hold": False}))
        out = 18 * min(t % 1.6 / 0.5, 1) if t % 1.6 < 1.5 else 0
        rows.append((t0 + t, by_itself.JOINTS, {"name": list(JOINTS), "commanded": [out * COUNT, -out * COUNT], "position": [0.0, 0.0]}))
    seen, tries = read(rows)
    assert 140 <= len(tries) <= 152, len(tries)
    assert list(show(seen, tries)) == [("head_roll", "Expression's", True), ("head_pitch", "the body's own", True)]
    quiet = read([row for row in rows if row[1] != ASKED])
    assert [one[1] for one in show(*quiet)] == ["Expression said nothing in them"] * 2
    breathes = read([(at, topic, {**what, "offsets": {"head_roll": 0.0, "head_pitch": -18 * COUNT * (1 + math.sin(at))}} if topic == ASKED else what) for at, topic, what in rows])
    assert [one[2] for one in show(*breathes)] == [True, False]
    print("ok")


if __name__ == "__main__":
    args = argparse.ArgumentParser()
    args.add_argument("files", nargs="*")
    args.add_argument("--from", dest="first")
    args.add_argument("--to", dest="last")
    args.add_argument("--test", action="store_true")
    said = args.parse_args()
    if said.test:
        sys.exit(test())
    list(show(*read(row for row in nobody.rows(said.files, said.first, said.last) if isinstance(row[2], dict))))
