#!/usr/bin/env python3
"""Plays a light show: light_show.py [party|music|calm]. It ends as the show does, and your own light is back."""
import signal
import sys
import time

import pai

# A show: how bright, how long each colour stays, and the colours. A colour stays at least two seconds: never a flash.
SHOWS = {
    "party": (5, 3, ["purple", "pink", "blue", "cyan", "green", "yellow", "orange", "red", "pink", "purple"]),
    "music": (4, 6, ["purple", "blue", "pink", "orange", "cyan", "purple", "red", "warm"]),
    "calm": (3, 10, ["blue", "cyan", "green", "purple", "warm"]),
}


def main(words):
    name = words[0] if words else "party"
    if len(words) > 1 or name not in SHOWS:
        return f"no {' '.join(words)!r}: it takes one of {', '.join(SHOWS)}"
    signal.signal(signal.SIGTERM, lambda *_: sys.exit("stopped"))  # so that the light is given back
    level, seconds, colours = SHOWS[name]
    try:
        # The light is given back before the connection closes: a program that only ends takes that word with it, and its last
        # colour stays up to ten seconds.
        with pai.connect():
            began, glow = time.monotonic(), None
            try:
                for n, colour in enumerate(colours, 1):
                    glow = pai.light(colour, level, source="skill:light-show", wait=False)  # in the place of the one before
                    time.sleep(max(0.0, began + n * seconds - time.monotonic()))
            finally:
                if glow:
                    glow.release()
    except pai.LampError as why:
        return f"the show ended early: {why}"
    print("the show is over")


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
