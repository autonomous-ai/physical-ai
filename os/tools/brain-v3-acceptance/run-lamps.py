#!/usr/bin/env python3
"""Two virtual lamps on one computer that hear each other, and the scenes of lamps together.

    python3 os/tools/brain-v3-acceptance/run-lamps.py SCENE [--root DIR] [--bin DIR] [--no-build] [--keep]

SCENE is `alive` (both lamps come up and each moves; needs no pai-lamps), `tell`, `join`, `decline`, `held`, `stop`
(and `stop-inviter`, `stop-during`, `stop-during-inviter`, `stop-ask`), `both` (both invite at once), `light`, `light-blue`, `act-gone` or `all`.

Each lamp is a `pai-sim run --kit --full --brain` of its own folder, on ports found free. One computer has one of
each port, so each lamp listens on its own `LAMPS_PORT` and says its datagrams to the other's (`LAMPS_TO`). No scene
clock: the two lamps must agree on a start time, and both buses stamp the computer's one monotonic clock, so what the
two recorders hold can be compared directly.

The script stands where the brain does: it asks `pai-act` on `act/ask` as `pai-mind` (written so in the sim's table),
with what a model would ask, and reads the invitation's code off the bus, which a fixed model script can't know.
The models themselves are the scripted ones and say nothing here; whether a real model tells, joins or declines is
measured elsewhere.

Exit 0: every check passed. 1: a check failed. 2: the run itself did not work. Only what this starts is stopped."""

import argparse
import importlib.util
import json
import os
import shlex
import signal
import socket
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))


