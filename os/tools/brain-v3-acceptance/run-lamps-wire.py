#!/usr/bin/env python3
"""Two virtual lamps on one computer that hear each other: the wire of lamps together.

    cargo build -p pai-lamps -p pai-bus --features pai-bus/sim-paths
    python3 os/tools/brain-v3-acceptance/run-lamps-wire.py BIN_DIR

Each lamp is a `pai-lamps` on its own bus and its own `LAMPS_PORT`, its datagrams said to the other's on
127.0.0.1 (`LAMPS_TO`), so nothing leaves this computer. This script stands where the mind does: the parts'
table of its bus names it `pai-mind`, and it asks `lamps/ask`. About two minutes: a lamp killed outright is
waited out. Exit 0: every check passed. Only what this starts is stopped."""

import json
import os
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time


def free_ports():
    held = [socket.socket(socket.AF_INET, socket.SOCK_DGRAM) for _ in range(2)]
    for one in held:
        one.bind(("127.0.0.1", 0))
    ports = [one.getsockname()[1] for one in held]
    for one in held:
        one.close()
    return ports


def row(pid, unit):
    with open(f"/proc/{pid}/stat") as stat:
        start = stat.read().rsplit(")", 1)[1].split()[19]
    return f"{pid}\t{start}\t{unit}\tpai\n"


class Lamp:
    def __init__(self, bins, root, name, port, other):
        self.bins, self.name = bins, name
        self.bus = os.path.join(root, name)
        os.makedirs(self.bus, mode=0o700)
        self.environment = dict(os.environ, LAMPS_NAME=name, LAMPS_PORT=str(port), LAMPS_TO=f"127.0.0.1:{other}")
        self.log = open(os.path.join(root, name + ".log"), "a")
        self.part = None

    def start(self):
        self.part = subprocess.Popen([os.path.join(self.bins, "pai-lamps"), "--bus-root", self.bus],
                                     env=self.environment, stdout=self.log, stderr=self.log)
        with open(os.path.join(self.bus, "sim-units.tsv"), "w") as table:
            table.write(row(os.getpid(), "pai-mind.service") + row(self.part.pid, "pai-lamps.service"))

    def stop(self, how=signal.SIGTERM):
        if self.part and self.part.poll() is None:
            self.part.send_signal(how)
            self.part.wait(5)

    def bus_command(self, *words):
        return [os.path.join(self.bins, "pai-bus"), "--root", self.bus, *words]

    def run(self, *words):
        return subprocess.run(self.bus_command(*words), capture_output=True, text=True, timeout=20).stdout

    def near(self):
        for line in self.run("latest", "lamps/near").splitlines():
            at = line.find('{"at_us"')
            at = line.find('{"lamps"') if at < 0 else at
            if at >= 0:
                return json.JSONDecoder().raw_decode(line[at:])[0]["lamps"]
        return None


def until(what, holds, within):
    began = time.monotonic()
    while time.monotonic() - began < within:
        if holds():
            print(f"ok    {what} ({time.monotonic() - began:.1f} s)", flush=True)
            return
        time.sleep(0.1)
    raise SystemExit(f"FAIL  {what}: not within {within} s")


def main():
    bins = os.path.abspath(sys.argv[1])
    root = tempfile.mkdtemp(prefix="lamps-wire-")
    ports = free_ports()
    a = Lamp(bins, root, "lamp-a", ports[0], ports[1])
    b = Lamp(bins, root, "lamp-b", ports[1], ports[0])
    taps = []
    try:
        a.start()
        time.sleep(1)
        b.start()
        until("each finds the other", lambda: a.near() == ["lamp-b"] and b.near() == ["lamp-a"], 5)

        heard = os.path.join(root, "heard.txt")
        sent = os.path.join(root, "sent.txt")
        for lamp, topic, into in ((b, "lamps/heard", heard), (a, "lamps/sent", sent)):
            with open(into, "w") as out:
                taps.append(subprocess.Popen(lamp.bus_command("tap", topic, "--seconds", "20"), stdout=out, stderr=out))
        time.sleep(1.5)
        reply = a.run("call", "lamps/ask", "pai_msgs/LampsAsk",
                      json.dumps({"op": "tell", "id": "tell-1", "text": "good morning from a"}), "--private", "on")
        if '"accepted":true' not in reply.replace(" ", ""):
            raise SystemExit(f"FAIL  the ask: {reply!r}")
        until("the line is heard on the other", lambda: "good morning from a" in open(heard).read(), 5)
        until("and the sender is told who has it", lambda: '"got":["lamp-b"]' in open(sent).read().replace(" ", ""), 5)
        if open(heard).read().count("good morning from a") != 1:
            raise SystemExit("FAIL  the line was heard more than once")

        b.stop()
        until("a lamp that says goodbye is gone at once", lambda: a.near() == [], 3)
        b.start()
        until("and is found again when it starts", lambda: a.near() == ["lamp-b"] and b.near() == ["lamp-a"], 5)
        b.stop(signal.SIGKILL)
        time.sleep(40)
        if a.near() != ["lamp-b"]:
            raise SystemExit(f"FAIL  a silent lamp was forgotten early: {a.near()}")
        print("ok    a lamp that dies is still there after 40 s", flush=True)
        until("and is forgotten", lambda: a.near() == [], 60)
    except BaseException:
        for lamp in (a, b):
            lamp.log.flush()
            with open(lamp.log.name) as log:
                print(f"--- {lamp.name}\n{log.read()[-2000:]}", file=sys.stderr)
        raise
    finally:
        for tap in taps:
            if tap.poll() is None:
                tap.terminate()
        a.stop()
        b.stop()
        shutil.rmtree(root, ignore_errors=True)


main()
