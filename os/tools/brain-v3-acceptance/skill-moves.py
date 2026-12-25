#!/usr/bin/env python3
"""A skill's own moves, played beside a scene as an agent's script would play them (`skill-dance`, `skill-dance-stop`, `skill-look`):

    skill-moves.py LAMP_FOLDER PAI_BUS WORD MOVE...

It begins at the first line with WORD in it, asks `pai-act` for one move at a time (`act/ask`), each once the one before it is over
(`robot/outcome`), as asked for in that line: it waits its turn, and a stop after the line holds it. It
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


def main(folder, pai_bus, word, *moves):
    # Topics on the scene's clock; an ask on the host's, as every caller's.
    asks = [pai_bus, "--root", os.path.join(folder, "bus")]
    topics = asks + ["--clock-file", os.path.join(folder, "scene-clock"), "--boot-id", "pai-sim-scene"]

    def follow(topic):
        """Each value of `topic` from now on."""
        tap, values = subprocess.Popen(topics + ["tap", topic], stdout=subprocess.PIPE, text=True), queue.Queue()

        def read():
            for line in tap.stdout:
                _, there, value = line.partition("} {")
                if there:
                    values.put(json.loads("{" + value))

        threading.Thread(target=read, daemon=True).start()
        return tap, values

    taps = [follow("hearing/line"), follow("robot/outcome")]
    try:
        lines, ends = taps[0][1], taps[1][1]
        line = lines.get()
        while word not in (line.get("words") or "").lower():
            line = lines.get()
        begun = time.monotonic()
        for n, move in enumerate(moves):
            ask, asked = f"skill-moves-{n}", time.monotonic()
            request = {"id": ask, "at_us": time.monotonic_ns() // 1000, "cause": None, "asked_by": line["line"], "from": "talk", "action": {"kind": "body", "what": move}}
            told = subprocess.run(asks + ["call", "act/ask", "pai_msgs/ActAsk", json.dumps(request), "--private", "on"], capture_output=True, text=True)
            if told.returncode:
                return print(f"{move}: not asked: {told.stderr.strip().splitlines()[-1:]}", flush=True)
            answer, given = json.loads(told.stdout), time.monotonic()
            if answer.get("turn") == "refused":
                return print(f"{move}: refused, {answer.get('why') or (answer.get('result') or {}).get('error')}: it ends there", flush=True)
            end = {}
            while end.get("ask") != ask:
                end = ends.get(timeout=OVER_S)
            print(f"{move}: {end['outcome']}{', ' + str(end['why']) if end.get('why') else ''}; answered in {(given - asked) * 1000:.0f} ms, "
                  f"over after {time.monotonic() - asked:.1f} s", flush=True)
            if end["outcome"] == "cut":
                return print("it ends there", flush=True)
        print(f"all asked, {time.monotonic() - begun:.1f} s from his line", flush=True)
    except queue.Empty:
        print(f"nothing told that the move was over in {OVER_S} s", flush=True)
    finally:
        for tap, _ in taps:
            tap.terminate()


if __name__ == "__main__":
    main(*sys.argv[1:])
