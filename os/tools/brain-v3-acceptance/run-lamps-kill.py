#!/usr/bin/env python3
"""Two real pai-lamps on one computer; one is killed (SIGKILL) at three moments of an invitation and started again.

    python3 os/tools/brain-v3-acceptance/run-lamps-kill.py --bin DIR

The script stands where pai-act does and as the unit's restart does. It reads both lamps' `lamps/plan`. --bin as
for run-lamps-loss.py."""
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
        # A lamp with no word from its gate is held, and may not join.
        table = " ".join(map(shlex.quote, (self.program("pai-sim"), "units", "started", self.bus)))
        gate = " ".join(map(shlex.quote, (self.program("pai-gate"), "--bus-root", self.bus)))
        self.running.append(self.start(["sh", "-c", f"{table} $$ pai-gate && exec {gate}"]))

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
    release = os.path.abspath(parser.parse_args().bin)
    moments = ("invited, not agreed", "agreed, before the start", "agreed, after the start")
    failed = 0
    for moment in moments:
        for victim in (0, 1):
            folder = tempfile.mkdtemp(prefix="lk")
            relay = Relay(0.0, 1)
            ports = [free_port(), free_port()]
            relay.ports = ports
            relay.start()
            lamps = [Lamp(n, folder, release, p, relay.port) for n, p in zip(("lamp-a", "lamp-b"), ports)]
            try:
                problem = run(moment, lamps, victim)
            finally:
                for lamp in lamps:
                    lamp.stop()
            who = ("the inviter", "the invited")[victim]
            print(f"{moment}, {who} killed: {problem or 'ok'}" + (f"  ({folder})" if problem else ""), flush=True)
            failed += bool(problem)
            shutil.rmtree(folder) if not problem else None
    return 1 if failed else 0


def run(moment, lamps, victim):
    a, b = lamps
    time.sleep(1.5)
    since = now_us()
    a.ask(op="invite", actions=[{"kind": "body", "what": "nod"}], to="lamp-b", in_ms=6000)
    invited = b.wait("lamps/invited", lambda p: p.get("from") == "lamp-a", since, 3.0)
    if not invited:
        return "not invited"
    code = invited["code"]
    state = lambda s: lambda p: p.get("code") == code and p.get("state") == s
    if moment != "invited, not agreed":
        b.ask(op="join", code=code)
        if not all(lamp.wait("lamps/plan", state("agreed"), since, 3.0) for lamp in lamps):
            return "no plan on both"
        if moment == "agreed, after the start":
            time.sleep(max(0.0, (invited["start_us"] - now_us()) / 1e6 + 0.5))
    dead = lamps[victim].running[0]
    dead.kill()
    dead.wait(5)
    time.sleep(1.0)  # the unit's RestartSec
    killed = now_us()
    lamps[victim].running[0] = lamps[victim].start([lamps[victim].program("pai-lamps"), "--bus-root", lamps[victim].bus])
    if moment == "invited, not agreed":
        time.sleep(3.0)
        kept = [p for lamp in lamps for p in lamp.said("lamps/plan", since) if p.get("state") == "agreed"]
        return "a plan was agreed" if kept else None
    for lamp in lamps:
        off = lamp.wait("lamps/plan", state("off"), killed, 3.0)
        if not off:
            return f"{lamp.name} still has it agreed"
        print(f"    {lamp.name}: off ({off.get('why')}) {(off['at_us'] - killed) / 1000:.0f} ms after the restart", flush=True)
    return None


if __name__ == "__main__":
    sys.exit(main())
