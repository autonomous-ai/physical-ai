"""Summarize count.py output without retaining images, coordinates or identities."""
import json
import sys
from collections import Counter, defaultdict
from itertools import groupby
from statistics import median

GOALS = {"stop": 15, "thumb": 15, "wave": 1, "wave-synthetic": 9, "swipe": 40}


def any_of(rows, key):
    return any(r[key] for r in rows)


def longest(rows, key):
    """Clip-level upper bound only. Adjacent detections could be different hands."""
    return max((sum(1 for _ in group) for value, group in groupby(rows, key=lambda r: r[key])
                if value), default=0)


def stage(rows):
    """Furthest stage reached anywhere at four looks per second."""
    for key in ("four", "raised", "open", "hand", "palm", "near"):
        if any_of(rows, key):
            return key
    return "no face"


def groups(records):
    sets = defaultdict(list)
    for record in records:
        frames = record["frames"]
        if not frames:
            raise ValueError("empty series")
        sets[record["label"]].append(frames)
    if {k: len(v) for k, v in sets.items()} != GOALS:
        raise ValueError("incomplete or unexpected split")
    return sets


def score(sets, key):
    right = sum(any_of(r, key) for r in sets["stop"])
    false = sum(any_of(r, key) for r in sets["swipe"])
    wrong = sum(any_of(r, key) for name in ("thumb", "wave", "wave-synthetic")
                for r in sets[name])
    return right, false, wrong


def report(records):
    sets = groups(records)
    print("Only raised_hand can be reported. Each column counts clips.")
    keys = "near palm hand open thumb raised four shifted eight whole closer".split()
    print("group n", *keys)
    for name in GOALS:
        group = sets[name]
        counts = []
        for key in keys:
            counts.append(sum(any_of(r if key in ("eight", "shifted") else r[::2], key)
                              for r in group))
        print(name, len(group), *counts)
    for name in GOALS:
        group = sets[name]
        base = [r[::2] for r in group]
        print(name, "furthest", dict(Counter(stage(r) for r in base)))
        for key in ("whole", "closer"):
            print(" ", key, "gained hand",
                  sum(not any_of(r, "hand") and any_of(r, key) for r in base),
                  "lost", sum(any_of(r, "hand") and not any_of(r, key) for r in base))
        print("  8 Hz gained hand", sum(not any_of(r[::2], "hand") and any_of(r, "hand")
                                        for r in group))
        sizes = [max(t["size"] or 0 for t in r) for r in base if any_of(r, "hand")]
        if sizes:
            print("  median peak palm length in detector pixels", round(median(sizes), 1))
        if name in ("stop", "thumb", "swipe"):
            key = "thumb" if name == "thumb" else "raised"
            print("  longest", key, "streaks", dict(Counter(longest(r, key) for r in base)))
            print("  first report index",
                  dict(Counter(next(i for i, t in enumerate(r) if t["four"])
                               for r in base if any_of(r, "four"))))
    for key in ("four", "shifted", "eight"):
        right, false, wrong = score(sets, key)
        print(key, f"correct {right}/40, false {false}/40, wrong kind {wrong},",
              "green" if right >= 36 and false == 0 else "missed")


if __name__ == "__main__":
    report(json.loads(line) for line in sys.stdin)
