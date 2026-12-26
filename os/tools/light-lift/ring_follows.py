#!/usr/bin/env python3
"""Does the ring follow the lamp's voice? Counts the films of `ring_film` (os/crates/light/examples).

    python3 os/tools/light-lift/ring_follows.py FILM...

For each time the lamp spoke: how long after its first sound the ring changed, how well its brightness goes with the
loudness of the voice, and the longest time without a new picture."""

import bisect
import statistics
import sys


def read(path):
    frames, played, voice, broken = [], [], [], 0
    for line in open(path):
        try:
            kind, at, *rest = line.rstrip("\n").split("\t")
            if kind == "frame":
                frames.append((int(at), int(rest[0])))
            elif kind == "played":
                played.append((int(at), int(rest[0]), int(rest[1]), float(rest[2])))
            elif kind == "voice":
                voice.append((int(at), rest[0]))
        except (ValueError, IndexError):
            broken += 1
    if broken:
        print(f"{path}: {broken} broken lines passed over", file=sys.stderr)
    return frames, played, voice


def spans(voice, until):
    """From each start of its speaking to its end: the state is said again each second."""
    since = None
    for at, state in voice + [(until, "Resting")]:
        if state == "Speaking" and since is None:
            since = at
        elif state != "Speaking" and since is not None:
            yield since, at
            since = None


def alike(a, b):
    if len(a) < 10 or statistics.pstdev(a) == 0 or statistics.pstdev(b) == 0:
        return None
    ma, mb = statistics.fmean(a), statistics.fmean(b)
    return statistics.fmean([(x - ma) * (y - mb) for x, y in zip(a, b)]) / statistics.pstdev(a) / statistics.pstdev(b)


def one(frames, played, since, until):
    times = [at for at, _ in frames]
    said = [p for p in played if since - 200_000 <= p[1] and p[2] <= until and p[3] > 0.05]
    if not said:
        return None
    first = said[0][1]
    rest = [peak for at, peak in frames if since - 1_000_000 <= at < since]
    usual = max(rest, default=0)
    changed = next((at for at, peak in frames if at >= first and (peak > usual + 2 or peak < min(rest, default=0) - 2)), None)
    shown = [at for at in times if first <= at <= said[-1][2]]
    gap = max((b - a for a, b in zip(shown, shown[1:])), default=None)
    # The brightness of the picture that was up as each stretch sounded, tried a little later each time.
    best = (None, None)
    for late in range(0, 400_000, 20_000):
        pairs = [(p[3], frames[at][1]) for p in played if first <= p[1] and p[2] <= said[-1][2]
                 for at in [bisect.bisect(times, p[1] + late) - 1] if at >= 0]
        fit = alike([a for a, _ in pairs], [b for _, b in pairs]) if pairs else None
        if fit is not None and (best[0] is None or fit > best[0]):
            best = (fit, late // 1000)
    return {"ms": None if changed is None else (changed - first) / 1000, "gap": None if gap is None else gap / 1000,
            "fit": best[0], "late": best[1], "s": (said[-1][2] - first) / 1e6}


def main(paths):
    rows = []
    for path in paths:
        frames, played, voice = read(path)
        if not frames:
            print(f"{path}: no picture")
            continue
        for since, until in spans(voice, frames[-1][0]):
            row = one(frames, played, since, until)
            if row:
                rows.append(row)
    print(f"spoke {len(rows)} times, the ring changed in {sum(r['ms'] is not None for r in rows)}")
    for key, name in (("s", "seconds spoken"), ("ms", "ms from the first sound to the first change"),
                      ("gap", "ms, the longest without a new picture"), ("fit", "how alike, 1 is the same"),
                      ("late", "ms the ring is behind the sound")):
        all_of = sorted(r[key] for r in rows if r[key] is not None)
        if all_of:
            print(f"{name}: least {all_of[0]:.2f}, middle {statistics.median(all_of):.2f}, most {all_of[-1]:.2f}")


if __name__ == "__main__":
    main(sys.argv[1:])
