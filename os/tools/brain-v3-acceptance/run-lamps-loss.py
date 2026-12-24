#!/usr/bin/env python3
"""Two real pai-lamps processes on one computer, their datagrams through a relay that loses some.

    python3 os/tools/brain-v3-acceptance/run-lamps-loss.py --bin DIR [--loss 0.3] [--tries 20] [--seed 1]

The script stands where pai-act does (`lamps/ask`, named so in the sim's table). It measures what pai-lamps alone
decides: whether two lamps agree, and how far apart the two start times are. The first movements need pai-act.
--bin holds pai-lamps, pai-bus and pai-sim built with --features pai-bus/sim-paths."""
import argparse, base64, json, os, random, shlex, shutil, socket, subprocess, sys, tempfile, threading, time


def now_us():
    return time.clock_gettime_ns(time.CLOCK_MONOTONIC) // 1000


class Relay(threading.Thread):
    def __init__(self, loss, seed):
        super().__init__(daemon=True)
        self.socket = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.socket.bind(("127.0.0.1", 0))
        self.port = self.socket.getsockname()[1]
        self.ports, self.loss, self.random = [], loss, random.Random(seed)
        self.passed = self.dropped = 0

    def run(self):
        while True:
            data, source = self.socket.recvfrom(65536)
            for port in self.ports:
                if port == source[1]:
                    continue
                if self.random.random() < self.loss:
                    self.dropped += 1
                else:
                    self.passed += 1
                    self.socket.sendto(data, ("127.0.0.1", port))


def free_port():
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as one:
        one.bind(("127.0.0.1", 0))
        return one.getsockname()[1]


class Lamp:
    def __init__(self, name, folder, release, port, relay):
        self.name, self.release, self.asked = name, release, 0
        self.bus = os.path.join(folder, name, "bus")
        os.makedirs(self.bus, mode=0o700)
        self.recording = os.path.join(folder, name, "rec.jsonl")
        self.env = dict(os.environ, LAMPS_NAME=name, LAMPS_PORT=str(port), LAMPS_TO=f"127.0.0.1:{relay}")
        self.log = open(os.path.join(folder, name, "log"), "w")
        self.running = [self.start([self.program("pai-lamps"), "--bus-root", self.bus]),
                        self.start([self.program("pai-bus"), "--root", self.bus, "record-all", self.recording])]

    def program(self, name):
        return os.path.join(self.release, name)

    def start(self, command):
        return subprocess.Popen(command, env=self.env, stdout=self.log, stderr=subprocess.STDOUT)

    def stop(self):
        for one in self.running:
            one.terminate()
        for one in self.running:
            one.wait(5)

    def said(self, topic, since):
        out = []
        if os.path.isfile(self.recording):
            for line in open(self.recording):
                try:
                    one = json.loads(line)
                except ValueError:
                    continue
                header = one.get("header") or {}
                if header.get("topic") == topic and header.get("at_us", 0) >= since:
                    out.append(json.loads(base64.b64decode(one["payload_b64"])))
        return out

    def wait(self, topic, fits, since, within):
        until = time.monotonic() + within
        while True:
            for body in self.said(topic, since):
                if fits(body):
                    return body
            if time.monotonic() >= until:
                return None
            time.sleep(0.05)

    def ask(self, **body):
        self.asked += 1
        body["id"] = f"{self.name}-{self.asked}-{now_us()}"
        table = " ".join(map(shlex.quote, (self.program("pai-sim"), "units", "started", self.bus)))
        call = " ".join(map(shlex.quote, (self.program("pai-bus"), "--root", self.bus, "call", "lamps/ask",
                                          "pai_msgs/LampsAsk", json.dumps(body), "--private", "on")))
        done = subprocess.run(["sh", "-c", f"{table} $$ pai-act && exec {call}"], env=self.env,
                              capture_output=True, text=True, timeout=20)
        return body["id"], (done.stdout + done.stderr).strip()


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bin", required=True)
    parser.add_argument("--loss", type=float, default=0.3)
    parser.add_argument("--tries", type=int, default=20)
    parser.add_argument("--seed", type=int, default=1)
    arguments = parser.parse_args()
    release = os.path.abspath(arguments.bin)
    folder = tempfile.mkdtemp(prefix="ll")
    relay = Relay(arguments.loss, arguments.seed)
    ports = [free_port(), free_port()]
    relay.ports = ports
    relay.start()
    lamps = [Lamp(name, folder, release, port, relay.port) for name, port in zip(("lamp-a", "lamp-b"), ports)]
    a, b = lamps
    counts = dict(heard=0, agreed=0, one_sided=0, neither=0, stop_both=0)
    gaps, heard_ms = [], []
    try:
        time.sleep(1.5)
        for n in range(arguments.tries):
            since = now_us()
            _, reply = a.ask(op="invite", actions=[{"kind": "body", "what": "nod"}], to="lamp-b", in_ms=4000)
            invited = b.wait("lamps/invited", lambda p: p.get("from") == "lamp-a", since, 3.0)
            if n == 0:
                print("first invite reply:", reply[:200])
            if invited:
                counts["heard"] += 1
                heard_ms.append((invited["at_us"] - since) / 1000)
                code = invited["code"]
                b.ask(op="join", code=code)
                agreed = lambda p: p.get("code") == code and p.get("state") == "agreed"
                plans = [lamp.wait("lamps/plan", agreed, since, 3.0) for lamp in lamps]
                for lamp, seen, other in zip(lamps, plans, reversed(plans)):
                    if seen is None and other is not None:
                        print(f"  try {n}: only {'b' if lamp is a else 'a'} has the plan", flush=True)
                if all(plans):
                    counts["agreed"] += 1
                    gaps.append(abs(plans[0]["start_us"] - plans[1]["start_us"]) / 1000)
                elif any(plans):
                    counts["one_sided"] += 1
                else:
                    counts["neither"] += 1
                if any(plans):
                    a.ask(op="stop", code=code)
                    off = lambda p: p.get("code") == code and p.get("state") == "off"
                    seen = [lamp.wait("lamps/plan", off, since, 3.0) for lamp, plan in zip(lamps, plans) if plan]
                    counts["stop_both"] += all(seen)
            # No pai-act ends a plan here: each side is cleared by hand (refused where there is none).
            if invited:
                b.ask(op="stop", code=invited["code"])
                a.ask(op="stop", code=invited["code"])
            # Under the receive limit of 30 new messages a minute from one address.
            time.sleep(max(0.0, 7.0 - (now_us() - since) / 1e6))
    finally:
        for lamp in lamps:
            lamp.stop()
    worst = lambda v: f"median {sorted(v)[len(v) // 2]:.1f} ms, worst {max(v):.1f} ms" if v else "none"
    print(f"loss {arguments.loss:.0%}: {relay.dropped} of {relay.dropped + relay.passed} datagrams dropped; {arguments.tries} tries")
    print(counts)
    print("ask to lamps/invited:", worst(heard_ms))
    print("start gap between the two plans:", worst(gaps))
    print("folder", folder)


if __name__ == "__main__":
    sys.exit(main())
