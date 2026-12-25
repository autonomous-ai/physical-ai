#!/usr/bin/env python3
"""Hands on the virtual lamp's head, played and recorded: play.py FOLDER --bin BIN [--plays N] [--seed S]

It starts `pai-sim run FOLDER --brain --pads --ring-film` in the computer's own time: the real pai-controls
reads the four pads from `FOLDER/pads`, and pai-expression, pai-body and the ring's own face answer. It then
lays a hand on the pads N times, each time a little otherwise (KINDS), and writes when to `plays.json`.
`check.py FOLDER` judges what followed. No model is asked and nothing is said aloud.

Not played here: the sounds of a touch and the sleep after a long hold. Both are the real voice's, and the
virtual lamp's stand-in voice makes neither."""

import argparse
import json
import os
import random
import signal
import socket
import subprocess
import sys
import time

PADS = ("head-1", "head-2", "head-3", "head-4")
KINDS = ("tap", "pat", "stroke", "rest", "two hands", "hold")


def hand(kind, draw):
    """[(seconds from the first contact, the pads touched then)], the last with none."""
    pad = draw.randrange(4)
    near = [PADS[pad], PADS[pad + 1 if pad < 3 else pad - 1]]
    if kind == "tap":  # one finger, let go at once
        return [(0.0, near[:1]), (draw.uniform(0.15, 0.6), [])]
    if kind == "pat":  # two to four light pats of the palm
        steps, now = [], 0.0
        for _ in range(draw.choice((2, 3, 4))):
            steps.append((now, near))
            now += draw.uniform(0.13, 0.25)
            steps.append((now, []))
            now += draw.uniform(0.2, 0.35)
        return steps
    if kind == "stroke":  # a finger going left and right over the pads, one after another
        order = [0, 1, 2, 3, 2, 1] * 5
        start, count = draw.randrange(6), draw.randrange(9, 16)
        pace = draw.uniform(0.15, 0.38)  # the slower ones are known for strokes only after the first second
        steps = [(n * pace, [PADS[order[start + n]]]) for n in range(count)]
        return steps + [(count * pace, [])]
    if kind == "rest":  # a hand laid on the head and taken away again
        return [(0.0, near), (draw.uniform(1.3, 2.6), [])]
    if kind == "two hands":  # the second comes a little after the first, and one lets go before the other
        second = draw.uniform(0.1, 0.5)
        away = draw.uniform(1.4, 2.4)
        return [(0.0, list(PADS[:2])), (second, list(PADS)), (away, list(PADS[2:])), (away + draw.uniform(0.05, 0.3), [])]
    return [(0.0, near), (draw.uniform(3.4, 4.5), [])]  # hold: past the three seconds of the countdown


def free_port():
    with socket.socket() as found:
        found.bind(("127.0.0.1", 0))
        return found.getsockname()[1]


def touch(folder, pads):
    """The pads touched from now on, whole at once, and the wall time in ms when it was so."""
    new = os.path.join(folder, "pads.new")
    with open(new, "w") as out:
        out.write(" ".join(pads) or "none")
    os.rename(new, os.path.join(folder, "pads"))
    return time.time() * 1000


def play(folder, kind, draw):
    steps, began = [], time.monotonic()
    for after, pads in hand(kind, draw):
        time.sleep(max(0.0, began + after - time.monotonic()))
        steps.append({"at_ms": touch(folder, pads), "pads": pads})
    return steps


def stop(process):
    if process.poll() is None:
        process.send_signal(signal.SIGINT)
        try:
            process.wait(10)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("folder", help="a new folder with a short path (the bus's sockets are in it)")
    parser.add_argument("--bin", required=True, help="the built programs")
    parser.add_argument("--plays", type=int, default=12)
    parser.add_argument("--seed", default="1")
    args = parser.parse_args()
    folder, programs = os.path.abspath(args.folder), os.path.abspath(args.bin)
    os.makedirs(folder, mode=0o700)
    environment = dict(os.environ, PAI_SIM_SPEAKER="silent", PATH=programs + os.pathsep + os.environ.get("PATH", ""))
    environment.pop("XDG_RUNTIME_DIR", None)
    draw = random.Random(f"touch-{args.seed}")
    # Every kind as often as the others, in an order of its own.
    kinds = [KINDS[n % len(KINDS)] for n in range(args.plays)]
    draw.shuffle(kinds)
    plays, running = [], []
    try:
        with open(os.path.join(folder, "sim.log"), "w") as log:
            lamp = subprocess.Popen([os.path.join(programs, "pai-sim"), "run", folder, "--brain", "--pads", "--ring-film",
                                     "--listen", f"127.0.0.1:{free_port()}"], env=environment, stdout=log, stderr=log)
        running.append(lamp)
        until = time.monotonic() + 30
        while not os.path.exists(os.path.join(folder, "bus", "controls", "touch_state", "latest")):
            if lamp.poll() is not None or time.monotonic() > until:
                sys.exit(f"the lamp did not start: see {folder}/sim.log")
            time.sleep(0.2)
        with open(os.path.join(folder, "record.log"), "w") as log:
            running.append(subprocess.Popen([os.path.join(programs, "pai-bus"), "record-all", os.path.join(folder, "bus.jsonl"),
                                             "--root", os.path.join(folder, "bus")], env=environment, stdout=log, stderr=log))
        time.sleep(6)
        for kind in kinds:
            steps = play(folder, kind, draw)
            # A look up lasts two seconds and goes in half a second: the lamp is still again before the next hand.
            time.sleep(draw.uniform(4.2, 5.2))
            plays.append({"kind": kind, "steps": steps})
            if lamp.poll() is not None:
                sys.exit("the lamp ended before the plays did")
    finally:
        for process in reversed(running):
            stop(process)
        with open(os.path.join(folder, "plays.json"), "w") as out:
            json.dump({"seed": args.seed, "load": os.getloadavg()[0], "plays": plays}, out, indent=1)
    print(f"{len(plays)} plays in {folder}")


if __name__ == "__main__":
    main()
