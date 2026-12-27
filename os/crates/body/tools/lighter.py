#!/usr/bin/env python3
"""The moves of the acts' library that work the shoulder too hard or lean too far back, made lighter where they do.

    python3 lighter.py NAME ... [--out FOLDER]

A jerk costs the shoulder's motor more than any pose of these moves: held still, none is over what it may hold for long.
So the arm's way is rounded off around each jerk, a little more until it fits, and every other moment stays as it was. What
leans too far is made smaller first, the arm as a whole; turn, tilt and nod of the head stay as they are. What fits already
isn't changed, so the tool can run twice. Loads and balance are `tools/body-study/acts_load.py`'s: worked out, not weighed."""
import argparse, json, math, pathlib, sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "tools/body-study"))
from acts_load import RATED, STUDY, V1, byid, rad  # noqa: E402

LOAD = 0.92 * RATED  # N m, moving: the masses are worked out, and motors differ
OFF_MM = 17.5  # `cog.rs` cuts at 22; `scanning`, drawn to 19.8, was cut on the lamp 18 times in 7 minutes (28 Dec)
STANDS = [[1772, 2059, 2038, 2635, 2602], [1772, 2043, 2015, 2657, 2602], [1817, 2085, 2028, 2621, 2558]]  # pitch, roll, yaw, shoulder, elbow
AROUND_S = 0.25  # how far to each side of a jerk its rounding reaches
MORE_S, MOST_S = 0.02, 0.4  # each time so much rounder, and never more than this


def poses(frames, stand):
    return [rad(byid([a + b for a, b in zip(stand, frame)])) for frame in frames]


def off(frames):
    return max(V1.com(q) for stand in STANDS for q in poses(frames, stand))


def loads(frames, step_ms):
    """The most the shoulder's motor gives at each frame, moving, over the ways lamps stand."""
    dt, most = step_ms / 1000, [0.0] * len(frames)
    for stand in STANDS:
        q = poses(frames, stand)
        for i, here in enumerate(q):
            before, after = q[max(i - 1, 0)], q[min(i + 1, len(q) - 1)]
            speed = [(b - a) / 2 / dt for a, b in zip(before, after)]
            gain = [(a - 2 * h + b) / dt / dt for a, h, b in zip(before, here, after)]
            most[i] = max(most[i], abs(STUDY.check(here, speed, gain)[1][1]))
    return most


def rounded(way, widths):
    """Each moment the mean of those around it, by a bell so many frames wide; standing before and after."""
    out = []
    for i, width in enumerate(widths):
        if not width:
            out.append(way[i])
            continue
        reach = math.ceil(3 * width)
        bell = [math.exp(-((k / width) ** 2) / 2) for k in range(-reach, reach + 1)]
        out.append(sum(b * way[i + k - reach] for k, b in enumerate(bell) if 0 <= i + k - reach < len(way)) / sum(bell))
    return out


def lighter(frames, step_ms):
    size = 1.0
    sized = lambda size: [[*f[:3], round(f[3] * size), round(f[4] * size)] for f in frames]
    while off(sized(size)) > OFF_MM:
        size -= 0.01
    drawn = sized(size)
    # As if it stood a while before and after, so that its first and last step can be rounded too.
    pad = math.ceil(MOST_S * 1000 / step_ms) if max(loads(drawn, step_ms)) > LOAD else 0
    drawn = [[0] * 5] * pad + drawn + [[0] * 5] * pad
    arm, widths = [[f[j] for f in drawn] for j in (3, 4)], [0.0] * len(drawn)
    around, more = AROUND_S * 1000 / step_ms, MORE_S * 1000 / step_ms
    out = drawn
    while hard := [i for i, load in enumerate(loads(out, step_ms)) if load > LOAD]:
        for i in range(len(widths)):
            near = max(0.0, 1 - min(abs(i - k) for k in hard) / around)
            widths[i] += more * near
        if max(widths) * step_ms > MOST_S * 1000:
            raise SystemExit("rounding alone doesn't make it light enough")
        arm_now = [rounded(way, widths) for way in arm]
        out = [[*f[:3], round(a), round(b)] for f, a, b in zip(drawn, *arm_now)]
    still = lambda f: not any(f)
    while pad and still(out[0]) and still(out[1]):
        out = out[1:]
    while pad and still(out[-1]) and still(out[-2]):
        out = out[:-1]
    return out, size


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    library = HERE.parents[2] / "acts/recordings"
    ap.add_argument("names", nargs="+"); ap.add_argument("--out", type=pathlib.Path, default=library)
    a = ap.parse_args()
    for name in a.names:
        file = json.loads((library / f"{name}.json").read_text())
        was, step_ms = file["frames"], file["step_ms"]
        now, size = lighter(was, step_ms)
        way = lambda frames: sum(abs(b[j] - a[j]) for a, b in zip(frames, frames[1:]) for j in (3, 4))
        rows = ",\n".join(json.dumps(f, separators=(",", ":")) for f in now)
        (a.out / f"{name}.json").write_text(f'{{"name": "{name}",\n"step_ms": {step_ms},\n"frames": [\n{rows}\n]}}\n')
        print(f"{name}: shoulder {max(loads(was, step_ms)):.2f} -> {max(loads(now, step_ms)):.2f} N m, off its axis {off(was):.1f} -> {off(now):.1f} mm; "
              f"the arm at {100 * size:.0f} %, {100 * way(now) / max(1, way(was)):.0f} % of its way; {(len(was) - 1) * step_ms / 1000:.1f} -> {(len(now) - 1) * step_ms / 1000:.1f} s")


if __name__ == "__main__":
    main()
