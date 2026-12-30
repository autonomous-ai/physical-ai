#!/usr/bin/env python3
"""Somebody says something to the lamp and nobody is in its picture: had its own head turned away from them, and what for? No model is asked, nothing is written.

    python3 -B -I where_it_looked.py [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] FILE_OR_FOLDER...
    python3 -B -I where_it_looked.py --test

Asked by Light on #13080 (29 December): of 85 lines for the lamp 68 came with no face in any picture. If the lamp had turned away by itself, mending that turn is the cure. FILE: as for `restless.py`, with
`humans/faces/tracked`, `hearing/line`, `call/verdict`, `body/joint_states`, `body/gaze_command` and `attention/focus` in it. It prints counts: no word, no number of anybody, no time.

- **The lines** are those of `where_they_were.py` (Light's): for the lamp by the settled verdict, and no near face, a tenth of the picture tall, from a second before the line began to a second after.
- **Where they were:** the last near face in the 5 minutes before, by where the head pointed then and where in the picture the face was. The head's direction comes from the five joints, so a nod counts too.
- **Turned away:** that place lies outside the picture as the line begins. *Else* they went, or something stood before them, or the eyes missed them: the head was still on their place.
- **What for:** who had the head move from then until the line, by `how_big.py`; where the bus names nobody, whether `pai-attention` had it follow a thing or a face (`body/gaze_command`) within the second
  before. Whoever has the largest part of the way.

**Bar, written before any run:** a thing it followed, for a third or more of the lines whose place is known: then the mend of that following is the cure, and nothing is built to turn it back. Fewer than ten
such lines say nothing."""
import argparse, bisect, collections, datetime, math, os, pathlib, sys  # noqa: E401
import importlib.util

HERE = pathlib.Path(__file__).resolve().parent
found = importlib.util.spec_from_file_location("how_big", HERE / "how_big.py")
how_big = importlib.util.module_from_spec(found)
found.loader.exec_module(how_big)
restless, idle = how_big.restless, how_big.idle

FACES, LINE, VERDICT, FOCUS = "humans/faces/tracked", "hearing/line", "call/verdict", "attention/focus"
HALF = [760 * 360 / 4096, 555 * 360 / 4096]     # degrees from the picture's middle to its side and to its top (the product's `--gaze`)
NEAR, LATELY_MS = 0.10, 300_000
THING, FACE = "a thing it followed", "a face it followed"


def points(counts):
    """Where the head points: the base's turn and how far up it looks, in degrees. More turn brings what is at the picture's right to its middle, as Light has it."""
    ahead = how_big.front(counts)[1]
    return math.degrees(counts[idle.JOINTS.index("base_yaw")] / idle.COUNTS_A_RADIAN), math.degrees(math.asin(max(-1, min(1, ahead[2]))))


def runs_of(rows):
    """The rows of each run of the lamp by itself. After a power cut its own clock begins at nothing again, and with it the names of lines; `attention/focus` tells that clock once a second."""
    runs, last_us = [[]], 0
    for row in rows:
        own_us = row[2].get("at_us") or 0 if row[1] == FOCUS else 0
        if own_us and own_us < last_us - 1_000_000:
            # Between the two the record has its hole: what came before that is the old run's still.
            old = runs[-1]
            since = next(n for n in range(len(old) - 1, -1, -1) if old[n][1] == FOCUS)
            times = [at for at, *_ in old[since:]] + [row[0]]
            cut = since + 1 + max(range(len(times) - 1), key=lambda n: times[n + 1] - times[n])
            runs[-1], new = runs[-1][:cut], runs[-1][cut:]
            runs.append(new)
        last_us = own_us or last_us
        runs[-1].append(row)
    return runs


def without_second(rows):
    """(the rows without the lines of a second lamp in the room, how many lines those were), by `how_big.py`'s `second_lamps`."""
    its = {body["line"] for _, topic, body in rows if topic == LINE and body.get("final") and how_big.second_lamps(body.get("words"))}
    return [row for row in rows if row[1] != LINE or row[2].get("line") not in its], len(its)


def count_all(rows):
    did, why, runs = collections.Counter(), collections.Counter(), runs_of(rows)
    for run in runs:
        for whole, part in zip((did, why), count(run)):
            whole.update(part)
    did["runs of the lamp"] = len(runs)
    return did, why


