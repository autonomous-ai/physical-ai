#!/usr/bin/env python3
"""A move of the acts' library (`os/acts/recordings/NAME.json`) from the designer's own recording, frame by frame.

    python3 as_drawn.py NAME[=RECORDING] ... [--out FOLDER]     needs numpy, for the balance

`generate_clips.py` makes the moves smaller as a whole; here each keeps the designer's size and pace, and gives way only
where the body itself would not follow. A swing past a joint's reach, or one that would tip the lamp, first moves its middle
nearer to standing, and only what still doesn't fit is made smaller, that joint alone or the arm together. A step too quick
for a motor takes longer, that step alone. It begins and ends standing."""
import argparse, csv, json, math, pathlib, sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "tools/reach"))
import numpy as np  # noqa: E402
from body import Lean  # noqa: E402

JOINTS = ["wrist_pitch", "wrist_roll", "base_yaw", "base_pitch", "elbow_pitch"]  # a move's order
RANGE = [(1464, 3071), (621, 3254), (847, 3275), (0, 4095), (0, 4095)]  # counts from -100 to 100, as generate_clips.py
REACH = np.array([200, 200, 245, 350, 350])  # `moves.rs`: 220, 220, 250, 360, 360
TURNED = 465  # roll and base together, 470
FASTEST = np.array([900, 1300, 830, 800, 800]) * 0.96  # counts a second (`moves.rs`); the base 1,000 there, where its motor pulls nearly as a hand would
MOST_OFF_MM = 21.5  # `cog.rs`: 22
STANDS = [(2028, 2621, 2558, 2085, 1817), (2048, 2657, 2602, 2048, 1772), (2023, 2558, 2503, 2053, 1820)]  # base, shoulder, elbow, roll, pitch
STEP_MS = 40
MOST_BEHIND = 115  # counts: the body lets a move go once a joint of the head stays 150 behind
EDGE_S = 0.6  # its middle moves in, and it comes home, over this long
MOVED = range(-200, 201, 40)  # how far the arm's middle may move for its balance, counts
LEAN = Lean()


def off_axis(frames):
    """The furthest the weight goes off the base, on the three ways lamps stand, the look 10 degrees up and down too."""
    return max(LEAN.off_axis_mm(np.array(stand) + frames[:, [2, 3, 4, 1, 0]] + [0, 0, 0, 0, look]).max()
               for stand in STANDS for look in (-114, 0, 114))


def behind(goals, step_ms, acceleration=5000, speed=1000):
    """How far behind its goals a motor falls that speeds up as slowly as some lamps' do (`sdk/python/tests/test_acts.py`)."""
    at = velocity = most = 0.0
    for a, b in zip(goals, goals[1:]):
        for ms in range(step_ms):
            gap = a + (b - a) * ms / step_ms - at
            most = max(most, abs(gap))
            wanted = math.copysign(min(speed, math.sqrt(2 * acceleration * abs(gap))), gap)
            velocity += max(-acceleration / 1000, min(acceleration / 1000, wanted - velocity))
            at += gap if abs(velocity / 1000) >= abs(gap) and velocity * gap > 0 else velocity / 1000
    return most


def as_drawn(recording):
    rows = list(csv.DictReader(open(HERE.parent / "recordings" / f"{recording}.csv")))
    at = np.array([float(r["timestamp"]) for r in rows])
    raw = np.array([[(max(-100, min(100, float(r[j + ".pos"]))) + 100) / 200 * (hi - lo) + lo for j, (lo, hi) in zip(JOINTS, RANGE)] for r in rows])
    off = raw - raw[0]
    drawn = np.abs(np.diff(off, axis=0)).sum(0)
    ease = lambda u: np.clip(u, 0, 1) ** 2 * (3 - 2 * np.clip(u, 0, 1))
    home = ease((at[-1] - at) / EDGE_S)[:, None]
    stands = np.minimum(ease(at / EDGE_S)[:, None], home)

    def fitted(moved):
        """With its middle moved so far, and each joint within its reach."""
        low, high = off.min(0) + moved, off.max(0) + moved
        middle = moved + np.clip(0, -REACH - low, None) * (high <= REACH) + np.clip(REACH - high, None, 0) * (low >= -REACH)
        size = np.minimum(1, 2 * REACH / np.maximum(off.max(0) - off.min(0), 1))
        middle = np.where(size < 1, -(off.max(0) + off.min(0)) / 2 * size, middle)
        out = off * size * home + middle * stands
        return out * np.minimum(1, REACH / np.maximum(np.abs(out).max(0), 1))

    def steady(out):
        """The most of the arm's way that stays off the tipping line."""
        if off_axis(out) <= MOST_OFF_MM:
            return 1.0
        low, high = 0.0, 1.0
        for _ in range(7):
            size = (low + high) / 2
            low, high = (size, high) if off_axis(out * [1, 1, 1, size, size]) <= MOST_OFF_MM else (low, size)
        return low

    best = fitted(np.zeros(5)); size = steady(best)
    if size < 1:
        way = lambda out, size: size * np.abs(np.diff(out[:, 3:], axis=0)).sum()
        tried = [(fitted(np.array([0, 0, 0, a, b])), a, b) for a in MOVED for b in MOVED]
        tried = [(out, steady(out), abs(a) + abs(b)) for out, a, b in tried]
        best, size, _ = max(tried, key=lambda t: way(t[0], t[1]) - 0.2 * t[2])
    off = best * [1, 1, 1, size, size]
    off[:, 1:3] *= min(1, TURNED / max(1, np.abs(off[:, 1:3]).sum(1).max()))
    # Each step as long as the designer gave it, or as long as the slowest motor needs.
    fastest = FASTEST.copy()
    while True:
        took = np.maximum(np.diff(at), (np.abs(np.diff(off, axis=0)) / fastest).max(1))
        when = np.concatenate([[0], np.cumsum(took)])
        n = math.ceil(when[-1] * 1000 / STEP_MS)
        frames = np.stack([np.interp(np.linspace(0, when[-1], n + 1), when, off[:, j]) for j in range(5)], 1).round().astype(int)
        frames[0] = frames[-1] = 0
        step_ms = math.ceil(when[-1] * 1000 / n)
        late = [j for j in range(3) if behind(frames[:, j].tolist(), step_ms) > MOST_BEHIND]
        if not late:
            break
        fastest[late] *= 0.93
    played = np.abs(np.diff(frames, axis=0)).sum(0)
    told = f"{at[-1]:.1f} s -> {n * step_ms / 1000:.1f} s; {100 * played.sum() / drawn.sum():.0f} % of the movement, without the roll {100 * np.delete(played, 1).sum() / np.delete(drawn, 1).sum():.0f} %; {off_axis(frames):.1f} mm off its axis"
    return step_ms, frames.tolist(), told


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("names", nargs="+"); ap.add_argument("--out", type=pathlib.Path, default=HERE.parents[2] / "acts/recordings")
    a = ap.parse_args(); a.out.mkdir(parents=True, exist_ok=True)
    for asked in a.names:
        name, _, recording = asked.partition("=")
        step_ms, frames, told = as_drawn(recording or name)
        rows = ",\n".join(json.dumps(f, separators=(",", ":")) for f in frames)
        (a.out / f"{name}.json").write_text(f'{{"name": "{name}",\n"step_ms": {step_ms},\n"frames": [\n{rows}\n]}}\n')
        print(f"{name}: {told}")


if __name__ == "__main__":
    main()