def module(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    made = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(made)
    return made


rs = module("run_scene", "run-scene.py")
check = module("check", "check.py")

PACKAGES = tuple(dict.fromkeys(rs.PACKAGES + ("pai-act",)
                               + (("pai-lamps",) if os.path.isfile(os.path.join(rs.OS, "crates", "lamps", "Cargo.toml"))
                                  else ())))
#: What a lamp's program has to do something after it is asked, on a shared computer.
WITHIN_S = 8.0
#: From an invitation to its start: long enough for the script's answer, short for a run.
IN_MS = 6000
#: The two lamps' first movement, apart at most (lead's target for 25 Dec).
TOGETHER_MS = 150
#: Told on one lamp to heard on the other (the target is on Wi-Fi; on one computer it is far under).
TOLD_MS = 300


class Failed(Exception):
    pass


def now_us():
    return time.clock_gettime_ns(time.CLOCK_MONOTONIC) // 1000


def free_udp_ports(count):
    holding = [socket.socket(socket.AF_INET, socket.SOCK_DGRAM) for _ in range(count)]
    try:
        for one in holding:
            one.bind(("127.0.0.1", 0))
        return [one.getsockname()[1] for one in holding]
    finally:
        for one in holding:
            one.close()


class Lamp:
    def __init__(self, name, folder, release, port, other):
        self.name, self.folder, self.release = name, folder, release
        self.environment = rs.child_environment(release)
        self.environment.update(HOME=os.path.join(folder, "home"), PAI_SIM_SPEAKER="silent", LAMPS_NAME=name,
                                LAMPS_PORT=str(port), LAMPS_TO=f"127.0.0.1:{other}")
        os.makedirs(self.environment["HOME"], mode=0o700)
        self.bus = os.path.join(folder, "bus")
        self.recording = os.path.join(folder, "rec.jsonl")
        self.pids = rs.Pids(folder)
        self.asked = 0
        #: What the scripted model answers to "was it said to me?" (#12831).
        self.said_to = "lamp"

    def program(self, name):
        return os.path.join(self.release, name)

    def start(self):
        kit, listen = rs.free_ports(2)
        # The stream asks its model "was it said to me?" of each line nothing called (#12831): a scene's lines are said to
        # the lamp. Otherwise it says nothing, as the default script does.
        script = os.path.join(self.folder, "thought.script.json")
        with open(os.path.join(rs.OS, "crates", "model-standin", "scripts", "stream.json")) as default:
            stream = json.load(default)
        stream["turns"].insert(0, {"when": "Just now, somebody said", "again": True, "first_ms": 100, "say": self.said_to})
        with open(script, "w") as out:
            json.dump(stream, out)
        lamp = rs.start(self.pids, "lamp", [self.program("pai-sim"), "run", self.folder, "--listen",
                        f"127.0.0.1:{listen}", f"--kit={kit}", "--full", "--brain",
                        "--thought-script", script], "sim.log", self.environment, self.folder)
        rs.wait_alive(lamp, 12, f"{self.name} (pai-sim run)", self.folder, "sim.log")
        recorder = rs.start(self.pids, "recorder", [self.program("pai-bus"), "--root", self.bus, "record-all",
                            "--max-mb", "200", self.recording], "rec.log", self.environment, self.folder)
        rs.wait_alive(recorder, 2, f"{self.name}'s recorder", self.folder, "rec.log")
        if rs.SIM_PATHS_LINE not in rs.read(self.folder, "sim.log") + rs.read(self.folder, "rec.log"):
            raise Failed("not a sim-paths build: build without --no-build")

    def stop(self):
        self.pids.stop_all()

    def said(self, topic, since=0):
        """What the recorder has of `topic` from `since` on (its own clock), oldest first."""
        if not os.path.isfile(self.recording):
            return []
        try:
            messages = check.read(self.recording)
        except ValueError:  # the last line is still being written
            time.sleep(0.05)
            messages = check.read(self.recording)
        return sorted((m for m in messages if m.topic == topic and m.recv_us >= since), key=lambda m: m.recv_us)

    def wait(self, topic, fits, since, within=WITHIN_S):
        until = time.monotonic() + within
        while True:
            for message in self.said(topic, since):
                if fits(message.payload):
                    return message
            if time.monotonic() >= until:
                return None
            time.sleep(0.1)

    def ask(self, what, **args):
        """One act of the kind `lamps`, asked of pai-act as the mind asks a person's: its id and when it was asked."""
        self.asked += 1
        made = now_us()
        ask = f"{self.name}-{self.asked}-{made}"
        body = {"id": ask, "at_us": made, "cause": f"{ask}-line", "asked_by": f"{ask}-line", "from": "talk",
                "action": {"kind": "lamps", "what": what, "args": args}}
        done = self.call_as_mind("act/ask", "pai_msgs/ActAsk", json.dumps(body))
        print(f"  {self.name} asks {args.get('do')} {what!r}: {(done.stdout or done.stderr).strip()[:200]}")
        return ask, made

    def call_as_mind(self, service, stem, body):
        """One private call whose caller the sim's table names `pai-mind.service`, as the lamp's kernel would."""
        written = " ".join(shlex.quote(word) for word in (self.program("pai-sim"), "units", "started", self.bus))
        call = " ".join(shlex.quote(word) for word in (
            self.program("pai-bus"), "--root", self.bus, "call", service, stem, body, "--private", "on"))
        return subprocess.run(["sh", "-c", f"{written} $$ pai-mind && exec {call}"], env=self.environment,
                              capture_output=True, text=True, timeout=20)

    def publish_as(self, unit, topic, kind, body, type_name):
        """One message whose writer the sim's table names `unit`, as the lamp's kernel would. The reader looks its writer
        up as it reads, so the ended process isn't collected until then."""
        written = " ".join(shlex.quote(word) for word in (self.program("pai-sim"), "units", "started", self.bus))
        publish = " ".join(shlex.quote(word) for word in (
            self.program("pai-bus"), "--root", self.bus, "pub", topic, kind, json.dumps(body), "--type", type_name))
        writer = subprocess.Popen(["sh", "-c", f"{written} $$ {unit} && exec {publish}"], env=self.environment,
                                  stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        time.sleep(0.5)
        out, said = writer.communicate(timeout=20)
        return subprocess.CompletedProcess(writer.args, writer.returncode, out, said)

    def hear(self, text):
        subprocess.run([self.program("pai-sim"), "hear", text, self.folder], env=self.environment,
                       capture_output=True, text=True, timeout=20)


class Report:
    def __init__(self):
        self.failed = 0
        self.passed = 0

    def check(self, ok, name, detail=""):
        self.passed += bool(ok)
        self.failed += not ok
        print(f"{'PASS' if ok else 'FAIL'} {name}{': ' + detail if detail else ''}")
        return ok


def began(lamp, move, since):
    return [m for m in lamp.said("body/gesture", since)
            if m.payload.get("name") in (move, "drawn") and m.payload.get("state") == "began"]


def invitation(at, sender, since):
    return at.wait("lamps/invited", lambda p: p.get("from") == sender.name, since)


def plan(lamp, code, state, since, within=WITHIN_S):
    return lamp.wait("lamps/plan", lambda p: p.get("code") == code and p.get("state") == state, since, within)


def alive(a, b, report):
    for lamp in (a, b):
        since = now_us()
        lamp.hear("Hey Lamp, hello.")
        heard = lamp.wait("voice/line", lambda p: True, since) or lamp.wait("voice/heard", lambda p: True, since, 0)
        report.check(lamp.said("body/now"), f"{lamp.name} is up", "its body says where it is")
        print(f"  {lamp.name} heard the line: {bool(heard)}")


def tell(a, b, report):
    since = now_us()
    ask, made = a.ask("Shall we dance?", do="tell", to=b.name)
    heard = b.wait("lamps/heard", lambda p: p.get("from") == a.name, since)
    if report.check(heard, "the other lamp hears it", f"{b.name} lamps/heard"):
        report.check(heard.payload.get("text") == "Shall we dance?", "the words are the ones told",
                     repr(heard.payload.get("text")))
        report.check(heard.payload.get("mine") is True, "it knows it was meant")
        took = (heard.recv_us - made) / 1000
        report.check(took <= TOLD_MS, "told to heard", f"{took:.0f} ms (at most {TOLD_MS})")
    out = a.wait("robot/outcome", lambda p: p.get("ask") == ask, since)
    report.check(out and out.payload.get("outcome") == "did", "the teller learns it got there",
                 json.dumps(out.payload) if out else "no outcome")


def agreed(a, b, report, move="nod"):
    """`a` invites, `b` joins: the code both plans say, or None."""
    since = now_us()
    _, made = a.ask(move, do="invite", in_ms=IN_MS)
    invited = invitation(b, a, since)
    if not report.check(invited, "the other lamp is invited", f"{b.name} lamps/invited"):
        return None
    took = (invited.recv_us - made) / 1000
    report.check(took <= TOLD_MS, "told to heard: the invitation", f"{took:.0f} ms (at most {TOLD_MS})")
    report.check(invited.payload.get("can") is True, "it can do it", str(invited.payload.get("why_not")))
    code = invited.payload.get("code")
    b.ask(code, do="join")
    for lamp in (a, b):
        if not report.check(plan(lamp, code, "agreed", since), f"{lamp.name} has the plan", code):
            return None
    return code, since


def together(a, b, code, since, report, move="nod"):
    within = IN_MS / 1000 + WITHIN_S
    for lamp in (a, b):
        lamp.wait("body/gesture", lambda p: p.get("name") in (move, "drawn") and p.get("state") == "over", since, within)
    moves = [began(lamp, move, since) for lamp in (a, b)]
    for lamp, seen in zip((a, b), moves):
        report.check(len(seen) == 1, f"{lamp.name} does it once", f"{len(seen)} times")
    if all(moves):
        apart = abs(moves[0][0].recv_us - moves[1][0].recv_us) / 1000
        report.check(apart <= TOGETHER_MS, "they start together: the gap between the two first movements", f"{apart:.0f} ms (at most {TOGETHER_MS})")
    for lamp in (a, b):
        report.check(plan(lamp, code, "over", since), f"{lamp.name}'s plan ends over")
        # "drawn" names any act's move: the plan's own act is the one that ended done.
        ends = [m.payload.get("outcome") for m in lamp.said("robot/outcome", since) if m.payload.get("ask") == f"{code}-move"]
        report.check(ends == ["did"], f"{lamp.name}'s act of the plan ends done, once", str(ends))


def join(a, b, report):
    made = agreed(a, b, report)
    if made:
        together(a, b, *made, report)


def decline(a, b, report):
    since = now_us()
    ask, _ = a.ask("nod", do="invite", in_ms=IN_MS)
    invited = invitation(b, a, since)
    if not report.check(invited, "the other lamp is invited"):
        return
    b.ask(invited.payload.get("code"), do="decline", why="busy")
    out = a.wait("robot/outcome", lambda p: p.get("ask") == ask, since, IN_MS / 1000 + WITHIN_S)
    report.check(out and out.payload.get("outcome") != "did", "the inviter learns nobody joined",
                 json.dumps(out.payload) if out else "no outcome")
    time.sleep(IN_MS / 1000)
    for lamp in (a, b):
        report.check(not began(lamp, "nod", since), f"{lamp.name} doesn't move")


def stopped(a, b, report, who, during):
    """A person says "Hey Lamp, stop." to the lamp `who` picks, before the agreed start or while both move."""
    made = agreed(a, b, report)
    if not made:
        return
    code, since = made
    told = who(a, b)
    if during:
        for lamp in (a, b):
            report.check(lamp.wait("body/gesture", lambda p: p.get("name") in ("nod", "drawn") and p.get("state") == "began",
                                   since, IN_MS / 1000 + WITHIN_S), f"{lamp.name} begins")
    said = now_us()
    told.hear("Hey Lamp, stop.")
    for lamp in (a, b):
        report.check(plan(lamp, code, "off", since), f"{lamp.name}'s plan is off", f"stop said to {told.name}")
    time.sleep(IN_MS / 1000 + 2)
    for lamp in (a, b):
        if during:
            ends = [m.payload.get("state") for m in lamp.said("body/gesture", since)
                    if m.payload.get("name") in ("nod", "drawn") and m.payload.get("state") != "began"]
            report.check("over" not in ends, f"{lamp.name}'s move is cut", f"{ends} after the stop at {(said - since) // 1000} ms")
        else:
            report.check(not began(lamp, "nod", since), f"{lamp.name} doesn't move after the stop")


def stop(a, b, report):
    stopped(a, b, report, lambda a, b: b, False)


def stop_inviter(a, b, report):
    stopped(a, b, report, lambda a, b: a, False)


def stop_during(a, b, report):
    stopped(a, b, report, lambda a, b: b, True)


def stop_during_inviter(a, b, report):
    stopped(a, b, report, lambda a, b: a, True)


def stop_ask(a, b, report):
    """A person's stop that isn't said aloud (a tap, an app): asked of pai-gate on `gate/ask_stop`."""
    made = agreed(a, b, report)
    if not made:
        return
    code, since = made
    body = json.dumps({"line": f"stop-{now_us()}", "said_us": now_us()})
    done = b.call_as_mind("gate/ask_stop", "pai_msgs/GateAskStop", body)
    report.check('"said":true' in done.stdout, "pai-gate says the stop", (done.stdout or done.stderr).strip()[:200])
    report.check(b.wait("act/request: stop", lambda p: p.get("by") == "said", since, 3), "the gate says it on act/request: stop")
    for lamp in (a, b):
        report.check(plan(lamp, code, "off", since), f"{lamp.name}'s plan is off")
    time.sleep(IN_MS / 1000 + 2)
    for lamp in (a, b):
        report.check(not began(lamp, "nod", since), f"{lamp.name} doesn't move after the stop")


def held(a, b, report):
    """A lamp a person stopped, and nobody has spoken to since, is told it can't, and the inviter why. Spoken to, it
    can."""
    since = now_us()
    body = json.dumps({"line": f"stop-{now_us()}", "said_us": now_us()})
    b.call_as_mind("gate/ask_stop", "pai_msgs/GateAskStop", body)
    report.check(b.wait("gate/hold", lambda p: "all" in p.get("scopes", []), since), f"{b.name} is held")
    # Past the hold's least time: it stands because nobody spoke to the lamp.
    time.sleep(4)
    ask, _ = a.ask("nod", do="invite", in_ms=IN_MS)
    invited = invitation(b, a, since)
    if not report.check(invited, "the held lamp is invited"):
        return
    report.check(invited.payload.get("can") is False and invited.payload.get("why_not") == "held",
                 "it is told it can't", json.dumps(invited.payload))
    b.ask(invited.payload.get("code"), do="decline")
    sent = a.wait("lamps/sent", lambda p: any(no.get("why") == "held" for no in p.get("declined", [])), since,
                  IN_MS / 1000 + WITHIN_S)
    report.check(sent, "the inviter learns why", json.dumps(sent.payload) if sent else "no lamps/sent said held")
    time.sleep(IN_MS / 1000)
    b.hear("Hey Lamp, hello.")
    report.check(b.wait("gate/hold", lambda p: not p.get("scopes"), now_us()), f"{b.name} is held no more")
    agreed(a, b, report)


def both(a, b, report):
    since = now_us()
    a.ask("nod", do="invite", in_ms=IN_MS)
    b.ask("nod", do="invite", in_ms=IN_MS)
    # The lamp with the lower code tells nothing of the other's: one of the two may hear nothing.
    time.sleep(1)
    heard = [(m.payload.get("code"), sender, at) for at, sender in ((a, b), (b, a))
             for m in at.said("lamps/invited", since) if m.payload.get("from") == sender.name]
    if not report.check(heard, "an invitation is heard"):
        return
    code, keeper, joiner = min(heard, key=lambda one: one[0])
    print(f"  {keeper.name}'s stays, {joiner.name} joins it")
    joiner.ask(code, do="join")
    for lamp in (a, b):
        report.check(plan(lamp, code, "agreed", since), f"{lamp.name} has the lower code's plan", code)
    together(a, b, code, since, report)
    for lamp in (a, b):
        report.check(not [m for m in lamp.said("lamps/plan", since)
                          if m.payload.get("code") != code and m.payload.get("state") == "agreed"],
                     f"{lamp.name} never agrees the other one")


def part_pids(lamp, program):
    """The pids of this lamp's own `program`: that binary, with this lamp's HOME in its environment."""
    found = []
    mine = f"HOME={lamp.environment['HOME']}".encode()
    for pid in filter(str.isdigit, os.listdir("/proc")):
        try:
            if os.readlink(f"/proc/{pid}/exe") != os.path.realpath(lamp.program(program)):
                continue
            with open(f"/proc/{pid}/environ", "rb") as environ:
                if mine in environ.read().split(b"\0"):
                    found.append(int(pid))
        except OSError:
            continue
    return found


def act_gone(a, b, report):
    """pai-act stops on both lamps after a plan is agreed: no end is ever heard, and both plans are closed 30 s after
    the start (docs/lamps.md, "A lost end")."""
    made = agreed(a, b, report)
    if not made:
        return
    code, since = made
    start = plan(a, code, "agreed", since).payload.get("start_us")
    for lamp in (a, b):
        pids = part_pids(lamp, "pai-act")
        if not report.check(len(pids) == 1, f"{lamp.name}'s pai-act is found", str(pids)):
            return
        os.kill(pids[0], signal.SIGKILL)
    for lamp in (a, b):
        off = plan(lamp, code, "off", since, max(0.0, (start - now_us()) / 1e6) + 40)
        if report.check(off, f"{lamp.name}'s plan is closed"):
            after = (off.recv_us - start) / 1e6
            report.check(off.payload.get("why") == "no_outcome" and 29 <= after <= 33,
                         f"{lamp.name} is free 30 s after the start", f"{off.payload.get('why')} at {after:.1f} s")
        report.check(not part_pids(lamp, "pai-act"), f"{lamp.name}'s pai-act stayed stopped")


def light(a, b, report, what="warm"):
    """A light alone, no move: for a lamp whose arm can't move. Both light at the start, and neither moves."""
    since = now_us()
    a.ask("light", do="invite", in_ms=IN_MS, light={"what": what})
    invited = invitation(b, a, since)
    if not report.check(invited, "the other lamp is invited"):
        return
    code = invited.payload.get("code")
    b.ask(code, do="join")
    for lamp in (a, b):
        report.check(plan(lamp, code, "agreed", since), f"{lamp.name} has the plan", code)
    lit = [lamp.wait("light/request", lambda p: True, since, IN_MS / 1000 + WITHIN_S) for lamp in (a, b)]
    for lamp, seen in zip((a, b), lit):
        report.check(seen, f"{lamp.name} asks its light", json.dumps(seen.payload)[:160] if seen else "nothing")
    if all(lit):
        apart = abs(lit[0].recv_us - lit[1].recv_us) / 1000
        report.check(apart <= TOGETHER_MS, "the two lights are asked together", f"{apart:.0f} ms (at most {TOGETHER_MS})")
    for lamp in (a, b):
        # A light is held longer than a move takes.
        report.check(plan(lamp, code, "over", since, IN_MS / 1000 + 20), f"{lamp.name}'s plan ends over")
        report.check(not [m for m in lamp.said("body/gesture", since) if m.payload.get("state") == "began"],
                     f"{lamp.name} doesn't move")


def light_blue(a, b, report):
    light(a, b, report, "blue")


#: A dance, long enough to be cut in the middle.
DANCE = "music_groove"


def joins_of_itself(lamp, code):
    """The invited lamp joins with no person asking: its own act, from the thinking."""
    made = now_us()
    ask = f"{lamp.name}-own-{made}"
    body = {"id": ask, "at_us": made, "cause": f"{ask}-step", "from": "thought",
            "action": {"kind": "lamps", "what": code, "args": {"do": "join"}}}
    done = lamp.publish_as("pai-thought", "act/request", "event", body, "pai_msgs/ActRequest")
    print(f"  {lamp.name}'s thinking joins {code}: {(done.stdout or done.stderr).strip()[:120]}")


def dances(a, b, report):
    """An agreed dance under way on both lamps: its code and when it was asked, or None."""
    since = now_us()
    a.ask(DANCE, do="invite", in_ms=IN_MS)
    invited = invitation(b, a, since)
    if not report.check(invited, "the other lamp is invited"):
        return None
    code = invited.payload.get("code")
    joins_of_itself(b, code)
    for lamp in (a, b):
        if not report.check(lamp.wait("body/gesture", lambda p: p.get("name") in (DANCE, "drawn") and p.get("state") == "began",
                                      since, IN_MS / 1000 + WITHIN_S), f"{lamp.name} begins the dance"):
            return None
    time.sleep(2)
    return code, since


def cut(a, b, report, who, what, how):
    """`how` happens to the lamp `who` picks while both dance: its dance ends short."""
    made = dances(a, b, report)
    if not made:
        return
    code, since = made
    told = who(a, b)
    at = now_us()
    how(told)
    end = told.wait("body/gesture", lambda p: p.get("name") in (DANCE, "drawn") and p.get("state") != "began", since, 16)
    ok = bool(end) and end.payload.get("state") != "over"
    report.check(ok, f"{told.name}'s dance is cut by {what}",
                 f"{end.payload.get('state')} {(end.recv_us - at) / 1000:.0f} ms after" if end else "no end heard")
    other = b if told is a else a
    theirs = other.wait("body/gesture", lambda p: p.get("name") in (DANCE, "drawn") and p.get("state") != "began", since, 16)
    print(f"  the other lamp, {other.name}: {theirs.payload.get('state') if theirs else 'no end heard'}")


def called(a, b, report, who):
    """Both dance with a light, and one is called by its name: it leaves the dance for who called, and the other learns
    it and ends too, softly, each with its own light back."""
    since = now_us()
    a.ask(DANCE, do="invite", in_ms=IN_MS, light={"what": "blue"})
    invited = invitation(b, a, since)
    if not report.check(invited, "the other lamp is invited"):
        return
    code = invited.payload.get("code")
    joins_of_itself(b, code)
    ours = lambda p: p.get("name") in (DANCE, "drawn")
    for lamp in (a, b):
        begun = lamp.wait("body/gesture", lambda p: ours(p) and p.get("state") == "began", since, IN_MS / 1000 + WITHIN_S)
        blue = lamp.wait("light/drawn", lambda p: p.get("colour") == "blue", since, 3)
        if not (report.check(begun, f"{lamp.name} begins the dance") and report.check(blue, f"{lamp.name}'s light shows")):
            return
    time.sleep(2)
    told = who(a, b)
    at = now_us()
    told.hear("Hey Lamp.")
    after = lambda message: f"{(message.recv_us - at) / 1000:.0f} ms after the call"
    for lamp in (told, b if told is a else a):
        whose = f"{lamp.name}, " + ("called" if lamp is told else "the other")
        end = lamp.wait("body/gesture", lambda p: ours(p) and p.get("state") != "began", at, 16)
        report.check(end and end.payload.get("state") != "over", f"{whose}: its dance ends short",
                     f"{json.dumps(end.payload)} {after(end)}" if end else "no end heard")
        off = plan(lamp, code, "off", at)
        report.check(off, f"{whose}: its plan is off", f"{off.payload.get('why')} {after(off)}" if off else "no")
        back = lamp.wait("light/drawn", lambda p: p.get("colour") != "blue", at, 9)
        report.check(back, f"{whose}: its light comes back", after(back) if back else "still blue after 9 s")
        ends = [(m.payload.get("outcome"), m.payload.get("why")) for m in lamp.said("robot/outcome", since)
                if m.payload.get("ask") == f"{code}-move"]
        report.check(len(ends) == 1 and ends[0][0] != "did", f"{whose}: one end of its act", str(ends))
    look = [m.payload for m in told.said("body/gesture", at) if m.payload.get("state") == "began" and not ours(m.payload)]
    report.check(look, f"{told.name} looks to who called", json.dumps(look[:2]))


def judged(lamp, line, ended_us):
    """What `pai-mind` says of a line for good: here only who and when it ended."""
    verdict = {"line": line, "called": {"open": True, "why": "name"}, "waited_ms": 7, "at_us": now_us(),
               "kind": "start", "settled": True, "ended_us": ended_us}
    done = lamp.publish_as("pai-mind", "call/verdict", "latest", verdict, "pai_msgs/CallVerdict")
    print(f"  {lamp.name} judged {line}: {(done.stdout or done.stderr).strip()[:120]}")


def person_asks(lamp):
    made = now_us()
    ask = f"{lamp.name}-person-{made}"
    # The line that asked for the dance, if a person here did, ended before this one.
    for dance in lamp.said("act/now"):
        asked_by = (dance.payload.get("head", {}).get("now") or {}).get("asked_by")
        if asked_by:
            judged(lamp, asked_by, made - 8_000_000)
            break
    judged(lamp, f"{ask}-line", made)
    time.sleep(0.3)
    body = {"id": ask, "at_us": made, "cause": f"{ask}-line", "asked_by": f"{ask}-line", "from": "talk",
            "action": {"kind": "body", "what": "nod", "args": {}}}
    done = lamp.call_as_mind("act/ask", "pai_msgs/ActAsk", json.dumps(body))
    print(f"  a person asks {lamp.name} to nod: {(done.stdout or done.stderr).strip()[:160]}")


def off_light(a, b, report, who):
    """A plan called off while its light shows: the light goes back at once, on both lamps."""
    since = now_us()
    a.ask("light", do="invite", in_ms=IN_MS, light={"what": "blue"})
    invited = invitation(b, a, since)
    if not report.check(invited, "the other lamp is invited"):
        return
    code = invited.payload.get("code")
    b.ask(code, do="join")
    for lamp in (a, b):
        if not report.check(lamp.wait("light/drawn", lambda p: p.get("colour") == "blue", since, IN_MS / 1000 + WITHIN_S),
                            f"{lamp.name}'s light shows"):
            return
    time.sleep(2)
    told = who(a, b)
    at = now_us()
    told.ask(code, do="stop")
    for lamp in (a, b):
        report.check(plan(lamp, code, "off", since), f"{lamp.name}'s plan is off")
        back = lamp.wait("light/drawn", lambda p: p.get("colour") != "blue", at, 9)
        took = (back.recv_us - at) / 1000 if back else None
        report.check(back and took <= 1000, f"{lamp.name}'s light goes back at once",
                     f"{back.payload.get('colour')} after {took:.0f} ms" if back else "still blue after 9 s")


INVITED, INVITER = (lambda a, b: b), (lambda a, b: a)
CUTS = {
    "cut-stop": ("a spoken stop", lambda lamp: lamp.hear("Hey Lamp, stop.")),
    "cut-name": ("a call by name", lambda lamp: lamp.hear("Hey Lamp.")),
    "cut-ask": ("a person's ask", person_asks),
}


SCENES = {"alive": alive, "tell": tell, "join": join, "decline": decline, "held": held, "stop": stop, "stop-inviter": stop_inviter, "stop-during": stop_during,
          "stop-during-inviter": stop_during_inviter, "stop-ask": stop_ask, "both": both, "light": light,
          "light-blue": light_blue, "act-gone": act_gone}


for name, (what, how) in CUTS.items():
    for suffix, who in (("", INVITED), ("-inviter", INVITER)):
        SCENES[name + suffix] = lambda a, b, report, who=who, what=what, how=how: cut(a, b, report, who, what, how)
for suffix, who in (("", INVITED), ("-inviter", INVITER)):
    SCENES["called" + suffix] = lambda a, b, report, who=who: called(a, b, report, who)
    SCENES["off-light" + suffix] = lambda a, b, report, who=who: off_light(a, b, report, who)


def play(scene, root, release, keep):
    folder = rs.make_folder(root, "lamps-" + scene)
    ports = free_udp_ports(2)
    lamps = []
    for index, name in enumerate(("lamp-a", "lamp-b")):
        each = os.path.join(folder, name[-1])
        os.makedirs(each, mode=0o700)
        lamps.append(Lamp(name, each, release, ports[index], ports[1 - index]))
    report = Report()
    print(f"{scene}: folder {folder}")
    try:
        for lamp in lamps:
            lamp.start()
        time.sleep(6)  # each lamp's parts say they're up, and its body stands
        SCENES[scene](*lamps, report)
    finally:
        for lamp in lamps:
            lamp.stop()
    print(f"{scene}: {report.passed} PASS, {report.failed} FAIL")
    return report.failed


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("scene", choices=sorted(SCENES) + ["all"])
    parser.add_argument("--root", default="~/.lampsim", help="where each run's folder is made (private, short)")
    parser.add_argument("--bin", help="the built programs (default: the workspace's target/release)")
    parser.add_argument("--no-build", action="store_true")
    parser.add_argument("--keep", action="store_true", help="keep the run's folder")
    arguments = parser.parse_args(argv)
    release = os.path.abspath(arguments.bin or os.path.join(os.environ.get("CARGO_TARGET_DIR") or
                                                           os.path.join(rs.OS, "target"), "release"))
    try:
        if not arguments.no_build:
            rs.PACKAGES = PACKAGES
            rs.build(release)
        failed = 0
        for scene in (list(SCENES) if arguments.scene == "all" else [arguments.scene]):
            failed += play(scene, os.path.abspath(os.path.expanduser(arguments.root)), release, arguments.keep)
    except (Failed, rs.Failed, subprocess.TimeoutExpired) as error:
        print(f"run-lamps: {error}")
        return 2
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