def count(rows):
    """Of one run of the lamp."""
    looks, lines, verdicts, follows, told = [], {}, {}, [], []
    for at, topic, body in rows:
        if topic == FACES:
            looks.append((at, [((face["xmin"] + face["xmax"]) - 1, (face["ymin"] + face["ymax"]) - 1, face["ymax"] - face["ymin"]) for face in body.get("faces") or [] if face["ymax"] - face["ymin"] >= NEAR]))
        elif topic == LINE and body.get("final") and body.get("start_us"):
            lines.setdefault(body["line"], body["start_us"])
        elif topic == VERDICT and body.get("settled"):
            verdicts[body["line"]] = bool((body.get("called") or {}).get("open")) or body.get("kind") in ("stop", "pause")
        elif topic == how_big.GAZE and (body.get("thing") or body.get("face") and not body.get("let_go")):
            follows.append((at, THING if body.get("thing") else FACE))
        elif topic == FOCUS and body.get("at_us"):
            told.append((body["at_us"], at))
    if not told:
        if lines:
            sys.exit("no attention/focus: the lines' own clock can't be laid on the record's")
        return collections.Counter(), collections.Counter()
    told.sort()
    look_at, follow_at = [at for at, _ in looks], [at for at, _ in follows]
    runs, shown = idle.even(how_big.joints(rows)), restless.count(rows)[0]
    runs = [(start, path, how_big.askers(shown, start, len(path))) for start, path in runs]
    did, why = collections.Counter(), collections.Counter()

    def tenths(since, until):
        """The run of joints that holds both times (ms), and its places for them."""
        for start, path, who in runs:
            a, b = (round((at / 1000 - start) * idle.HZ) for at in (since, until))
            if 0 <= a <= b < len(path):
                return start, path, who, a, b
        return None

    for line, start_us in lines.items():
        if not verdicts.get(line):
            continue
        did["lines for the lamp"] += 1
        # The record's clock may be put right while the lamp runs: by the time told nearest to the line.
        own_us, at = min(told[max(bisect.bisect(told, (start_us, 0)) - 1, 0):][:2], key=lambda one: abs(one[0] - start_us))
        began = at + (start_us - own_us) // 1000
        around = looks[bisect.bisect_left(look_at, began - 1000):bisect.bisect_right(look_at, began + 1000)]
        if not around or any(faces for _, faces in around):
            did["somebody near in view" if around else "the eyes didn't look"] += 1
            continue
        did["nobody near in view"] += 1
        seen = next(((at, faces) for at, faces in reversed(looks[bisect.bisect_left(look_at, began - LATELY_MS):bisect.bisect_left(look_at, began - 1000)]) if faces), None)
        if seen is None:
            did["no near face in the 5 min before"] += 1
            continue
        held = tenths(seen[0], began)
        if held is None:
            did["no joints, or a hole in them"] += 1
            continue
        start, path, who, a, b = held
        did["their place is known"] += 1
        (turn, up), now = points(path[a]), points(path[b])
        x, y, _ = max(seen[1], key=lambda face: face[2])
        off = [turn + x * HALF[0] - now[0], up - y * HALF[1] - now[1]]
        if all(abs(one) <= half for one, half in zip(off, HALF)):
            did["the head was still on it"] += 1
            continue
        did["the head had turned away"] += 1
        way, last = collections.Counter(), points(path[a])
        for n in range(a + 1, b + 1):
            here = points(path[n])
            by = who[n][0]
            if by == how_big.UNTOLD:
                k = bisect.bisect_right(follow_at, 1000 * (start + n / idle.HZ)) - 1
                by = follows[k][1] if k >= 0 and 1000 * (start + n / idle.HZ) - follow_at[k] <= 1000 else by
            way[by] += math.dist(here, last)
            last = here
        why[way.most_common(1)[0][0]] += 1
    return did, why


def show(did, why):
    print("| | lines |\n|---|---:|")
    for what in ("runs of the lamp", "lines for the lamp", "somebody near in view", "the eyes didn't look", "nobody near in view", "no near face in the 5 min before", "no joints, or a hole in them", "their place is known", "the head was still on it",
                 "the head had turned away"):
        print(f"| {what} | {did[what]} |")
    for by, n in why.most_common():
        print(f"| - most of that way for: {by} | {n} |")
    known = did["their place is known"]
    print(f"\n- a thing it followed, for 1 in 3 of them: {why[THING]} of {known}, " + ("too few to say" if known < 10 else "held" if why[THING] * 3 >= known else "**missed**"))


