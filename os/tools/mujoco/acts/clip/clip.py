#!/usr/bin/env python3
"""A clip of somebody really doing it, as what an act needs: the poses it holds, the beat it moves on, and a first draft.

    python3 clip.py CLIP OUT [--from 1.5] [--to 7] [--who person|animal] [--fps 15]

OUT gets:
  sheet-01.jpg, ...   every eighth of a second with its skeleton, 16 to a sheet: look at all of them first
  skeleton.mp4        the clip with its skeleton on it, for the side by side
  moves.json          the curves, the poses held, the beat
and a draft for ``pai_act.flow.Flow`` is printed. The draft is where drawing begins, not the act: find what makes the
clip recognisable and let the lamp do that. Needs a Mac and ffmpeg. The clip itself never goes into the repository.
"""

import argparse
import json
import math
import shutil
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
# What of a body goes to what of the lamp. Every curve is in the clip's own size (the neck to the hips is 1).
CURVES = {
    "sway": "the hips to one side: the base's turn",
    "lean": "the neck to one side of the hips, or ahead of them when seen from the side: the shoulder",
    "tall": "how high the neck is: shoulder and elbow together",
    "nod": "the nose above or under the ears (a cat's: the neck): the nod",
    "tilt": "the head on one side: the tilt",
    "look": "the nose to one side of the ears: the base's turn",
    "hands": "how high the hands are: the one thing the lamp hasn't got",
}
# Degrees of the lamp for a whole swing of a curve, well inside what every lamp may do (pai_act.flow).
TALL, SMALL = {"shoulder": 20, "elbow": 28}, {"shoulder": -25, "elbow": -28}
MOST = {"nod": 15, "tilt": 18, "turn": 18, "sway": 12, "dip": 9}
LEAST = {"sway": 0.08, "lean": 0.08, "tall": 0.06, "nod": 0.05, "tilt": 5.0, "look": 0.08, "hands": 0.2}  # less is shaking


def run(*command):
    done = subprocess.run([str(one) for one in command], capture_output=True, text=True)
    if done.returncode:
        sys.exit(f"{command[0]} failed: {done.stderr.strip()[-600:]}")
    return done.stdout


def reader():
    """The reader of skeletons, built once and kept beside the temporary files."""
    built = Path(tempfile.gettempdir()) / "pai-act-skeleton"
    source = HERE / "skeleton.swift"
    if not built.exists() or built.stat().st_mtime < source.stat().st_mtime:
        run("swiftc", "-O", source, "-o", built)
    return built


def middle(*points):
    points = [p for p in points if p]
    return [sum(p[i] for p in points) / len(points) for i in range(2)] if points else None


def followed(lines, who):
    """One body all through: the largest to begin with, then the one nearest to where it was."""
    out, at = [], None
    for line in lines:
        bodies = [b["points"] for b in line["bodies"] if who in (None, b["kind"])]
        places = [(middle(*b.values()), b) for b in bodies]
        if not places:
            out.append(None)
            continue
        if at is None:
            spread = lambda b: max(p[1] for p in b.values()) - min(p[1] for p in b.values())  # noqa: E731
            chosen = max(places, key=lambda one: spread(one[1]))
        else:
            chosen = min(places, key=lambda one: math.dist(one[0], at))
        at = chosen[0]
        out.append(chosen[1])
    return out


def curves(bodies):
    size = [math.dist(b["neck"][:2], b["hips"][:2]) for b in bodies if b and "neck" in b and "hips" in b]
    if not size:
        sys.exit("no neck and hips in any picture: is somebody wholly in it?")
    one = max(statistics.median(size), 1e-3)
    out = {name: [] for name in CURVES}
    grounds = [middle(b.get("left_foot"), b.get("right_foot")) if b else None for b in bodies]
    seen = [g for g in grounds if g]
    ground = [statistics.median(g[i] for g in seen) for i in range(2)] if len(seen) > len(bodies) / 3 else None
    for b in bodies:
        b = b or {}
        neck, hips, nose = b.get("neck"), b.get("hips"), b.get("nose")
        ears = middle(b.get("left_ear"), b.get("right_ear")) or middle(b.get("left_eye"), b.get("right_eye"))
        pair = [b.get("left_ear"), b.get("right_ear")] if b.get("left_ear") and b.get("right_ear") else [b.get("left_eye"), b.get("right_eye")]
        hands = middle(b.get("left_hand"), b.get("right_hand"))
        out["sway"].append((hips[0] - (ground[0] if ground else 0)) / one if hips else None)
        out["lean"].append((neck[0] - hips[0]) / one if neck and hips else None)
        out["tall"].append((neck[1] - (ground[1] if ground else 0)) / one if neck else None)
        out["nod"].append((nose[1] - (ears or neck)[1]) / one if nose and (ears or neck) else None)
        out["look"].append((nose[0] - (ears or neck)[0]) / one if nose and (ears or neck) else None)
        out["tilt"].append(math.degrees(math.atan2(pair[0][1] - pair[1][1], abs(pair[0][0] - pair[1][0]) + 1e-6)) if all(pair) else None)
        out["hands"].append((hands[1] - neck[1]) / one if hands and neck else None)
    return {name: smooth(filled(values)) for name, values in out.items() if sum(v is not None for v in values) > len(values) / 2}


