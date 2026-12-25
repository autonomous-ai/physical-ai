#!/usr/bin/env python3
"""A skill's own moves, played beside a scene as an agent's script would play them (`skill-dance`, `skill-dance-stop`, `skill-look`):

    skill-moves.py LAMP_FOLDER PAI_BUS MOVE...

It begins when `tasks/status` says that work is under way, and asks `pai-act` for one move at a time (`act/ask`), each once the one before
it is over (`robot/outcome`), as the agent of that work (`from: agent`, `task`): `pai-act` knows whose words started it, so a move waits
its turn as theirs, and a stop after them ends it. It
ends at the first that is cut or refused, as a stop leaves it. After one the body drops it goes on to the next, as an agent would. It prints
what became of each: names and times, no words."""
import json
import os
import queue
import subprocess
import sys
import threading
import time

OVER_S = 30


def main(folder, pai_bus, *moves):
    case = None
    if moves and moves[0] == "--made-skill":
        with open(os.path.join(folder, "cases.json")) as src:
            case, = json.load(src)["cases"]
        moves = moves[1:]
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
    taps = [follow("tasks/status", asks), follow("robot/outcome", topics)]
    try:
        works, ends = taps[0][1], taps[1][1]
        work = works.get()
        while not work.get("tasks"):
            work = works.get()
        task, begun = work["tasks"][0]["task"], time.monotonic()

        def send(ask, kind, what, **args):
            request = {"id": ask, "at_us": time.monotonic_ns() // 1000, "cause": None, "from": "agent", "task": task,
                       "action": {"kind": kind, "what": what, "args": args}}
            told = subprocess.run(asks + ["call", "act/ask", "pai_msgs/ActAsk", json.dumps(request), "--private", "on"],
                                  capture_output=True, text=True)
            if told.returncode:
                print(f"{ask}: not asked: {told.stderr.strip().splitlines()[-1:]}", flush=True)
                return False
            answer = json.loads(told.stdout)
            if case or answer.get("turn") == "refused":
                print(f"{ask}: {what} {answer.get('turn')} {answer.get('why') or (answer.get('result') or {}).get('error') or ''}", flush=True)
            return answer.get("turn") != "refused"

        cancelled = False

        def task_cut(event):
            return event.get("who") == "tasks" and event.get("what") == "run" and event.get("outcome") == "cut"

        for n, move in enumerate(moves):
            if case and n in (0, 2):
                send(f"sample-light-{n}", "light", case["lights"][n // 2], level=4, lasts_ms=1600)
            ask, asked = f"skill-moves-{n}", time.monotonic()
            if not send(ask, "body", move):
                return
            given = time.monotonic()
            end = {}
            while end.get("ask") != ask:
                end = ends.get(timeout=OVER_S)
                cancelled |= task_cut(end)
            print(f"{move}: {end['outcome']}{', ' + str(end['why']) if end.get('why') else ''}; answered in {(given - asked) * 1000:.0f} ms, "
                  f"over after {time.monotonic() - asked:.1f} s", flush=True)
            if end["outcome"] == "cut":
                if case and case["kind"] == "stop":
                    # A stale next step already queued by a busy agent must not move the stopped lamp.
                    # The call itself can cut the move before the word stop has arrived.
                    while not cancelled:
                        cancelled = task_cut(ends.get(timeout=OVER_S))
                    send("sample-stale", "body", "bob")
                return print("it ends there", flush=True)
        print(f"all asked, {time.monotonic() - begun:.1f} s from when the work began", flush=True)
    except queue.Empty:
        print(f"nothing told that the move was over in {OVER_S} s", flush=True)
    finally:
        for tap, _ in taps:
            tap.terminate()


if __name__ == "__main__":
    main(*sys.argv[1:])
