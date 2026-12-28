#!/usr/bin/env python3
"""The agent's half of "find my keys", played beside a scene (`look-for-things`):

    look-for.py LAMP_FOLDER PAI_BUS

For each work `tasks/status` tells it looks as the skill's page says, one place at a time, each once the head is there, as the `look` tool of an agent
does (`act/ask`, `from: agent`, the body's `aim_…`). In the first it finds the thing at the second place and stops there; in the second it never does.
A look that is cut ends it. It prints the places and times."""
import json
import os
import subprocess
import sys
import threading
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
from act_ends import end_of  # noqa: E402

PLACES = (("aim_desk", "aim_left"), ("aim_desk", "aim_left", "aim_right", "aim_up"))


def main(folder, pai_bus):
    asks = [pai_bus, "--root", os.path.join(folder, "bus")]
    topics = asks + ["--clock-file", os.path.join(folder, "scene-clock"), "--boot-id", "pai-sim-scene"]
    ends, works, more = {}, [], threading.Condition()

    def follow(topic, clock, take):
        def read():
            for line in subprocess.Popen(clock + ["tap", topic], stdout=subprocess.PIPE, text=True).stdout:
                _, there, value = line.partition("} {")
                if there:
                    with more:
                        take(json.loads("{" + value))
                        more.notify_all()
        threading.Thread(target=read, daemon=True).start()

    def ended(value):
        end = end_of(value) or {}
        ends[end.get("ask")] = end

    follow("act/progress", topics, ended)
    follow("tasks/status", asks, lambda value: [works.append(one["task"]) for one in value.get("tasks") or [] if one["task"] not in works])
    for n, places in enumerate(PLACES):
        with more:
            more.wait_for(lambda: len(works) > n)
        for place in places:
            ask, began = f"skill-moves-{n}-{place}", time.monotonic()
            request = {"id": ask, "at_us": time.monotonic_ns() // 1000, "cause": None, "from": "agent", "task": works[n], "action": {"kind": "body", "what": place}}
            told = subprocess.run(asks + ["call", "act/ask", "pai_msgs/ActAsk", json.dumps(request), "--private", "on"], capture_output=True, text=True)
            answer = json.loads(told.stdout) if told.returncode == 0 else {"turn": "refused", "why": told.stderr.strip()[-80:]}
            if answer.get("turn") == "refused":
                print(f"{n} {place}: refused, {answer.get('why')}", flush=True)
                break
            with more:
                more.wait_for(lambda: ask in ends, 30)
            end = ends.get(ask, {"outcome": "never told"})
            print(f"{n} {place}: {end['outcome']} {end.get('why') or ''} after {time.monotonic() - began:.1f} s", flush=True)
            if end["outcome"] != "did":
                break
            time.sleep(1.5)  # About what a model takes to see what is there.
    threading.Event().wait()


if __name__ == "__main__":
    main(*sys.argv[1:])