def filled(values):
    known = [i for i, v in enumerate(values) if v is not None]
    out = []
    for i, v in enumerate(values):
        if v is None:
            before = max((k for k in known if k < i), default=known[0])
            after = min((k for k in known if k > i), default=known[-1])
            k = 0 if after == before else (i - before) / (after - before)
            v = values[before] + (values[after] - values[before]) * k
        out.append(v)
    still = statistics.median(out)
    return [v - still for v in out]


def smooth(values, reach=1):
    """The middle of three takes out a point that jumped, then a short mean."""
    n = len(values)
    calm = [statistics.median(values[max(0, i - 1) : i + 2]) for i in range(n)]
    return [statistics.fmean(calm[max(0, i - reach) : i + reach + 1]) for i in range(n)]


def swing(values):
    """Half of what it goes from side to side, the wildest twentieth left out."""
    ordered = sorted(values)
    cut = len(ordered) // 20
    return (ordered[-1 - cut] - ordered[cut]) / 2


def beat(values, fps):
    """How long it takes to come back to the same place, and how sure: 1 is a clock."""
    slow = smooth(values, max(1, round(fps * 0.6)))
    quick = [a - b for a, b in zip(values, slow)]
    power = sum(v * v for v in quick) / max(1, len(quick))
    if power <= 0:
        return None
    def same(lag):
        return sum(a * b for a, b in zip(quick, quick[lag:])) / max(1, len(quick) - lag) / power
    lags = range(max(2, round(0.25 * fps)), min(len(quick) // 2, round(2.2 * fps)) + 1)
    peaks = [(same(l), l) for l in lags if same(l) >= same(l - 1) and same(l) >= same(l + 1)]
    if not peaks:
        return None
    best = max(peaks)[0]
    sure, lag = next((s, l) for s, l in sorted(peaks, key=lambda p: p[1]) if s > 0.85 * best)
    left, mid, right = same(lag - 1), same(lag), same(lag + 1)
    bend = left - 2 * mid + right
    return {"seconds": round((lag + (0.5 * (left - right) / bend if bend else 0)) / fps, 3), "sure": round(sure, 2)}


def held(moving, fps):
    """Where the whole body is nearly still for a fifth of a second or more."""
    quick = sorted(moving)[int(0.9 * (len(moving) - 1))] or 1
    out, since = [], None
    for i, v in enumerate([*moving, math.inf]):
        if v < 0.25 * quick:
            since = i if since is None else since
        elif since is not None:
            if (i - since) / fps >= 0.2:
                out.append((since, i - 1))
            since = None
    return out


def turning(values, least):
    """Where a slow curve turns round, each at least so far from the one before."""
    out, low, high = [], 0, 0
    for i, v in enumerate(values):
        low, high = (i if v < values[low] else low), (i if v > values[high] else high)
        if v > values[low] + least and (not out or out[-1] != low) and low > (out[-1] if out else -1):
            out.append(low)
            high = i
        elif v < values[high] - least and (not out or out[-1] != high) and high > (out[-1] if out else -1):
            out.append(high)
            low = i
    return out


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("clip"), p.add_argument("out")
    p.add_argument("--from", dest="start", type=float, default=0.0), p.add_argument("--to", type=float)
    p.add_argument("--who", choices=["person", "animal"]), p.add_argument("--fps", type=float, default=15.0)
    a = p.parse_args()
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    long = float(run("ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", a.clip).split()[0])
    end = min(a.to or long, long)
    if end - a.start > 20:
        sys.exit(f"{end - a.start:.0f} s: choose at most 20 of them with --from and --to")
    with tempfile.TemporaryDirectory() as where:
        plain, drawn = Path(where) / "plain", Path(where) / "drawn"
        plain.mkdir(), drawn.mkdir()
        run("ffmpeg", "-v", "error", "-ss", a.start, "-t", end - a.start, "-i", a.clip, "-an", "-vf", f"fps={a.fps},scale=-2:480", "-q:v", 3, plain / "%05d.jpg")
        said = run(reader(), plain, a.who or "both", drawn)
        every = max(1, round(a.fps / 8))
        run("ffmpeg", "-v", "error", "-y", "-framerate", a.fps, "-i", drawn / "%05d.jpg", "-vf", f"select=not(mod(n\\,{every})),scale=-2:240,tile=4x4:padding=4", "-fps_mode", "vfr", "-q:v", 4, out / "sheet-%02d.jpg")
        run("ffmpeg", "-v", "error", "-y", "-framerate", a.fps, "-i", drawn / "%05d.jpg", "-pix_fmt", "yuv420p", "-c:v", "libx264", "-crf", 20, out / "skeleton.mp4")
    lines = [json.loads(line) for line in said.splitlines()]
    who = a.who or max(("person", "animal"), key=lambda k: sum(any(b["kind"] == k for b in line["bodies"]) for line in lines))
    bodies = followed(lines, who)
    there = sum(b is not None for b in bodies)
    print(f"{who}: seen in {there} of {len(bodies)} pictures, {a.fps:g} a second, {end - a.start:.1f} s")
    if there < len(bodies) / 2:
        sys.exit("too few to learn from. By eye then: read every sheet, and write down what moves on which beat")
    way = curves(bodies)
    size = {name: swing(values) for name, values in way.items()}
    moves = {name: s for name, s in size.items() if s >= LEAST[name]}
    print("what moves, most of all first (1 is the neck to the hips; the tilt in degrees):")
    for name in sorted(moves, key=lambda n: -size[n] / LEAST[n]):
        print(f"  {name:6} {size[name]:6.2f}   {CURVES[name]}")
    if not moves:
        sys.exit("nothing moves more than the reading shakes: another clip, or a closer one")
    share = {name: [v / size[name] for v in way[name]] for name in moves}
    speed = [0.0] + [math.sqrt(sum((v[i] - v[i - 1]) ** 2 for v in share.values())) * a.fps for i in range(1, len(bodies))]
    speed = smooth(speed)
    beats = {name: found for name in moves if name != "hands" and (found := beat(way[name], a.fps)) and found["sure"] >= 0.35}
    lead = max(beats, key=lambda n: beats[n]["sure"] * size[n] / LEAST[n], default=None)
    # From one side to the other is a beat; up and down again is one too.
    one = (beats[lead]["seconds"] / (2 if lead in ("sway", "lean", "tilt", "look") else 1)) if lead else 0.46
    while one < 0.3:
        one *= 2
    while one > 0.95:
        one /= 2
    if lead:
        print(f"its beat: {one:.2f} s, from the {lead} (every {beats[lead]['seconds']:.2f} s, sure {beats[lead]['sure']:.2f})")
    else:
        print("no beat: it does one thing once. Its timing is in the poses")
    reach = max(1, round(one * a.fps / 2)) if lead else 1
    slow = {name: smooth(share[name], reach) for name in share}
    stills = held(speed, a.fps)
    turns = sorted({i for name in slow if name != "hands" for i in turning(slow[name], 0.6)})
    keys = []
    for i in sorted([(x + y) // 2 for x, y in stills] + turns):
        if keys and i - keys[-1] < 0.6 * one * a.fps:
            continue
        keys.append(i)
    print("the poses it holds: " + (", ".join(f"{x / a.fps:.1f}-{y / a.fps:.1f} s" for x, y in stills) or "none, it never stands still"))
    peak = max(range(len(speed)), key=speed.__getitem__)
    print(f"the quickest moment: {peak / a.fps:.1f} s in")
    shapes = []
    for i in keys:
        clip = lambda v: max(-1.0, min(1.0, v))  # noqa: E731
        at = {name: clip(slow[name][i]) for name in slow}
        shape = {}
        if "tall" in at:
            to = TALL if at["tall"] > 0 else SMALL
            shape = {joint: round(abs(at["tall"]) * degrees) for joint, degrees in to.items()}
        if "nod" in at:
            shape["nod"] = round(at["nod"] * MOST["nod"])
        if "tilt" in at:
            shape["tilt"] = round(at["tilt"] * MOST["tilt"])
        side = at.get("look", at.get("sway", 0.0) if not (lead == "sway") else 0.0)
        if side:
            shape["turn"] = round(side * MOST["turn"])
        rhythm = {"sway": "sway", "lean": "sway", "tilt": "sway", "look": "sway", "tall": "dip", "nod": "dip"}.get(lead)
        if rhythm:
            near = way[lead][max(0, i - reach * 2) : i + reach * 2 + 1]
            shape[rhythm] = round(min(1.0, swing(near) / size[lead]) * MOST[rhythm])
        shapes.append((round((i / a.fps) / one, 2), shape))
    (out / "moves.json").write_text(json.dumps({
        "who": who, "fps": a.fps, "from": a.start, "seconds": round(end - a.start, 2), "beat": round(one, 3), "lead": lead,
        "beats": beats, "size": {k: round(v, 3) for k, v in size.items()}, "held": [[round(x / a.fps, 2), round(y / a.fps, 2)] for x, y in stills],
        "curves": {k: [round(v, 3) for v in values] for k, values in way.items()}, "speed": [round(v, 2) for v in speed],
    }))
    print("\na draft to begin from (degrees from standing, times in beats):\n\nFlow(\n    body=[")
    for at, shape in shapes:
        print(f"        ({max(at, 0.5):g}, {json.dumps(shape)}),")
    print(f"    ],\n    beat={one:.2f} / speed, size=size,\n)")
    if shutil.which("open"):
        print(f"\nlook at {out}/sheet-01.jpg first")


if __name__ == "__main__":
    main()
