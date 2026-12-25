#!/usr/bin/env python3
"""Plays the bus's four short situations on the virtual lamp and keeps every send and every receive: play.py BIN FOLDER [--play N]

A quiet lamp, a lamp that talks, a lamp that dances, and each of its programs started anew, one after another. The programs are the lamp's own,
unchanged: the kernel is asked what each of them sent and took (`strace`, so Linux alone), and count.py reads that. BIN holds the virtual
lamp's programs (a `sim-paths` build), FOLDER is made for this play and must be short, as a scene's (run-scene.py).

It writes in FOLDER: `trace/` (one file for each thread), `sockets.tsv` (every reader's socket on each topic, and when it was seen),
`marks.jsonl` (when each situation began, and each start anew), `rec.jsonl` (a listener of its own, `pai-bus record-all`)."""

import argparse
import datetime
import http.server
import json
import os
import random
import signal
import subprocess
import sys
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
SCENES = os.path.join(os.path.dirname(os.path.dirname(HERE)), "crates", "sim", "scenes")
# No more than the count needs: each call asked about waits for `strace`, which is one process, and what that is late with, all are.
CALLS = "trace=write,sendto,sendmsg,recvfrom,recvmsg,bind,linkat,unlinkat,execve,clone,clone3,fork,vfork"
# The programs started anew, in turn: writers and readers of the page's rows. pai-control and pai-bridge are the kit's doors, whose end is
# the virtual lamp's end.
ANEW = ("pai-world", "pai-posture", "pai-act", "pai-mind", "pai-thought", "pai-schedule", "pai-memory", "pai-gate", "pai-light",
        "pai-attention", "pai-body", "pai-expression", "pai-skills", "pai-actions", "pai-search", "hear-lines")
WORDS = ("regatta", "violin", "canoe", "marathon", "lasagna", "passport", "telescope", "harbour", "lantern", "orchard", "accordion", "castle",
         "bicycle", "umbrella", "trumpet", "compass", "blanket", "kettle", "ladder", "mirror", "pillow", "ribbon", "saddle", "teapot",
         "wallet", "whistle", "basket", "candle", "feather", "hammer")
PERSON = "p-00000000000000aa"
SEA = ("The sea covers most of the world. It is salty, and it is deep, and most of it nobody has ever seen. The tides follow the moon, twice "
       "a day, and the waves follow the wind. ")


def clock(seconds):
    tenths = round(seconds * 10)
    return f"{tenths // 600}:{tenths % 600 // 10:02d}.{tenths % 10}"


class Script:
    """The talk's scripted model: what it answers and asks for, by words of the line."""

    def __init__(self):
        self.turns, self.number = [], 0

    def line(self, says, answer="", calls=()):
        """A line with a word of its own at its end, so that this turn answers it and no other."""
        self.number += 1
        own = f"number {self.number}."
        self.turns.append({"when": own, "first_ms": 300, "every_ms": 20, "say": answer or "Okay.", **({"calls": list(calls)} if calls else {})})
        return f"say {says} {own}"

    def write(self, path):
        turns = [{"when": "Heard of the lamp's words", "again": True, "first_ms": 200, "say": "yes"}, *self.turns,
                 {"again": True, "first_ms": 200, "say": "Okay."}]
        with open(path, "w") as out:
            json.dump({"model": "lamp-mind", "turns": turns}, out, indent=1)


