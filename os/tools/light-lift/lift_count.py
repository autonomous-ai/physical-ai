#!/usr/bin/env python3
"""Counts "You call it, and its light lifts at once" on the virtual lamp, on the computer's own clock.

    lift_count.py BIN FOLDER CASE [CASE...]      # CASE: KIND:COLOUR:LEVEL, one call each, one lamp for all of them

KIND says what is heard: `name` (name/nearing and name/rising as the name is said, then name/heard, then the words), `near`
(name/nearing, then name/near: a call the model nearly had), and two where nothing may lift: `talk` (somebody talks, with no
name) and `none` (nothing is said). `name+dance_529`: in that dance. REST is the quiet before each call, in seconds. The lamp's real programs run; its ring's frames come from the lamp's own face
(`--ring-film`). A case is seen when the ring's mean colour is SEEN away in CIELAB from what it was before anything was
said, and twice as far as its own breath took it in the 2 s before, by 0.3 s after the name's first sign."""

import base64
import json
import os
import signal
import socket
import subprocess
import sys
import threading
import time

SEEN = 8.0          # CIELAB: about three times what an eye just tells apart side by side
WITHIN = 0.3
CEILING = 30.0


def lab(pixels):
    raw = bytes.fromhex(pixels)
    r, g, b = (sum(raw[c::3]) / 32 / CEILING for c in range(3))
    x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.9505
    y = 0.2126 * r + 0.7152 * g + 0.0722 * b
    z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.089
    f = lambda t: t ** (1 / 3) if t > 0.008856 else 7.787 * t + 16 / 116
    return 116 * f(y) - 16, 500 * (f(x) - f(y)), 200 * (f(y) - f(z))


def apart(one, other):
    return sum((a - b) ** 2 for a, b in zip(one, other)) ** 0.5


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


class Ticker(threading.Thread):
    """Wakes every 5 ms and keeps where it was held for STALL or more: there the computer stood still, not the lamp."""

    STALL = 0.06

    def __init__(self):
        super().__init__(daemon=True)
        self.held = []

    def run(self):
        last = time.time()
        while True:
            time.sleep(0.005)
            now = time.time()
            if now - last >= self.STALL:
                self.held.append((last, now))
            last = now

    def within(self, start, end):
        return max((b - a for a, b in self.held if a < end and b > start), default=0.0)


