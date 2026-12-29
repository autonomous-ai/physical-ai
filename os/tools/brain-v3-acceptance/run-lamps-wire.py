#!/usr/bin/env python3
"""Two virtual lamps on one computer that hear each other: the wire of lamps together.

    cargo build -p pai-lamps -p pai-bus --bins --examples --features pai-bus/sim-paths
    python3 os/tools/brain-v3-acceptance/run-lamps-wire.py BIN_DIR [--words]

`--words`: for programs built with `--features pai-lamps/compare-words`, the comparison's way with words.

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


#: The programs were built with `--features pai-lamps/compare-words`: the comparison's way with words.
WORDS = "--words" in sys.argv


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
        self.rows = ""
        self.stand_ins = {}

    def stand_in(self, part, line):
        """Says `line` on this lamp's bus as its voice (speak), speaker (sound) or gate."""
        if part not in self.stand_ins:
            one = subprocess.Popen([os.path.join(self.bins, "examples", "lamps-stand-in"), self.bus, part],
                                   stdin=subprocess.PIPE, stdout=self.log, stderr=self.log, text=True)
            self.stand_ins[part] = one
            self.rows += row(one.pid, f"pai-{part}.service")
            self.table()
            time.sleep(1)
        self.stand_ins[part].stdin.write(line + "\n")
        self.stand_ins[part].stdin.flush()

    def table(self):
        with open(os.path.join(self.bus, "sim-units.tsv"), "w") as table:
            table.write(row(os.getpid(), "pai-mind.service") + row(self.part.pid, "pai-lamps.service") + self.rows)

    def start(self):
        self.part = subprocess.Popen([os.path.join(self.bins, "pai-lamps"), "--bus-root", self.bus],
                                     env=self.environment, stdout=self.log, stderr=self.log)
        self.table()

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


