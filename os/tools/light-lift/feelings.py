"""Shows each feeling on one virtual lamp over one light of a person's: feelings.py BIN FOLDER COLOUR LEVEL STRENGTH

Each is asked on `expression/feel`, as the lamp's mind asks it, held SHOWN seconds, then calm. The ring's frames are the lamp's
own face's (`--ring-film`); `times.json` says when each was asked."""
import json
import os
import random
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lift_count import Lamp  # noqa: E402

FEELINGS = ["curious", "excited", "happy", "amused", "playful", "surprised", "scared", "shy", "sad", "sleepy", "confused"]
SHOWN = 14


def main():
    programs, folder, colour, level, strength = sys.argv[1:]
    lamp = Lamp(os.path.abspath(programs), folder)
    times = []

    def feel(kind):
        begun = time.time()
        done = subprocess.run([f"{lamp.programs}/pai-bus", "--root", f"{folder}/bus", "call", "expression/feel", "pai_msgs/ExpressionFeel",
                               json.dumps({"kind": kind} if kind == "calm" else {"kind": kind, "strength": strength}), "--private", "on"], env=lamp.env, capture_output=True, text=True)
        times.append([kind, begun, done.returncode, (done.stdout + done.stderr).strip()[:200]])

    try:
        lamp.tell("light/command", "latest", {"on": level != "0", "colour": colour, "level": int(level) or 3}, "pai_msgs/Light")
        time.sleep(12)
        order = FEELINGS[:]
        random.Random(f"{colour}{level}{strength}").shuffle(order)
        for kind in order:
            feel(kind)
            time.sleep(SHOWN)
            feel("calm")
            time.sleep(8)
    finally:
        lamp.stop()
    json.dump(times, open(f"{folder}/times.json", "w"))
    print(f"FELT {colour} {level}: {sum(not t[2] for t in times)} of {len(times)} asks answered; {times[0][3]}")


main()
