#!/usr/bin/env python3
"""Dances: dance.py [calm|upbeat|jazz] [long]. It ends as the dance does, and says how it went."""
import random
import signal
import sys

import pai

# The body's own dances, by name (`body/limits`), about eight seconds each.
DANCES = {"calm": ["dance_chill", "dance_waltz"], "upbeat": ["dance_groove", "dance_hype"], "jazz": ["dance_jazz"]}
LONG = 2


def main(words):
    unknown = [word for word in words if word not in (*DANCES, "long")]
    if unknown:
        return f"no {unknown[0]!r}: it takes calm, upbeat or jazz, and long"
    signal.signal(signal.SIGTERM, lambda *_: sys.exit("stopped"))  # so that the light is given back
    clips = [clip for word in words if word != "long" for clip in DANCES[word]] or sum(DANCES.values(), [])
    clip = random.choice(clips)
    try:
        # Left in this order, the light is given back before the program is gone: one that ends at once takes its word with it.
        with pai.connect(), pai.light("warm", 2, wait=False):
            for _ in range(LONG if "long" in words else 1):
                pai.gesture(clip, priority="skill")
    except pai.LampError as why:
        return f"the dance ended early: {why}"
    print("danced")


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
