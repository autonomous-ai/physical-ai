"""Whether its name lifts a light that isn't the person's own: over.py BIN FOLDER PERSON SHOWS...

PERSON and SHOWS are COLOUR:LEVEL. Over the person's light the lamp's talk marks each of SHOWS, as an answer does, and its name is called
while that shows. `calls.json` says when; the ring's film says what one sees."""
import json
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lift_count import Lamp, call  # noqa: E402


# The asks of this script are the mind's: they come from this process, which has the mind's place in the virtual lamp's own table of its parts.
MIND = """import json, subprocess, sys
for line in sys.stdin:
    done = subprocess.run(json.loads(line), capture_output=True, text=True)
    print((done.stdout or done.stderr).splitlines()[0], flush=True)
"""


def main():
    programs, folder, own, *shows = sys.argv[1:]
    lamp = Lamp(os.path.abspath(programs), folder)
    calls = []
    try:
        colour, level = own.split(":")
        lamp.tell("light/command", "latest", {"on": True, "colour": colour, "level": int(level)}, "pai_msgs/Light")
        time.sleep(8)
        mind = subprocess.Popen([sys.executable, "-I", "-c", MIND], env=lamp.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        lamp.running.append(mind)
        subprocess.run([f"{lamp.programs}/pai-sim", "units", "started", f"{folder}/bus", str(mind.pid), "pai-mind"], env=lamp.env, check=True)
        for n, light in enumerate(shows):
            colour, level = light.split(":")
            request = {"id": f"mark-{n}", "at_us": time.clock_gettime_ns(time.CLOCK_MONOTONIC) // 1000, "cause": f"line-{n}", "from": "talk",
                       "action": {"kind": "light", "what": colour, "args": {"level": int(level), "lasts_ms": 14000}}}
            mind.stdin.write(json.dumps([f"{lamp.programs}/pai-bus", "--root", f"{folder}/bus", "call", "act/ask", "pai_msgs/ActAsk",
                                         json.dumps(request), "--private", "on"]) + "\n")
            mind.stdin.flush()
            print(f"NOTE {light}: {mind.stdout.readline().strip()[:200]}", flush=True)
            time.sleep(6)
            begun, _ = call(lamp, "bare")
            calls.append([light, begun, time.time()])
            time.sleep(14)
    finally:
        lamp.stop()
    json.dump(calls, open(f"{folder}/times.json", "w"))
    print(f"CASE {len(calls)} calls over {own}", flush=True)


main()
