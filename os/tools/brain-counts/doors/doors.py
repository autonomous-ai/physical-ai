#!/usr/bin/env python3
"""How long one ask of the robot takes by each door, with no model: the bus, the SDK's tool server, a Python
program from its start, and the `pai` command. On a virtual lamp that already runs (README.md).

    python doors.py LAMP_DIR KIT_PORT --bin TARGET_RELEASE [--runs 30]

Two asks. `light`: actions/call light_colour, blue and warm by turns, so each one changes the ring. `nothing`:
a function there is none of, refused at once by the same program, so what is left is the door's own time.
Run it with the Python the SDK is installed in: that one runs the program, the server and `pai`.
"""

import argparse
import itertools
import json
import os
import statistics
import subprocess
import sys
import threading
import time

COLOURS = ("blue", "warm")
NOTHING = {"name": "no_such_function", "args": {}}
PROGRAM = """
import time; now = lambda: time.clock_gettime_ns(time.CLOCK_MONOTONIC) // 1000
began = now()
import json, sys
import pai
imported = now()
with pai.connect():
    connected = now()
    try:
        answer = pai.call("actions/call", json.loads(sys.argv[1]))
    except pai.ServiceError as error:
        answer = {"ok": False, "error": str(error)}
    answered = now()
print(json.dumps({"began": began, "imported": imported, "connected": connected, "answered": answered, "answer": answer}))
"""


def now():
    return time.clock_gettime_ns(time.CLOCK_MONOTONIC) // 1000


TURN = itertools.count()


def ask(kind):
    """The next ask: a light is never asked for the colour it already has. The bus's callers begin at blue and end at
    warm (their count is even), so the turns go on from there."""
    return NOTHING if kind == "nothing" else {"name": "light_colour", "args": {"colour": COLOURS[next(TURN) % 2]}}


def went(kind, answer):
    """Whether the lamp answered as it should: a light changed, or the function refused."""
    text = json.dumps(answer)
    if kind == "nothing":
        return "I can't do that." in text
    return "My light is" in text or '"isError": false' in text


class Lamp:
    def __init__(self, folder, bins):
        self.bus, self.bins, self.seen = os.path.abspath(os.path.join(folder, "bus")), os.path.abspath(bins), []
        self.watcher = subprocess.Popen([self.tool, self.bus, "watch"], stdout=subprocess.PIPE, text=True)
        threading.Thread(target=self._watch, daemon=True).start()
        time.sleep(0.5)
        self.seen.clear()  # The values kept from before.

    @property
    def tool(self):
        return os.path.join(self.bins, "examples", "doors_bus")

    def _watch(self):
        for line in self.watcher.stdout:
            self.seen.append(json.loads(line))

    def first(self, topic, began, ended):
        return next((e["at"] for e in list(self.seen) if e["topic"] == topic and began <= e["at"] <= ended + 50_000), None)

    def by_bus(self, way, unit, count, *more):
        """One caller on the bus, named to the lamp's table as the part it stands for."""
        caller = subprocess.Popen([self.tool, self.bus, way, str(count), *more], stdin=subprocess.PIPE,
                                  stdout=subprocess.PIPE, text=True)
        subprocess.run([os.path.join(self.bins, "pai-sim"), "units", "started", self.bus, str(caller.pid), unit], check=True)
        said, _ = caller.communicate("go\n", timeout=300)
        return [json.loads(line) for line in said.splitlines()]


class Server:
    """`pai mcp`, as an agent holds it: started once, asked many times."""

    def __init__(self, environment, command=(sys.executable, "-m", "pai", "mcp"), tool="actions_call"):
        self.began, self.n, self.tool = now(), 0, tool
        self.process = subprocess.Popen([*command, "--allow-actions", "--allow-private"], stderr=subprocess.DEVNULL,
                                        stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env=environment)
        self.say("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "doors", "version": "0"}})
        self.ready = now()
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
        self.tools = len(json.dumps(self.say("tools/list", {})["tools"]))

    def say(self, method, params):
        self.n += 1
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params}) + "\n")
        self.process.stdin.flush()
        for line in self.process.stdout:
            said = json.loads(line)
            if said.get("id") == self.n:
                return said["result"]
        raise SystemExit("the tool server ended")

    def call(self, body):
        began = now()
        answer = self.say("tools/call", {"name": self.tool, "arguments": body})
        return {"began": began, "ended": now(), "answer": answer}

    def close(self):
        self.process.stdin.close()
        self.process.wait(10)


def run(command, environment):
    began = now()
    done = subprocess.run(command, env=environment, capture_output=True, text=True, timeout=60)
    return began, now(), done.stdout + done.stderr


