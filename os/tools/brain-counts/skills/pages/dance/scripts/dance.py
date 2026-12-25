#!/usr/bin/env python3
"""Dances: dance.py [calm|upbeat|jazz] [long]. One line of JSON for each act, at its time in seconds from the start.

--now prints them all at once, for a count off the lamp. The moves are the body's own, by name (`body/move`)."""
import json, os, random, sys, time, urllib.request

# A mood's dances, as today's skill has them: V1's own clips, each about eight seconds.
DANCES = {"calm": ["music_chill", "music_waltz"], "upbeat": ["music_groove", "music_hype"], "jazz": ["music_jazz"]}
CLIP_S = 8.0
# The count's pretend body, put beside this script when somebody else runs it: its address, then how long a clip takes there.
BODY = os.path.join(os.path.dirname(os.path.abspath(__file__)), "acts.url")


def plan(words):
    mood = next((w for w in words if w in DANCES), None)
    clip = random.choice(DANCES[mood] if mood else [c for clips in DANCES.values() for c in clips])
    acts = [(0.0, "light", "warm")] + [(n * CLIP_S, "move", clip) for n in range(2 if "long" in words else 1)]
    return acts + [(acts[-1][0] + CLIP_S, "light", "settle")]


def main(words):
    unknown = [w for w in words if w not in (*DANCES, "long", "--now")]
    if unknown:
        sys.exit(f"dance.py: not a mood: {unknown[0]}. It takes calm, upbeat or jazz, and long.")
    began, body = time.monotonic(), open(BODY).read().split() if os.path.exists(BODY) else None
    pace = float(body[1]) / CLIP_S if body else 1.0
    for at, kind, what in plan(words):
        if "--now" not in words:
            time.sleep(max(0.0, began + at * pace - time.monotonic()))
        act = json.dumps({"at_s": at, kind: what})
        if body and "--now" not in words:
            urllib.request.urlopen(body[0], act.encode(), timeout=5).close()
        print(act, flush=True)


if __name__ == "__main__":
    main(sys.argv[1:])
