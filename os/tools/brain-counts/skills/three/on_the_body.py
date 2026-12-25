#!/usr/bin/env python3
"""An agent's calls on a running body: "look for my keys" and "do a little dance", start to end, and a stop in the middle.

The agent here is a plain MCP client that calls `robot.py serve`, one tool after another, as Hermes does, with no model: so the
times are the robot's half alone. Each run has a virtual lamp of its own, as a stop holds the lamp until somebody speaks to it.

    BIN=.../target/debug python3 on_the_body.py [RUNS]"""
import json, os, signal, statistics, subprocess, sys, tempfile, threading, time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from robot import Bus

DANCE = ["bob", "tilt", "look_left", "look_right", "lean", "happy_wiggle"]
SEES = {"desk": "a mug and some papers", "left": "a plant", "right": "a bunch of keys"}
STOP_AFTER_S = 5.0
# The base's turn, the head's roll and its pitch: the arm breathes at rest, all the time. Radians they waver by at rest.
JOINTS, STILL = (0, 3, 4), 0.02


class Agent:
    """A tool server and the one who calls it."""

    def __init__(self, folder):
        self.server = subprocess.Popen([sys.executable, os.path.join(HERE, "robot.py"), "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                       text=True, env={**os.environ, "ROBOT": folder, "SEES": json.dumps(SEES)})
        self.n = 0
        self.ask("initialize", protocolVersion="2025-06-18")

    def ask(self, method, **params):
        self.n += 1
        print(json.dumps({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params}), file=self.server.stdin, flush=True)
        return json.loads(self.server.stdout.readline())["result"]

    def call(self, name, **args):
        told = self.ask("tools/call", name=name, arguments=args)
        return told["content"][0]["text"], told["isError"]

    def close(self):
        self.server.stdin.close()
        self.server.wait(10)


class Body:
    """Where the joints are, by the body's own word, with the time it came."""

    def __init__(self, bus):
        self.seen, self.began = [], []
        self.taps = [bus.follow("body/joint_states", lambda told: self.seen.append((time.monotonic(), [told["position"][n] for n in JOINTS])))]

    def first_moved(self, since):
        """When any joint left where it was at `since`."""
        there = next(p for at, p in reversed(self.seen) if at <= since)
        return next((at for at, p in self.seen if at > since and max(abs(a - b) for a, b in zip(p, there)) > STILL), None)

    def still(self, since):
        """When the head came to rest: the first moment from which it stays where it is for a second."""
        for at, p in self.seen:
            if at >= since and all(max(abs(a - b) for a, b in zip(p, q)) <= STILL for later, q in self.seen if at < later <= at + 1):
                return at
        return float("nan")

    def close(self):
        for tap in self.taps:
            tap.terminate()


def lamp(folder, port):
    log = open(os.path.join(folder, "sim.log"), "w")
    sim = subprocess.Popen([os.path.join(os.environ["BIN"], "pai-sim"), "run", folder, "--bin-dir", os.environ["BIN"], f"--kit={port}", "--full", "--brain"],
                           stdout=log, stderr=log, start_new_session=True)
    bus, until = Bus(folder), time.monotonic() + 90
    while time.monotonic() < until:
        posture = bus.latest("body/posture") if os.path.isdir(os.path.join(folder, "bus", "act", "ask")) else None
        if posture and posture["stand"] == "standing" and not posture["moving"]:
            time.sleep(3)
            return sim, bus
        time.sleep(0.5)
    raise SystemExit(f"the virtual lamp didn't stand up: {folder}/sim.log")


def one(run, port):
    with tempfile.TemporaryDirectory(prefix="ob", dir=os.path.expanduser("~/.lampsim")) as folder:
        sim, bus = lamp(folder, port)
        try:
            agent, body, row = Agent(folder), Body(bus), {}
            time.sleep(1)
            asked = time.monotonic()
            for where in ("desk", "left", "right"):
                told, failed = agent.call("look", where=where)
                row.setdefault("looks", []).append("done" if not failed else told)
                if "keys" in told:
                    break
            row["search over"], row["search, first moved"] = time.monotonic() - asked, (body.first_moved(asked) or float("nan")) - asked
            row["found"] = "keys" in told
            time.sleep(2)
            asked = time.monotonic()
            told, failed = agent.call("dance", moves=DANCE)
            row["dance over"], row["dance, first moved"], row["danced"] = time.monotonic() - asked, (body.first_moved(asked) or float("nan")) - asked, not failed
            time.sleep(2)

            stopped = {}

            def stop():
                stopped["at"] = time.monotonic()
                stopped["said"] = bus.call("gate/ask_stop", "pai_msgs/GateAskStop", {"line": f"stop-{run}", "said_us": time.monotonic_ns() // 1000})["said"]

            timer = threading.Timer(STOP_AFTER_S, stop)
            timer.start()
            told, failed = agent.call("dance", moves=DANCE)
            ended = time.monotonic()
            timer.join()
            time.sleep(4)
            row["stop, the agent is told"], row["told"] = ended - stopped["at"], told if failed else "danced on"
            row["stop, the body is still"] = body.still(stopped["at"]) - stopped["at"]
            at = time.monotonic()
            told, failed = agent.call("move", move="nod")
            time.sleep(1)
            row["a move after it"] = told
            row["moved after it"] = body.first_moved(at) is not None
            agent.close()
            body.close()
            return row
        finally:
            os.killpg(sim.pid, signal.SIGTERM)
            sim.wait(20)


def main(runs):
    rows = []
    for run in range(runs):
        rows.append(one(run, 8811 + run))
        print(json.dumps(rows[-1]), file=sys.stderr, flush=True)
    print(f"| Of {runs} | |\n|---|---:|")
    for what, right in (("found the keys, at the third look", lambda r: r["found"]), ("all three looks made", lambda r: r["looks"] == ["done"] * 3), ("danced all six moves", lambda r: r["danced"]),
                        ("the stop ended the dance", lambda r: r["told"] != "danced on"), ("a move asked after it was refused, and none was made", lambda r: r["a move after it"].startswith("not done") and not r["moved after it"])):
        print(f"| {what} | {sum(map(bool, map(right, rows)))} |")
    print("\n| Seconds | median | slowest |\n|---|---:|---:|")
    for what in ("search, first moved", "search over", "dance, first moved", "dance over", "stop, the agent is told", "stop, the body is still"):
        took = [r[what] for r in rows]
        print(f"| {what} | {statistics.median(took):.2f} | {max(took):.2f} |")


if __name__ == "__main__":
    main(int(sys.argv[1]) if len(sys.argv) > 1 else 5)
