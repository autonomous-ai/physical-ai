#!/usr/bin/env python3
"""A skill's own moves, played beside a scene as an agent's script would play them (`skill-dance`, `skill-dance-stop`, `skill-look`):

    skill-moves.py LAMP_FOLDER PAI_BUS MOVE...

It begins when `tasks/status` says that work is under way, and asks `pai-act` for one move at a time (`act/ask`), each once the one before
it is over (`act/progress`), as the agent of that work (`from: agent`, `task`): `pai-act` knows whose words started it, so a move waits
its turn as theirs, and a stop after them ends it. It
ends at the first that is cut or refused, as a stop leaves it. After one the body drops it goes on to the next, as an agent would. It prints
what became of each: names and times, no words. A MOVE written `act.NAME` is an act of the library. If `NAME.py` is beside the scenes,
it first puts that file where an owner's own acts go (`act-sounds`)."""
import json
import os
import queue
import shutil
import subprocess
import sys
import threading
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
from act_ends import end_of  # noqa: E402

OVER_S = 30
SCENES = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "crates", "sim", "scenes")


def put(folder, name):
    """The act's file, whole at once, where the lamp finds an owner's. One that isn't beside the scenes is on the lamp already."""
    beside = os.path.join(SCENES, f"{name}.py")
    if not os.path.isfile(beside):
        return
    acts = os.path.join(folder, "pai-acts-added", "acts")
    os.makedirs(acts, exist_ok=True)
    half = os.path.join(acts, f".{name}.new")
    shutil.copyfile(beside, half)
    os.replace(half, os.path.join(acts, f"{name}.py"))


def main(folder, pai_bus, *moves):
    for name in {move.partition(".")[2] for move in moves if move.startswith("act.")}:
        put(folder, name)
    # Topics on the scene's clock; an ask on the host's, as every caller's.
    asks = [pai_bus, "--root", os.path.join(folder, "bus")]
    topics = asks + ["--clock-file", os.path.join(folder, "scene-clock"), "--boot-id", "pai-sim-scene"]

    def follow(topic, clock):
        """Each value of `topic` from now on."""
        tap, values = subprocess.Popen(clock + ["tap", topic], stdout=subprocess.PIPE, text=True), queue.Queue()

        def read():
            for line in tap.stdout:
                _, there, value = line.partition("} {")
                if there:
                    values.put(json.loads("{" + value))

        threading.Thread(target=read, daemon=True).start()
        return tap, values

    # The stand-in for `pai-tasks` tells its work on the host's clock.
    taps = [follow("tasks/status", asks), follow("act/progress", topics)]
    try:
        works, ends = taps[0][1], taps[1][1]
        work = works.get()
        while not work.get("tasks"):
            work = works.get()
        task, begun = work["tasks"][0]["task"], time.monotonic()
        for n, move in enumerate(moves):
            kind, _, name = move.rpartition(".")
            ask, asked = f"skill-moves-{n}", time.monotonic()
            request = {"id": ask, "at_us": time.monotonic_ns() // 1000, "cause": None, "from": "agent", "task": task, "action": {"kind": kind or "body", "what": name}}
            told = subprocess.run(asks + ["call", "act/ask", "pai_msgs/ActAsk", json.dumps(request), "--private", "on"], capture_output=True, text=True)
            if told.returncode:
                return print(f"{move}: not asked: {told.stderr.strip().splitlines()[-1:]}", flush=True)
            answer, given = json.loads(told.stdout), time.monotonic()
            if answer.get("turn") == "refused":
                return print(f"{move}: refused, {answer.get('why') or (answer.get('result') or {}).get('error')}: it ends there", flush=True)
            end = {}
            while end.get("ask") != ask:
                end = end_of(ends.get(timeout=OVER_S)) or {}
            print(f"{move}: {end['outcome']}{', ' + str(end['why']) if end.get('why') else ''}; answered in {(given - asked) * 1000:.0f} ms, "
                  f"over after {time.monotonic() - asked:.1f} s", flush=True)
            if end["outcome"] == "cut":
                return print("it ends there", flush=True)
        print(f"all asked, {time.monotonic() - begun:.1f} s from when the work began", flush=True)
    except queue.Empty:
        print(f"nothing told that the move was over in {OVER_S} s", flush=True)
    finally:
        for tap, _ in taps:
            tap.terminate()


if __name__ == "__main__":
    main(*sys.argv[1:])