class Lamp:
    def __init__(self, programs, folder, extra=()):
        self.programs, self.folder = programs, folder
        os.makedirs(folder, mode=0o700)
        env = dict(os.environ, PAI_SIM_SPEAKER="silent", PATH=programs + ":" + os.environ["PATH"])
        env.pop("XDG_RUNTIME_DIR", None)
        self.env, self.running = env, []
        self.start("sim", [f"{programs}/pai-sim", "run", folder, "--bin-dir", programs, "--listen", f"127.0.0.1:{free_port()}",
                           "--brain", "--mind-listen", f"127.0.0.1:{free_port()}", "--ring-film", *extra])
        time.sleep(4)
        self.start("rec", [f"{programs}/pai-bus", "--root", f"{folder}/bus", "record-all", "--max-mb", "500", f"{folder}/rec.jsonl"])
        time.sleep(1.5)

    def start(self, name, command):
        with open(f"{self.folder}/{name}.log", "w") as log:
            self.running.append(subprocess.Popen(command, stdout=log, stderr=subprocess.STDOUT, env=self.env, start_new_session=True))

    def tell(self, topic, kind, value, type_name):
        now = time.clock_gettime_ns(time.CLOCK_MONOTONIC) // 1000
        done = subprocess.run([f"{self.programs}/pai-bus", "--root", f"{self.folder}/bus", "pub", topic, kind, json.dumps(value),
                               "--type", type_name, "--at-us", str(now)], env=self.env, capture_output=True, text=True)
        if done.returncode:
            raise SystemExit(f"{topic} was refused: {done.stderr.strip()}")

    def asks(self, value):
        """One `act/request` as the thinking asks it, from a process the virtual lamp knows as its."""
        value = dict(value, at_us=time.clock_gettime_ns(time.CLOCK_MONOTONIC) // 1000)
        done = subprocess.run(["/bin/sh", "-c", '"$0/pai-sim" units started "$1" $$ pai-thought >/dev/null && exec "$0/pai-bus" --root "$1" '
                               'pub act/request event "$2" --type pai_msgs/ActRequest', self.programs, f"{self.folder}/bus", json.dumps(value)],
                              env=self.env, capture_output=True, text=True)
        if done.returncode:
            raise SystemExit(f"the dance was refused: {done.stderr.strip()}")

    def stop(self):
        for process in reversed(self.running):
            if process.poll() is None:
                process.send_signal(signal.SIGTERM)
        for process in self.running:
            try:
                process.wait(25)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()


def speech(lamp, text, finished):
    lamp.tell("voice/heard", "event", {"text": text, "finished": finished, "locale": "en_US"} if text else
              {"text": "", "finished": finished}, "pai_msgs/Speech")


def name(lamp, topic, score, ago_ms):
    lamp.tell(topic, "event", {"score": score, "ago_ms": ago_ms}, "pai_msgs/NameHeard")


def call(lamp, kind):
    """The time the sign was given (wall clock, s), its topic as recorded."""
    begun = time.time()
    if kind == "name":
        speech(lamp, "", False)
        time.sleep(0.55)
        name(lamp, "name/nearing", 0.87, 20)
        name(lamp, "name/rising", 0.93, 20)
        time.sleep(0.12)
        name(lamp, "name/heard", 0.97, 250)
        time.sleep(1.2)
        speech(lamp, "Hey Lamp.", True)
        return begun, "name/nearing"
    if kind == "bare":                      # the sign alone, with no line begun
        name(lamp, "name/rising", 0.93, 60)
        return begun, "name/rising"
    if kind == "near":
        speech(lamp, "", False)
        time.sleep(0.55)
        name(lamp, "name/nearing", 0.87, 20)
        time.sleep(0.3)
        name(lamp, "name/near", 0.88, 340)
        time.sleep(1.2)
        speech(lamp, "Hey Lamp.", True)
        return begun, "name/nearing"
    if kind == "talk":
        speech(lamp, "", False)
        time.sleep(1.5)
        speech(lamp, "The kettle is on again.", True)
        return begun, "voice/heard"
    return begun, None


def main():
    programs, folder, *cases = sys.argv[1:]
    rest = float(os.environ.get("REST", "9"))
    ticker = Ticker()
    ticker.start()
    lamp = Lamp(os.path.abspath(programs), folder)
    given = []
    try:
        for case in cases:
            kind, colour, level = case.split(":")
            kind, _, act = kind.partition("+")
            own = {"on": level != "0", "colour": colour, "level": int(level) or 3}
            lamp.tell("light/command", "latest", own, "pai_msgs/Light")
            time.sleep(rest)
            if act:
                number = len(given) + 1
                lamp.asks({"id": f"dance-{number}", "cause": f"s{number}", "from": "thought", "action": {"kind": "act", "what": act}})
                time.sleep(3.0)
            given.append((case, *call(lamp, kind)))
            time.sleep(1.0)
    finally:
        lamp.stop()
    report(folder, given, ticker)


def report(folder, given, ticker):
    frames = []
    for line in open(f"{folder}/ring-film.jsonl"):
        frame = json.loads(line)
        frames.append((frame["at_unix_ms"] / 1e3, lab(frame["pixels"])))
    heads, asked = {}, []
    for line in open(f"{folder}/rec.jsonl"):
        if '"header"' not in line:
            continue
        row = json.loads(line)
        head = row["header"]
        if head["topic"] in ("act/request", "light/request", "light/show") and row.get("payload_b64"):
            said = base64.b64decode(row["payload_b64"]).decode(errors="replace")
            asked.append((head["at_unix_ms"] / 1e3, head["topic"], "called\"" in said or "expression-called" in said, said))
        heads.setdefault(head["topic"], []).append(head["at_unix_ms"] / 1e3)
    for case, begun, topic in given:
        at = next((t for t in heads.get(topic, []) if t >= begun - 0.002), None) if topic else begun
        if at is None:
            print(f"CASE bad {case} its sign was never on the bus")
            continue
        # In an act the head's turn to the voice has just ended it: the ring as it was at the sign.
        begun = at - WITHIN if "+" in case else begun
        # The ring as it was before anything was said: a lift at the voice's first sound, before the name's sign, is a lift too.
        before = [c for t, c in frames if t <= begun][-1]
        own = [(t, c) for t, c in frames if begun - (0.2 if "+" in case else 2.0) <= t <= begun]
        breath = max((apart(a, b) for i, (t, a) in enumerate(own) for u, b in own[i:]), default=0.0)
        after = [(t - at, apart(before, c), c) for t, c in frames if begun < t <= at + 1.5]
        seen = next((t for t, far, _ in after if far >= max(SEEN, 2 * breath)), None)
        by = [(far, c) for t, far, c in after if t <= WITHIN]
        far, colour = max(by, default=(0.0, before), key=lambda x: x[0])
        quiet = case.split(":")[0] in ("talk", "none")
        good = seen is None if quiet else seen is not None and seen <= WITHIN
        stall = ticker.within(at - 0.05, at + WITHIN)
        if stall and not good:
            print(f"CASE stalled {case}: the computer stood still for {stall * 1000:.0f} ms, not judged")
            continue
        hops = []
        for hop in ("act/request", "light/request", "light/show"):
            t = next((t for t, topic, its, _ in asked if topic == hop and its and at - 0.02 <= t <= at + 1.0), None)
            hops.append("-" if t is None else f"{(t - at) * 1000:.0f}")
        print(f"CASE {'ok ' if good else 'bad'} {case:32} seen after {'never' if seen is None else f'{seen * 1000:5.0f} ms'}"
              f"  moved {far:5.1f} in 0.3 s, its breath {breath:4.1f}; lightness {before[0]:.0f} to {colour[0]:.0f}"
              f"; asked, given, shown after {' '.join(hops)} ms")


if __name__ == "__main__":
    main()
