#!/usr/bin/env python3
"""motors_alone.py RUN... : the lamp is silent and moves. Does its ear open a line for its own motors? The proof that `its_own_motors.py` can see one at all.

RUN as there, with body/joint_states, hearing/line, hearing/turn, speaker/played; best an hour with nobody there. Its speeds are taken as that script takes them. Only time in which the lamp hasn't sounded for
QUIET_MS counts, only where the joints are told, and only within NEAR_MS of a fast moment: an hour in which it lies folded with its ear shut would else stand as an hour of stillness in which nothing
was heard, and its motors would be to blame for that. Every tenth of a second of it lies in one of three kinds, by how fast its fastest joint turned from 0.3 s before to 0.1 s after:
  still     under 1 degree a second
  slow      1 to 10
  fast      10 and more
and each line that begins there lies in one of them too. If its motors open lines, more begin in each minute of the fast kind than of the still one, in an empty room above all.

Bars, set before any run, over 10 lines without a word and more, and a minute and more of each kind:
  ITS EAR OPENS FOR ITS MOTORS   lines without a word at least three times as often in a fast minute as in a still one, and lines with words less than twice as often
  IT DOESN'T                     at most 1.3 times as often
  between, or lines with words come as it moves too: NOT TO BE SAID. It may have moved because somebody spoke.
No model, no sound; prints counts alone."""
import bisect, collections, importlib.util, math, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("motors", os.path.join(HERE, "its_own_motors.py"))
M = importlib.util.module_from_spec(spec)
spec.loader.exec_module(M)
V = M.V
QUIET_MS, NEAR_MS, STEP = 1_500, 20_000, 100
KINDS = (("still", 0, 1), ("slow", 1, 10), ("fast", 10, math.inf))


def kind_of(speed):
    return next(name for name, low, high in KINDS if low <= math.degrees(speed) < high)


def count(told):
    told = sorted(told, key=lambda row: row[0])
    moves = M.speeds(told)
    sounded = [at for at, topic, body in told if topic == "speaker/played" and body.get("level", 0) >= V.SOUNDS]
    worded = {body["line"]: bool(body.get("words")) for _, topic, body in told if topic == "hearing/line" and body.get("final")}
    first = {}
    for at, topic, body in told:
        if topic == "hearing/turn" and body["state"] == "speaking":
            first.setdefault(body["line"], at)
    quiet = lambda at: not (near := bisect.bisect_left(sounded, at - QUIET_MS)) < len(sounded) or sounded[near] > at + STEP
    minutes, lines = collections.Counter(), collections.Counter()
    if not moves[0]:
        return minutes, lines
    fast = [at for at, speed in zip(*moves) if kind_of(speed) == "fast"]
    beside = lambda at: (near := bisect.bisect_left(fast, at - NEAR_MS)) < len(fast) and fast[near] <= at + NEAR_MS
    for at in range(moves[0][0], moves[0][-1], STEP):
        speed = M.fastest(moves, at)
        if speed is not None and quiet(at) and beside(at):
            minutes[kind_of(speed)] += STEP / 60_000
    for line, at in first.items():
        speed = M.fastest(moves, at)
        if speed is not None and quiet(at) and beside(at) and line in worded:
            lines[kind_of(speed), worded[line]] += 1
    return minutes, lines


def verdict(minutes, lines):
    rate = lambda kind, words: lines[kind, words] / minutes[kind] if minutes[kind] else 0
    if sum(n for (_, words), n in lines.items() if not words) < 10 or min(minutes["still"], minutes["fast"]) < 1:
        return "NOT TO BE SAID: too few"
    still, fast = rate("still", False), rate("fast", False)
    if fast <= 1.3 * still:
        return "IT DOESN'T OPEN FOR ITS MOTORS"
    if fast >= 3 * still and rate("fast", True) < 2 * max(rate("still", True), 1 / minutes["fast"]):
        return "ITS EAR OPENS FOR ITS MOTORS"
    return "NOT TO BE SAID: between, or people's words come as it moves too"


def main(runs):
    minutes, lines = collections.Counter(), collections.Counter()
    for run in runs:
        for whole, part in zip((minutes, lines), count(V.rows(run))):
            whole.update(part)
    print("silent, and its joints turned | minutes | lines without a word | a minute | lines with words | a minute\n---|---:|---:|---:|---:|---:")
    for kind, low, high in KINDS:
        a = lambda words: f"{lines[kind, words]} | {lines[kind, words] / minutes[kind]:.2f}" if minutes[kind] else f"{lines[kind, words]} | –"
        print(f"{kind}, {low} to {'any' if high == math.inf else high} degrees a second | {minutes[kind]:.1f} | {a(False)} | {a(True)}")
    print(verdict(minutes, lines))


if __name__ == "__main__":
    main(sys.argv[1:])