def ms(values):
    values = sorted(values)
    if not values:
        return "-"
    return f"{statistics.median(values) / 1000:.1f} ({values[0] / 1000:.1f} to {values[min(len(values) - 1, int(len(values) * 0.95))] / 1000:.1f})"


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("folder")
    p.add_argument("port", type=int)
    p.add_argument("--bin", required=True)
    p.add_argument("--pai-mcp", help="sdk/mcp's own server, the one with 37 robot_* tools, in an environment of its own")
    p.add_argument("--runs", type=int, default=30)
    args = p.parse_args()
    args.runs += args.runs % 2
    environment = {**os.environ, "ROBOT": f"127.0.0.1:{args.port}"}
    lamp = Lamp(args.folder, args.bin)
    pai = os.path.join(os.path.dirname(sys.executable), "pai")
    print(f"load {os.getloadavg()[0]:.1f}, Python {sys.version.split()[0]}, {args.runs} asks each; "
          "ms, middle (least to 95th of 100)\n")
    print("| Door | Ask | To the answer | To the light asked | To the light shown | Wrong |\n|---|---|---:|---:|---:|---:|")
    parts = {}

    def row(door, kind, calls, topic="light/command"):
        asked, shown = [], []
        for c in calls:
            for heard, found in ((topic, asked), ("light/state", shown)):
                at = lamp.first(heard, c["began"], c["ended"]) if kind == "light" else None
                if at:
                    found.append(at - c["began"])
        wrong = sum(not went(kind, c["answer"]) for c in calls)
        print(f"| {door} | {kind} | {ms([c['ended'] - c['began'] for c in calls])} | {ms(asked)} | {ms(shown)} | {wrong} of {len(calls)} |", flush=True)
        if wrong:
            print("  wrong, for one:", json.dumps(next(c["answer"] for c in calls if not went(kind, c["answer"])))[:300], file=sys.stderr)

    row("bus, the talk's way (act/ask)", "light", lamp.by_bus("talk", "pai-mind", args.runs))
    row("bus, straight (actions/call)", "light", lamp.by_bus("act", "pai-act", args.runs))
    row("bus, straight (actions/call)", "nothing", lamp.by_bus("act-tools", "pai-act", args.runs))
    row("bus, straight, a new client each time", "nothing", lamp.by_bus("act-tools", "pai-act", args.runs, "new"))
    firsts, ready = {"light": [], "nothing": []}, []
    for kind in ("light", "nothing"):
        kept = []
        for _ in range(5):
            server = Server(environment)
            ready.append(server.ready - server.began)
            for n in range(1 + args.runs // 5):
                (kept if n else firsts[kind]).append(server.call(ask(kind)))
                time.sleep(0.15)
            size = server.tools
            server.close()
        row("tool server, already running", kind, kept)
        row("tool server, its first call", kind, firsts[kind])
    if args.pai_mcp:
        first, kept, up = [], [], []
        for _ in range(5):
            server = Server(environment, (args.pai_mcp,), "robot_light")
            up.append(server.ready - server.began)
            for n in range(1 + args.runs // 5):
                (kept if n else first).append(server.call({"colour": COLOURS[next(TURN) % 2]}))
                time.sleep(0.15)
            whole = server.tools
            server.close()
        # It borrows the light (`light/request`); the lamp's own setting is not touched.
        row("sdk/mcp's server, already running", "light", kept, "light/request")
        row("sdk/mcp's server, its first call", "light", first, "light/request")
    for kind in ("light", "nothing"):
        calls = []
        for n in range(args.runs):
            began, ended, said = run([sys.executable, "-c", PROGRAM, json.dumps(ask(kind))], environment)
            told = json.loads(said.strip().splitlines()[-1])
            calls.append({"began": began, "ended": ended, "answer": told["answer"]})
            for name, a, b in (("python starts", began, told["began"]), ("import pai", told["began"], told["imported"]),
                               ("connect", told["imported"], told["connected"]), (f"the call, {kind}", told["connected"], told["answered"]),
                               ("close and exit", told["answered"], ended)):
                parts.setdefault(name, []).append(b - a)
            time.sleep(0.1)
        row("a Python program, from its start", kind, calls)
    for kind in ("light", "nothing"):
        calls = []
        for n in range(args.runs):
            began, ended, said = run([pai, "service", "call", "actions/call", json.dumps(ask(kind))], environment)
            calls.append({"began": began, "ended": ended, "answer": said})
            time.sleep(0.1)
        row("the `pai` command", kind, calls)
    print("\n| Inside the Python program | ms |\n|---|---:|")
    for name, values in parts.items():
        print(f"| {name} | {ms(values)} |")
    print(f"| (the tool server, from its start to ready) | {ms(ready)} |")
    if args.pai_mcp:
        print(f"| (sdk/mcp's server, from its start to ready) | {ms(up)} |\n\nIts list of tools is {whole} characters of JSON.")
    print(f"\nThe tool server's list of tools is {size} characters of JSON. Load at the end {os.getloadavg()[0]:.1f}.")
    lamp.watcher.terminate()


if __name__ == "__main__":
    main()