def situation(events, script, draw, words, begin, name, taken):
    """The same things happen in each situation, so that the rows can be told apart by it. Returns when it is over. `taken`: what memory
    is asked to forget while the lamp talks or dances, and when: that changes the week's page and the person's in the middle of it."""
    now = begin
    call = lambda what, answer="", calls=(): script.line(f"Hey Lamp, {what},", answer, calls)
    long = SEA * 2
    # The mind asks for its tools just before an answer is spoken, never within it. What is asked for in the middle of a talk or a dance the
    # thinking asks for (`scenes`).
    dance = "[dance_529] Here I go."
    over = {"talk": SEA, "dance": f"{dance} {SEA}"}.get(name, "")

    def again(at):
        """The act that this situation is, asked for once more: what is asked after it ends it."""
        if name != "dance":
            return at
        events.append((at, call("do the 529 dance", dance)))
        return at + 4.5

    for turn in range(4):
        if name in ("talk", "dance") and words:
            # In the middle of its answer, or of the dance. Whether it was, the count sees by the voice's own word and by `act/progress`.
            taken.append((now + (10.2 if name == "talk" else 5.0), words.pop()))
        if name == "talk":
            events.append((now, call("tell me about the sea", long)))
            now += 3.0
        now = again(now)
        # Heard, and not for the lamp; asked; a timer; a look-up; something forgotten; a skill.
        events.append((now, script.line("I think it rains later,")))
        now += 3.0
        text = draw.choice(("eggs", "tea", "bread", "soup", "rice"))
        events.append((now, call(f"a timer for the {text}", over, [{"name": "set_timer", "arguments": {"text": f"{text} {script.number}",
                                                                                                              "seconds": 15}}])))
        now = again(now + 3.5)
        gone = [words.pop() for _ in range(1 if name in ("talk", "dance") else 2) if words]
        events.append((now, call("look up the tide", over, [{"name": "web_search", "arguments": {"query": f"tide {script.number}"}}])))
        now = again(now + 3.5)
        if gone:
            events.append((now, call("forget these", over, [{"name": "forget", "arguments": {"words": [word]}} for word in gone])))
            now = again(now + 3.5)
        events.append((now, call("be a cat waking up", over, [{"name": "start_skill", "arguments": {"skill": "act-it-out", "task": "be a cat waking up"}}])))
        now = again(now + 3.5)
        events.append((now, f"laugh {clock(now + 1.2)}"))
        now += 1.6
        events.append((now, "knock"))
        now += 0.8
        events.append((now, "stop sound stop"))
        now += 3.6
    return now


def scenes(folder, seed):
    """Two scenes, so that the second's senses are a new writer: quiet, talk and dance; and then the starts anew."""
    draw = random.Random(f"bus-{seed}")
    script, words = Script(), draw.sample(WORDS, len(WORDS))
    spans, taken = [], []
    for number, names in enumerate((("quiet", "talk", "dance"), ("anew", "anew", "anew"))):
        events, now = [(2.0, "arrive"), (3.0, f"known {PERSON}"), (4.0, "sit"), (5.0, "camera open")], 8.0
        for name in names:
            begun = now
            now = situation(events, script, draw, words, now, name, taken) + 2.0
            spans.append({"scene": number, "name": name, "from_s": begun, "to_s": now, "taken": [one for one in taken if begun <= one[0] < now]})
            taken.clear()
        events.append((now + 4, "end"))
        events.sort(key=lambda event: event[0])
        with open(os.path.join(folder, f"{number}.scene"), "w") as out:
            out.write("".join(f"{clock(when)} {what}\n" for when, what in events))
    script.write(os.path.join(folder, "mind.json"))
    # Its thinking goes on whatever the lamp does: it keeps a note now and then, so that today's page and the person's change, looks something
    # up, and starts a skill by itself.
    note = ("seeing: nothing\nlistening: nothing\nthe people: him\nthe mood: calm\nawareness: nothing new\nthought: {0}\nhabits: nothing\n"
            "action selection: a note\nlearning: nothing\nactions:\n- note: today: {0}\n- body: nod")
    rest = ("seeing: nothing\nlistening: nothing\nthe people: nothing\nthe mood: calm\nawareness: nothing new\nthought: nothing\n"
            "habits: nothing\naction selection: nothing\nlearning: nothing\nactions: nothing")
    turns = []
    for at in range(60):
        turns.append({"first_ms": 900, "every_ms": 5, "say": note.format(f"the {draw.choice(WORDS)} came up, {at}")})
        search = rest.replace("actions: nothing", f"actions:\n- search: tide {at}")
        skill = rest.replace("actions: nothing", 'actions:\n- task: be a cat waking up {"skill": "act-it-out"}')
        turns += [{"first_ms": 900, "every_ms": 5, "say": say} for say in (rest, search, skill if at % 3 == 1 else rest)]
    with open(os.path.join(folder, "thought.json"), "w") as out:
        json.dump({"model": "lamp-stream", "turns": turns + [{"again": True, "first_ms": 900, "every_ms": 5, "say": rest}]}, out)
    return spans


