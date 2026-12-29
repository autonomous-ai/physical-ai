#!/usr/bin/env python3
"""A program that gets no time for a while: stall.py play FOLDER --bin BIN --program pai-gate | stall.py judge FOLDER...

The virtual lamp of `row.py`. One of its programs is stopped (`SIGSTOP`) for 2.5 s and goes on (`SIGCONT`), while all others run: as they
call it, in the quiet, and while it speaks and a hand comes. What counts is what is still wrong behind it. `none` stops nothing."""
import argparse
import json
import os
import signal
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from row import HEAD, Lamp, load  # noqa: E402

FOR_S = 2.5
STORY, NOW = "Hey Lamp, tell me a story.", "Hey Lamp, what now?"


def pids(program):
    return [int(pid) for pid in subprocess.run(["pgrep", "-x", program], capture_output=True, text=True).stdout.split()]


def play(lamp, program):
    def state(pid):
        try:
            return open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()[0]
        except OSError:
            return "gone"

    def stall(between=lambda: None):
        # Looked for anew each time: one asked for a moment before may be a short-lived helper of the same name.
        stopped = []
        for pid in [] if program == "none" else pids(program):
            try:
                os.kill(pid, signal.SIGSTOP)
                stopped.append(pid)
            except ProcessLookupError:
                print(f"STALL {program} {pid} was gone")
        time.sleep(FOR_S / 2)
        between()
        time.sleep(FOR_S / 2)
        print(f"STALL {program}: {[(pid, state(pid)) for pid in stopped]}, by now {pids(program)}")
        for pid in stopped:
            os.kill(pid, signal.SIGCONT)

    asked = lamp.ask(STORY)
    stall()
    time.sleep(6)
    hand, _ = lamp.lay(0.3, HEAD[1])
    lamp.case("as they call it", 4, at=asked, hand=hand)
    time.sleep(3)
    stall()
    time.sleep(1)
    asked = lamp.ask(NOW)
    lamp.case("in the quiet", 8, at=asked)
    lamp.ask(STORY)
    time.sleep(5)
    hands = []
    stall(lambda: hands.append(lamp.lay(0.3, HEAD[1])[0]))
    time.sleep(3)
    asked = lamp.ask(NOW)
    lamp.case("while it speaks and a hand comes", 8, at=asked, hand=hands[0])
    time.sleep(60)  # What was asked in the last stop is over by then, or never.


def judge(folder):
    rows, _ = load(folder)
    voice = [(t, b.get("state") == "speaking") for t, topic, b in rows if topic == "voice/state" and b]
    began = [t for (_, was), (t, now) in zip(voice, voice[1:]) if now and not was]
    ended = [t for (_, was), (t, now) in zip(voice, voice[1:]) if was and not now]
    first = lambda times, at, end: next((round(t - at) for t in times if at <= t < end), None)  # noqa: E731
    speaks = lambda at: next((now for t, now in reversed(voice) if t <= at), False)  # noqa: E731
    for case in json.load(open(os.path.join(folder, "cases.json")))["cases"]:
        name, at, end, hand = case["name"], case["at"], case["end"], case.get("hand")
        seen = {"answered": first(began, at, end)}
        bad = [] if seen["answered"] is not None else ["no answer"]
        if hand:
            seen["spoke as the hand came"] = speaks(hand)
            seen["quiet after the hand"] = first(ended, hand, end)
            if speaks(hand) and (seen["quiet after the hand"] is None or seen["quiet after the hand"] > (4000 if name.startswith("while") else 500)):
                bad.append("the hand didn't stop it")
            if not speaks(hand):
                bad.append("it wasn't speaking as the hand came")
        yield name, bad, seen


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("do", choices=("play", "judge"))
    parser.add_argument("folder", nargs="+")
    parser.add_argument("--bin")
    parser.add_argument("--program", default="none")
    args = parser.parse_args()
    if args.do == "play":
        lamp = Lamp(os.path.abspath(args.folder[0]), os.path.abspath(args.bin), 1)
        try:
            lamp.start()
            print("running:", " ".join(sorted(set(subprocess.run(["ps", "-eo", "comm"], capture_output=True, text=True).stdout.split()) & set(ALL)) or ["?"]))
            lamp.sim("people", "1", lamp.folder)
            time.sleep(2)
            play(lamp, args.program)
        finally:
            for pid in pids(args.program):
                os.kill(pid, signal.SIGCONT)
            lamp.stop()
    for folder in args.folder:
        for name, bad, seen in judge(folder):
            print(f"CASE {'bad' if bad else 'ok'} {os.path.basename(folder.rstrip('/'))} | {name}: {'; '.join(bad) or 'right'} | {json.dumps(seen)}")


ALL = ("pai-mind", "pai-thought", "pai-world", "pai-speak", "pai-gate", "pai-schedule", "pai-controls", "pai-act", "pai-body", "pai-expression",
       "pai-memory", "pai-tasks", "pai-skills", "pai-light", "pai-attention", "pai-hear", "pai-voice", "pai-name", "pai-stop", "pai-seen", "pai-eyes")

if __name__ == "__main__":
    main()
