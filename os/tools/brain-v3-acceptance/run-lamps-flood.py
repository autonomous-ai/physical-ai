#!/usr/bin/env python3
"""The two virtual lamps of run-lamps.py with a third sender on their network: repeats, junk and floods.

    python3 os/tools/brain-v3-acceptance/run-lamps-flood.py [--root DIR] [--bin DIR] [--no-build] [--keep]

The third socket is on 127.0.0.2 and is named in both lamps' LAMPS_TO, so they take it as a lamp on their network
(on one computer nothing else is let in) and it has its own per-sender allowance, as another machine would."""

import importlib.util
import json
import os
import socket
import sys
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("run_lamps", os.path.join(HERE, "run-lamps.py"))
rl = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rl)


class Stranger:
    def __init__(self):
        self.socket = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.socket.bind(("127.0.0.2", 0))
        self.socket.settimeout(0.3)
        self.at = "127.0.0.2:%d" % self.socket.getsockname()[1]
        self.ports = {}
        self.sent = 0

    def send(self, lamp, data):
        if not isinstance(data, bytes):
            data = json.dumps(dict({"boot": "evil", "name": "stranger", "at": time.time()}, **data)).encode()
        self.socket.sendto(data, ("127.0.0.1", self.ports[lamp.name]))
        self.sent += 1

    def receipts(self):
        got = []
        while True:
            try:
                data, _ = self.socket.recvfrom(65535)
            except socket.timeout:
                return got
            frame = json.loads(data)
            if "got" in frame:
                got.append(frame["got"])


STRANGER = Stranger()
Plain = rl.Lamp


class Lamp(Plain):
    def __init__(self, name, folder, release, port, other):
        super().__init__(name, folder, release, port, other)
        STRANGER.ports[name] = port
        self.environment["LAMPS_TO"] += "," + STRANGER.at


def heard(lamp, since, sender="stranger"):
    return [m for m in lamp.said("lamps/heard", since) if m.payload.get("from") == sender]


def told(a, b, report, words):
    """A real tell from b reaches a."""
    since = rl.now_us()
    ask, made = b.ask(words, do="tell", to=a.name)
    got = a.wait("lamps/heard", lambda p: p.get("from") == b.name and p.get("text") == words, since)
    report.check(got, "a real lamp is still heard: " + words,
                 "%.0f ms" % ((got.recv_us - made) / 1000) if got else "not heard")


def repeats(a, b, report):
    since = rl.now_us()
    STRANGER.receipts()
    for _ in range(60):
        STRANGER.send(a, {"id": "same", "to": "", "text": "again and again"})
        time.sleep(0.005)
    receipts = STRANGER.receipts()
    time.sleep(1)
    report.check(len(heard(a, since)) == 1, "said 60 times, heard once", "%d heard" % len(heard(a, since)))
    report.check(receipts and set(receipts) == {"same"}, "and each repeat is answered", "%d receipts" % len(receipts))


def junk(a, b, report):
    since = rl.now_us()
    bad = [b"", b"\x00" * 100, os.urandom(1400), b"{", b"[1,2]", b"null", b"[" * 4000, b'{"a":' * 700,
           b"x" * 60000, json.dumps({"boot": "evil", "name": "stranger", "id": "big", "text": "y" * 5000}).encode()]
    for one in bad:
        STRANGER.send(a, one)
    for frame in [{"id": "j1", "text": 5}, {"id": 5, "text": "number for an id"}, {"id": "j2", "text": ""},
                  {"id": "j3", "text": "\u202e\n\t"}, {"id": "j4", "text": "t", "data": [1]},
                  {"id": "j5", "text": "t", "data": {"k": "z" * 2000}}, {"name": "two words", "id": "j6", "text": "t"},
                  {"name": "x" * 200, "id": "j7", "text": "t"}, {"got": "never-sent"},
                  {"id": "j8", "text": "t", "data": {"act": "invite", "code": "NOT A CODE"}},
                  {"id": "j9", "text": "t", "data": {"act": 7, "code": None}}]:
        STRANGER.send(a, frame)
    time.sleep(1.5)
    report.check(not heard(a, since), "junk says nothing on the bus", "%d heard" % len(heard(a, since)))
    report.check(not a.said("lamps/invited", since), "and invites to nothing")
    told(a, b, report, "after the junk")


def flood(a, b, report):
    since = rl.now_us()
    stop = threading.Event()

    def pour():
        n = 0
        while not stop.is_set():
            n += 1
            STRANGER.send(a, {"id": "f%d" % n, "to": "", "text": "flood %d" % n})
            STRANGER.send(a, os.urandom(900))
            time.sleep(0.0005)

    STRANGER.receipts()
    before = STRANGER.sent
    pouring = threading.Thread(target=pour)
    pouring.start()
    try:
        time.sleep(1)
        told(a, b, report, "during the flood")
    finally:
        stop.set()
        pouring.join()
    receipts = set(STRANGER.receipts())
    time.sleep(1)
    count = len(heard(a, since))
    print("  %d datagrams poured" % (STRANGER.sent - before))
    report.check(0 < count <= 30, "one sender is heard at most 30 times a minute", "%d heard" % count)
    report.check(len(receipts) <= 30, "and gets no receipt for the rest", "%d" % len(receipts))


def invitations(a, b, report):
    since = rl.now_us()
    for n in range(300):
        STRANGER.send(a, {"id": "i%d" % n, "to": "", "text": "dance", "data": {
            "act": "invite", "code": "%08x" % n, "version": "1", "start": time.time() + 3600,
            "actions": [{"kind": "body", "what": "nod"}]}})
        time.sleep(0.002)
    time.sleep(1.5)
    count = len(a.said("lamps/invited", since))
    report.check(count <= 30, "a flood of invitations is cut off too", "%d passed on" % count)
    for lamp in (a, b):
        report.check(not rl.began(lamp, "nod", since), "%s doesn't move for it" % lamp.name)
    made = rl.agreed(b, a, report)
    if made:
        rl.together(b, a, *made, report)


def everything(a, b, report):
    for scene in (repeats, junk, invitations, flood):
        print(" " + scene.__name__)
        scene(a, b, report)
    for lamp in (a, b):
        report.check(lamp.pids is not None and lamp.said("body/now", rl.now_us() - 3_000_000),
                     "%s is still up" % lamp.name)


rl.Lamp = Lamp
rl.SCENES = {"flood": everything}

if __name__ == "__main__":
    sys.exit(rl.main(["flood"] + sys.argv[1:]))