def pages(folder):
    """A week of days and a person in memory's folder, each of WORDS on one of them, so that a forget changes the week's and theirs."""
    root = os.path.join(folder, "memory", "Pages")
    for path in (os.path.join(folder, "memory"), root, os.path.join(root, "days"), os.path.join(root, "people")):
        os.makedirs(path, mode=0o700, exist_ok=True)
    files = {}
    for number, word in enumerate(WORDS):
        day = (datetime.date.today() - datetime.timedelta(days=1 + number % 6)).isoformat()
        files.setdefault(os.path.join(root, "days", f"{day}.md"), [f"# {day}", ""]).append(f"- 1{number % 9}:30 we spoke of the {word}")
        files.setdefault(os.path.join(root, "people", f"{PERSON}.md"), []).append(f"- likes the {word}")
    for path, lines in files.items():
        with os.fdopen(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w") as out:
            out.write("\n".join(lines) + "\n")


class Found(http.server.BaseHTTPRequestHandler):
    """In pai-cloud's place: every search finds one page."""

    def do_GET(self):
        body = json.dumps({"results": [{"title": "Tides", "url": "https://example.org/tides", "content": "High at six."}]}).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


def processes():
    """Each process of this user now: pid, parent, its arguments."""
    found = {}
    for name in os.listdir("/proc"):
        if name.isdigit():
            try:
                with open(f"/proc/{name}/cmdline", "rb") as handle:
                    words = handle.read().split(b"\0")[:-1]
                with open(f"/proc/{name}/stat") as handle:
                    parent = int(handle.read().rsplit(")", 1)[1].split()[1])
            except (OSError, ValueError, IndexError):
                continue
            if words:
                found[int(name)] = (parent, [os.fsdecode(word) for word in words])
    return found


def below(found, root):
    ours, grew = {root}, True
    while grew:
        grew = False
        for pid, (parent, _) in found.items():
            if parent in ours and pid not in ours:
                ours.add(pid)
                grew = True
    return ours


class Lamp:
    def __init__(self, arguments):
        self.bin, self.folder = os.path.abspath(arguments.bin), os.path.abspath(arguments.folder)
        self.bus = os.path.join(self.folder, "bus")
        self.environment = dict(os.environ, PATH=os.path.abspath(arguments.bin) + os.pathsep + os.environ.get("PATH", ""), PAI_SIM_SPEAKER="silent")
        self.environment.pop("XDG_RUNTIME_DIR", None)
        self.held, self.started, self.over = [], [], threading.Event()
        self.marks = open(os.path.join(self.folder, "marks.jsonl"), "w", buffering=1)

    def mark(self, **what):
        self.marks.write(json.dumps({"at": time.time(), **what}) + "\n")
        print("play:", json.dumps(what), flush=True)

    def program(self, name):
        return os.path.join(self.bin, name)

    def start(self, words, log, part=None, environment=None):
        """Starts a program. A `part` is on the virtual lamp's table before its first word, as a unit's cgroup is there before its program."""
        out = open(os.path.join(self.folder, log), "a")
        process = subprocess.Popen(["/bin/sh", "-c", 'read -r _; exec "$@" </dev/null', "started", *words], stdin=subprocess.PIPE, stdout=out,
                                   stderr=out, env=environment or self.environment, start_new_session=True)
        if part:
            subprocess.run([self.program("pai-sim"), "units", "started", self.bus, str(process.pid), part], env=self.environment, check=True)
        process.stdin.write(b"\n")
        process.stdin.close()
        self.started.append(process)
        return process

    def anew(self, name):
        """Ends a program as systemd does (TERM) and starts the same one again at once. The shell that watches it for pai-sim sleeps meanwhile
        and after, or the virtual lamp would take its end for its own."""
        found = processes()
        ours = below(found, os.getpid())
        for pid, (parent, words) in found.items():
            its = os.path.basename(words[0]) == name or (name == "hear-lines" and os.path.basename(words[0]) == "pai-sim" and name in words)
            if pid not in ours or not its:
                continue
            with open(f"/proc/{pid}/environ", "rb") as handle:
                pairs = [os.fsdecode(pair).split("=", 1) for pair in handle.read().split(b"\0") if b"=" in pair]
            watcher = found.get(parent, (0, []))[1]
            if name != "pai-body" and "lamp-part" in watcher:
                os.kill(parent, signal.SIGSTOP)
                self.held.append(parent)
            os.kill(pid, signal.SIGTERM)
            ended = time.monotonic()
            while time.monotonic() < ended + 10 and self.alive(pid):
                time.sleep(0.01)
            if self.alive(pid):
                os.kill(pid, signal.SIGKILL)
            # The virtual lamp starts its body again itself.
            if name == "pai-body":
                self.mark(anew=name, was=pid, took_s=round(time.monotonic() - ended, 3))
                return True
            process = self.start(words, f"anew-{name}.log", None if name == "hear-lines" else name, dict(pairs))
            self.mark(anew=name, was=pid, now=process.pid, took_s=round(time.monotonic() - ended, 3))
            return True
        self.mark(anew=name, missing=True)
        return False

    @staticmethod
    def alive(pid):
        try:
            with open(f"/proc/{pid}/stat") as handle:
                return handle.read().rsplit(")", 1)[1].split()[0] != "Z"
        except OSError:
            return False

    def sockets(self):
        """Every reader's socket on each topic, as it is first seen and once it is gone, ten times a second."""
        known = {}
        with open(os.path.join(self.folder, "sockets.tsv"), "w", buffering=1) as out:
            while not self.over.wait(0.1):
                now, there = time.time(), set()
                for path, folders, files in os.walk(self.bus):
                    if os.path.basename(path) in ("subs", "pubs"):
                        folders.clear()
                    if os.path.basename(path) == "subs":
                        topic = os.path.relpath(os.path.dirname(path), self.bus)
                        there |= {(topic, name) for name in files if name.endswith(".sock")}
                for item in there - set(known):
                    known[item] = now
                    out.write(f"{now:.3f}\tthere\t{item[0]}\t{item[1]}\n")
                for item in set(known) - there:
                    del known[item]
                    out.write(f"{now:.3f}\tgone\t{item[0]}\t{item[1]}\n")

    def sight(self):
        """The camera asked for, as the kit's bridge asks for it: the stand-in eyes then say the kit's test card on `camera/image`. (The bridge
        itself doesn't ask in a scene, nor do the eyes take the voice's word: it says on the scene's clock that the slide is open, and both tell
        its age by the machine's.)"""
        while not self.over.wait(0.2):
            with open(os.path.join(self.folder, "camera.wanted"), "w"):
                pass

    def forget(self, word):
        """One thing forgotten with no line said to the lamp, which would end the talk or the dance: asked of memory in pai-mind's place, the
        only one that may, on the machine's clock, as memory's services are."""
        self.start([self.program("pai-bus"), "--root", self.bus, "call", "--private", "on", "memory/forget", "pai_msgs/Forget", json.dumps({"op": "forget_about", "about": [[word]]})],
                   "forget.log", "pai-mind")
        self.mark(forget=word)

    def hands(self):
        """What the scene has no word for: a tap on the head, and the air's reading, a new one each time."""
        number = 0
        while not self.over.wait(0.9):
            number += 1
            for name, text in (("air", f"pm2_5={10 + number % 30} co2_ppm={600 + number % 300} temperature=24 humidity=50"),
                               *([("touch", "tap")] if number % 3 == 0 else [])):
                partial = os.path.join(self.folder, f".{name}.new")
                with open(partial, "w") as out:
                    out.write(text)
                os.rename(partial, os.path.join(self.folder, name))

    def play(self, number):
        with open(os.path.join(self.folder, f"scene-{number}.log"), "w") as log:
            return subprocess.Popen([self.program("pai-sim"), "scene", os.path.join(self.folder, f"{number}.scene"), self.folder, "--speed", "1"],
                                    env=self.environment, stdout=log, stderr=log)

    def close(self):
        self.over.set()
        for pid in self.held:
            try:
                os.kill(pid, signal.SIGCONT)
            except ProcessLookupError:
                pass
        for process in reversed(self.started):
            if process.poll() is None:
                process.terminate()
        for process in self.started:
            try:
                process.wait(15)
            except subprocess.TimeoutExpired:
                process.kill()


def run(arguments):
    lamp = Lamp(arguments)
    folder = lamp.folder
    spans = scenes(folder, arguments.play)
    pages(folder)
    subprocess.run([lamp.program("pai-sim"), "scene-clock", folder], env=lamp.environment, check=True)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 7741), Found)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        sim = lamp.start([lamp.program("pai-sim"), "run", folder, "--kit=18765", "--full", "--brain", "--tasks", "--tasks-for", "8", "--mind-script",
                          os.path.join(folder, "mind.json"), "--thought-script", os.path.join(folder, "thought.json"), "--listen", "127.0.0.1:17731"],
                         "sim.log")
        until = time.monotonic() + 40
        while " up on " not in open(os.path.join(folder, "sim.log")).read():
            if sim.poll() is not None or time.monotonic() > until:
                sys.exit("play: the lamp did not come up: " + open(os.path.join(folder, "sim.log")).read()[-600:])
            time.sleep(0.2)
        if os.path.isfile(lamp.program("pai-search")):
            secret = os.path.join(folder, "credentials")
            os.mkdir(secret, 0o700)
            with open(os.path.join(secret, "search-token"), "w") as out:
                out.write("made-up\n")
            lamp.start([lamp.program("pai-search"), "--bus-root", lamp.bus], "search.log", "pai-search", dict(lamp.environment, CREDENTIALS_DIRECTORY=secret))
        lamp.start([lamp.program("pai-bus"), "--root", lamp.bus, "--clock-file", os.path.join(folder, "scene-clock"), "--boot-id", "pai-sim-scene", "record-all",
                    "--max-mb", "900", os.path.join(folder, "rec.jsonl")], "rec.log")
        lamp.start([sys.executable, "-B", os.path.join(HERE, "kit.py"), "18765"], "kit.log")
        for work in (lamp.sockets, lamp.hands, lamp.sight):
            threading.Thread(target=work, daemon=True).start()
        time.sleep(8)
        for number in (0, 1):
            its = [span for span in spans if span["scene"] == number]
            began = time.time()
            player = lamp.play(number)
            lamp.mark(scene=number, began=began)
            for span in its:
                lamp.mark(situation=span["name"], **{"from": began + span["from_s"], "to": began + span["to_s"]})
                for at, word in span["taken"]:
                    threading.Timer(max(0.0, began + at - time.time()), lamp.forget, (word,)).start()
            if number == 1:
                # Each program once, at even steps over the scene.
                step = (its[-1]["to_s"] - its[0]["from_s"]) / (len(ANEW) + 1)
                for place, name in enumerate(ANEW):
                    time.sleep(max(0.0, began + its[0]["from_s"] + step * place - time.time()))
                    lamp.anew(name)
            if player.wait(900) != 0:
                sys.exit("play: the scene did not play: " + open(os.path.join(folder, f"scene-{number}.log")).read()[-400:])
        time.sleep(3)
        if sim.poll() is not None:
            sys.exit("play: the lamp ended: " + open(os.path.join(folder, "sim.log")).read()[-600:])
        lamp.mark(over=True)
    finally:
        lamp.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("bin")
    parser.add_argument("folder")
    parser.add_argument("--play", default="1", help="which one: another number, other words and another order")
    arguments = parser.parse_args()
    if os.environ.get("BUS_COUNT_TRACED") != "1":
        trace = os.path.join(arguments.folder, "trace")
        os.makedirs(trace, mode=0o700)
        os.environ["BUS_COUNT_TRACED"] = "1"
        os.execvp("strace", ["strace", "-ff", "--seccomp-bpf", "-ttt", "-T", "-s", "480", "-e", CALLS, "-e", "signal=none", "-o",
                             os.path.join(trace, "t"), sys.executable, "-B", os.path.abspath(__file__), *sys.argv[1:]])
    run(arguments)


if __name__ == "__main__":
    main()