def nowhere(lamp, word, *files):
    """`word` is in no file of this lamp: not on its bus, in its journal or in what was read off it."""
    lamp.log.flush()
    found = [lamp.log.name, *files]
    for folder, _, names in os.walk(lamp.bus):
        found += [os.path.join(folder, name) for name in names]
    for path in found:
        if os.path.isfile(path):
            with open(path, "rb") as kept:
                if word.encode() in kept.read():
                    raise SystemExit(f"FAIL  {word!r} is kept in {path}")
    print(f"ok    {lamp.name} keeps {word!r} nowhere", flush=True)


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

        # Nothing on lamp-b reads lamps/heard yet, a tap of ours aside: a text for it is neither taken nor receipted.
        aside = os.path.join(root, "aside.txt")
        with open(aside, "w") as out:
            taps.append(subprocess.Popen(b.bus_command("tap", "lamps/heard", "--seconds", "6"), stdout=out, stderr=out))
        unread = os.path.join(root, "unread.txt")
        with open(unread, "w") as out:
            taps.append(subprocess.Popen(a.bus_command("tap", "lamps/sent", "--seconds", "6"), stdout=out, stderr=out))
        time.sleep(1.5)
        a.run("call", "lamps/ask", "pai_msgs/LampsAsk",
              json.dumps({"op": "tell", "id": "tell-0", "text": "is anybody reading"}), "--private", "on")
        until("with no reader there, the sender is told nobody has it", lambda: '"got":[]' in open(unread).read().replace(" ", ""), 5)
        taps[-1].wait(10)

        heard = os.path.join(root, "heard.txt")
        sent = os.path.join(root, "sent.txt")
        for lamp, topic, into in ((b, "lamps/heard", heard), (a, "lamps/sent", sent)):
            with open(into, "w") as out:
                # A text is taken only while its reader is there, by name.
                name = ("--name", "thought") if topic == "lamps/heard" else ()
                taps.append(subprocess.Popen(lamp.bus_command("tap", topic, "--seconds", "20", *name), stdout=out, stderr=out))
        time.sleep(1.5)
        reply = a.run("call", "lamps/ask", "pai_msgs/LampsAsk",
                      json.dumps({"op": "tell", "id": "tell-1", "text": "good morning from a"}), "--private", "on")
        if '"accepted":true' not in reply.replace(" ", ""):
            raise SystemExit(f"FAIL  the ask: {reply!r}")
        until("the line is heard on the other", lambda: "good morning from a" in open(heard).read(), 5)
        until("and the sender is told who has it", lambda: '"got":["lamp-b"]' in open(sent).read().replace(" ", ""), 5)
        if open(heard).read().count("good morning from a") != 1:
            raise SystemExit("FAIL  the line was heard more than once")

        # Messages between lamps are counted until a person speaks here, as pai-hear alone tells.
        def count(number, text):
            reply = a.run("call", "lamps/ask", "pai_msgs/LampsAsk",
                          json.dumps({"op": "tell", "id": text.replace(" ", "-"), "text": text}), "--private", "on")
            if '"accepted":true' not in reply.replace(" ", ""):
                raise SystemExit(f"FAIL  the ask: {reply!r}")
            until(f"message {number} in a row arrives", lambda: text in open(heard).read(), 5)
            said = next(line for line in open(heard).read().splitlines() if text in line).replace(" ", "")
            if f'"in_a_row":{number},' not in said and f'"in_a_row":{number}}}' not in said:
                raise SystemExit(f"FAIL  not {number} in a row: {said!r}")

        # Three: the one nobody read was sent too.
        count(3, "and again")
        a.stand_in("hear", "turn l-1")
        time.sleep(1)
        count(1, "after a person spoke")

        speaking = os.path.join(root, "speaking.txt")
        with open(speaking, "w") as out:
            taps.append(subprocess.Popen(b.bus_command("tap", "lamps/speaking", "--seconds", "40"), stdout=out, stderr=out))
        time.sleep(1.5)

        def told(on):
            return open(speaking).read().replace(" ", "").count(f'"on":{on}')

        def read():
            return open(speaking).read()

        a.stand_in("speak", "saying the kettle is on")
        until("the other is told that it speaks", lambda: told("true") == (2 if WORDS else 1), 5)
        if WORDS:
            until("and is handed the words", lambda: "kettle" in read(), 5)
            nowhere(b, "kettle")
        elif "kettle" in read():
            raise SystemExit("FAIL  words crossed")
        a.stand_in("sound", "over")
        until("and that it stopped, with how long", lambda: told("false") == 1 and '"ms":' in open(speaking).read(), 5)
        a.stand_in("speak", "private zanzibar from the bank")
        until("a private read is told as speaking", lambda: told("true") == (3 if WORDS else 2), 5)
        a.stand_in("gate", "stop")
        until("a person's stop ends it on the other too", lambda: told("false") == 2, 5)
        nowhere(b, "zanzibar", speaking)  # a private read's words never leave, either way

        a.stand_in("speak", "named Hey Lamp, good morning")
        a.stand_in("sound", "sounding")
        until("the other is told when its name sounds", lambda: '"name":true' in read().replace(" ", ""), 5)
        until("and when that is over", lambda: '"name":true' not in read().replace(" ", "").splitlines()[-1], 5)

        # A stop here ends what this lamp sends, and nothing of what the other says by itself.
        own = os.path.join(root, "speaking-at-a.txt")
        with open(own, "w") as out:
            taps.append(subprocess.Popen(a.bus_command("tap", "lamps/speaking", "--seconds", "12"), stdout=out, stderr=out))
        time.sleep(1.5)
        b.stand_in("speak", "saying here is your answer")
        until("lamp-a is told that lamp-b answers", lambda: '"on":true' in open(own).read().replace(" ", ""), 5)
        a.stand_in("gate", "stop")
        time.sleep(3)
        if '"on":false' in open(own).read().replace(" ", ""):
            raise SystemExit("FAIL  a stop at lamp-a ended lamp-b's own answer")
        print("ok    a stop at lamp-a leaves lamp-b's own answer running", flush=True)
        b.stand_in("sound", "over")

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

        # A lamp that sends its words beside: this script, on the port that was the dead one's.
        said = os.path.join(root, "said-beside.txt")
        b.stop()
        b.log.flush()
        a.stop()
        a.start()
        with open(said, "w") as out:
            taps.append(subprocess.Popen(a.bus_command("tap", "lamps/speaking", "--seconds", "8"), stdout=out, stderr=out))
        time.sleep(1.5)
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as other:
            other.bind(("127.0.0.1", ports[1]))
            for n, on in enumerate((True, False)):
                frame = {"boot": "x", "name": "lamp-b", "id": str(n), "to": "", "text": "speaking",
                         "data": {"act": "speaking", "on": on, "words": "quokka"}}
                other.sendto(json.dumps(frame).encode(), ("127.0.0.1", ports[0]))
                time.sleep(0.3)
        until("a frame with words is heard as speaking", lambda: '"on":false' in open(said).read().replace(" ", ""), 5)
        if WORDS:
            until("words sent beside are handed on", lambda: "quokka" in open(said).read(), 5)
            nowhere(a, "quokka")
        else:
            nowhere(a, "quokka", said)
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
        for lamp in (a, b):
            lamp.stop()
            for one in lamp.stand_ins.values():
                one.stdin.close()
                one.wait(5)
        shutil.rmtree(root, ignore_errors=True)


main()
