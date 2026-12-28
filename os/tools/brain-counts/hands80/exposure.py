"""Control the playback rate of the untimed photos. The movies have their own clocks."""
import argparse
from collections import Counter
from pathlib import Path
import subprocess
import cv2 as cv
import numpy as np

from count import GOALS, measure, models, sequence, sources


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    root = parser.parse_args().root.resolve()
    cv.setNumThreads(1)
    detector, nets = models(root)
    photos = [(label, path) for label, path in sources(root) if path.is_dir()]
    if Counter(k for k, _ in photos) != {k: GOALS[k] for k in ("stop", "thumb", "swipe")}:
        parser.error("need all 70 photo series")
    with subprocess.Popen([str(root / "runner")], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as proc:
        for rate in (10, 15, 30):
            # A repeated original picture contributes no fresh observation.
            repeats = Counter()
            totals = Counter()
            for label, path in photos:
                frames = list(sequence(path, rate))
                seen = set()
                for i, img in enumerate(frames):
                    content = img.tobytes()
                    if content in seen:
                        repeats[label] += 1
                        frames[i] = np.zeros_like(img)
                    seen.add(content)
                rows = measure(frames, detector, nets, proc, crops=False)
                for key in ("four", "shifted", "eight"):
                    totals[label, key] += any(r[key] for r in rows)
            print(rate, "photos/s, duplicate slots blacked out", dict(repeats))
            for label in ("stop", "thumb", "swipe"):
                print(label, *(totals[label, k] for k in ("four", "shifted", "eight")))
            print(flush=True)
        proc.stdin.close()
        if proc.wait():
            raise RuntimeError("runner failed")


if __name__ == "__main__":
    main()