def test():
    stand = [{"base_yaw": 0, "shoulder": 609, "elbow": 554, "head_roll": 0, "head_pitch": -276}[name] for name in idle.JOINTS]

    def rows_of(turn=0.0, nod=0.0, asked=False, gaze=None, x=0.5, seen_ago=20, in_view=False, verdict=True):
        """Somebody is seen until `seen_ago` s before their line at 400 s; 10 s before it the head goes `turn` and `nod` degrees within 2 s."""
        began, rows = 400_000, []
        for at in range(0, began + 3_000, 100):
            part = min(max((at - began + 10_000) / 2_000, 0), 1)
            more = {"base_yaw": turn * part, "head_pitch": nod * part}
            rows.append((at, how_big.JOINTS, {"name": list(idle.JOINTS), "position": [count / idle.COUNTS_A_RADIAN + math.radians(more.get(name, 0)) for name, count in zip(idle.JOINTS, stand)]}))
            if not at % 500:
                near = [{"xmin": x - 0.05, "xmax": x + 0.05, "ymin": 0.4, "ymax": 0.6}]
                rows.append((at, FACES, {"faces": near if in_view or began - seen_ago * 1000 - 5_000 <= at <= began - seen_ago * 1000 else []}))
                rows.append((at, FOCUS, {"at_us": at * 1000 + 1}))
                if gaze and began - 10_500 <= at <= began - 8_000:
                    rows.append((at, how_big.GAZE, gaze))
        if asked:
            told = {"id": "t", "kind": "move", "what": "move.look_right"}
            rows += [(began - 10_000, "act/request", {"id": "t", "from": "thought", "action": {"kind": "body", "what": "move.look_right"}}), (began - 10_000, "act/progress", {**told, "status": "started"}),
                     (began - 8_000, "act/progress", {**told, "status": "done"})]
        rows += [(began + 2_000, LINE, {"line": "l", "final": True, "start_us": began * 1000}), (began + 2_500, VERDICT, {"line": "l", "settled": True, "called": {"open": verdict}})]
        return sorted(rows, key=lambda row: row[0])
    play = lambda **how: count_all(rows_of(**how))
    thing, face = {"face": None, "thing": {"x": 0.2, "y": 0, "age_ms": 90}}, {"face": {"x": 0, "y": 0, "size": 0.2, "turned": 0}}
    did, why = play(turn=90, gaze=thing)
    assert did["the head had turned away"] == 1 and dict(why) == {THING: 1}, (did, why)
    show(did, why)
    assert dict(play(turn=90)[1]) == {how_big.UNTOLD: 1} and dict(play(turn=-90, asked=True, gaze=thing)[1]) == {"thought": 1} and dict(play(turn=90, gaze=face)[1]) == {FACE: 1}
    # At the picture's right: a turn that way keeps them in it, the same turn away doesn't.
    assert play(turn=50, x=0.9)[0]["the head was still on it"] == 1 and play(turn=-50, x=0.9)[0]["the head had turned away"] == 1
    assert play(nod=60)[0]["the head had turned away"] == play(nod=-60)[0]["the head had turned away"] == 1 and play()[0]["the head was still on it"] == 1
    assert play(seen_ago=350)[0]["no near face in the 5 min before"] == 1 and play(in_view=True)[0]["somebody near in view"] == 1 and play(verdict=False)[0]["lines for the lamp"] == 0
    # A power cut between two of the same: the lamp's clock and its lines' names begin anew, and the record's clock stands an hour on and is put right by 5 s later.
    first = rows_of(turn=90, gaze=thing)
    second = [(at + 3_600_000 - 5_000 * (at < 200_000), topic, body) for at, topic, body in first]
    did, why = count_all(first + second)
    assert (did["runs of the lamp"], did["lines for the lamp"], did["the eyes didn't look"], did["the head had turned away"], why[THING]) == (2, 2, 0, 2, 2), did
    assert count(first + second)[0]["lines for the lamp"] == 1, "the old way loses one"
    said = lambda line, words: (0, LINE, {"line": line, "final": True, "words": words})
    assert without_second([said("a", "Ask me again in a moment."), said("b", "Ask her again tomorrow")]) == ([said("b", "Ask her again tomorrow")], 1)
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
    restless.TOPICS = ("act/request", "act/progress", FACES, LINE, VERDICT, FOCUS, how_big.JOINTS, how_big.GAZE)
    files = [os.path.join(one, name) for one in given.files if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name] + [one for one in given.files if os.path.isfile(one)]
    begin, end = (int(datetime.datetime.fromisoformat(f"{given.day}T{time}").replace(tzinfo=restless.ZONE).timestamp() * 1000) for time in (given.begin, given.to))
    end += 86_400_000 * (end < begin)     # past midnight
    rows = sorted((row for file in files for row in restless.rows(file) if begin <= row[0] < end), key=lambda row: row[0])
    left, its = without_second(rows)
    if its:
        show(*count_all(rows))
        print(f"\n**The same without {its} lines of a second lamp in the room:**\n")
    show(*count_all(left))


if __name__ == "__main__":
    main()
