#!/usr/bin/env python3
"""Microphone 2's sound to its readers while its writer and a reader start anew: sound.py BIN FOLDER CLIPS [--play N]

play.py's virtual lamp has a stand-in for the voice, which makes no `mic2/audio`. Here the lamp's own `pai-sound` makes it, from the made-up room of
`answers_aloud` (os/crates/sim/examples), and its own `pai-hear` takes it. In the middle of the talk each of the two is ended and started again,
as systemd would, twice. It writes what play.py writes, so count.py reads it. BIN holds the `sim-paths` programs and `answers_aloud`."""

import argparse
import os
import signal
import subprocess
import sys
import threading
import time

import play

# Seconds after the first ask: long enough apart that each situation of count.py, a minute from a start, is one program's alone.
ANEW = ((60, "pai-hear"), (90, "pai-hear"), (165, "pai-sound"), (195, "pai-sound"))


def orphans(programs):
    """The programs of this play whose parent is gone, by the folder they were started from."""
    return {pid for pid, (_, words) in play.processes().items() if words[0].startswith(programs + os.sep)}


def run(arguments):
    lamp = play.Lamp(arguments)
    its = os.path.join(lamp.folder, "run")
    lamp.bus = os.path.join(its, "bus")
    log = os.path.join(lamp.folder, "answers.log")
    words = [lamp.program("answers_aloud"), its, lamp.bin, os.path.abspath(arguments.clips), arguments.play, "--anew"]
    try:
        with open(log, "w") as out:
            talk = subprocess.Popen(words, env=lamp.environment, stdout=out, stderr=out, start_new_session=True)
        lamp.started.append(talk)
        threading.Thread(target=lamp.sockets, daemon=True).start()
        until = time.monotonic() + 120
        while not any(line.startswith(("ok", "LOST")) for line in open(log)):
            if talk.poll() is not None or time.monotonic() > until:
                sys.exit("sound: nobody was heard: " + open(log).read()[-800:])
            time.sleep(0.2)
        began = time.time()
        lamp.mark(scene=0, began=began)
        missing = []
        for after, name in ANEW:
            time.sleep(max(0.0, began + after - time.time()))
            if not lamp.anew(name):
                missing.append(name)
        time.sleep(max(0.0, began + 260 - time.time()))
        ended = talk.poll() is not None
        lamp.mark(over=True)
        print(open(log).read()[-6000:], flush=True)
        if missing or ended:
            sys.exit(f"sound: not started anew: {missing}; the talk was over before the end: {ended}")
    finally:
        lamp.close()
        # The room's programs each lead a group of their own, and outlive it when it is ended: the trace would wait for them.
        for pid in play.below(play.processes(), os.getpid()) | orphans(lamp.bin):
            if pid != os.getpid():
                try:
                    os.kill(pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("bin")
    parser.add_argument("folder")
    parser.add_argument("clips")
    parser.add_argument("--play", default="1", help="which one: another order of what is said")
    arguments = parser.parse_args()
    if os.environ.get("BUS_COUNT_TRACED") != "1":
        trace = os.path.join(arguments.folder, "trace")
        os.makedirs(trace, mode=0o700)
        os.environ["BUS_COUNT_TRACED"] = "1"
        os.execvp("strace", ["strace", "-ff", "--seccomp-bpf", "-ttt", "-T", "-s", "480", "-e", play.CALLS, "-e", "signal=none", "-o",
                             os.path.join(trace, "t"), sys.executable, "-B", os.path.abspath(__file__), *sys.argv[1:]])
    run(arguments)


if __name__ == "__main__":
    main()
