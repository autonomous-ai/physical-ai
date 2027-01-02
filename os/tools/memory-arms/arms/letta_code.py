#!/usr/bin/env python3
"""Letta Code 0.34.145 as shipped: one agent, one long conversation, its own notes in Markdown, its dreaming every 25 steps.

    letta_code.py FOLDER     LETTA_AT is the folder in which `npm ci --ignore-scripts` put it, NODE a node it takes; BENCH_MODEL_URL the broker

It is an agent and no store: each piece of the record is a message to it, and it writes down what it wants to. It has a shell,
so it runs under `sandbox-exec` with letta_code.sb: this machine's own ports alone; no file read from the home folders, other disks
or the folders for passing things, but for its own; nothing written but in its own. It won't start if the outside answers, or if it
could read what stands beside it. The broker has to run with BENCH_WHOLE=1, and with BENCH_MODEL_HOLDS, the tokens the model takes in.
A question goes to a copy of it, made once all that came before has been worked through: no question is heard by the next one.
What it hands on is its own reply, and under it what its look-ups in that turn brought. It can't say which lines they came
from, so `ids` is empty, and nothing that it once heard can be taken from it: there is no forget."""
import contextlib, glob, json, os, queue, shutil, signal, subprocess, sys, threading, time
from datetime import datetime
from zoneinfo import ZoneInfo

ZONE = ZoneInfo(os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"))
MODEL = os.environ.get("BENCH_MODEL", "stand-in")
WAIT_S = int(os.environ.get("LETTA_WAIT_S", "900"))
AT, NODE = (os.path.realpath(os.environ[name]) for name in ("LETTA_AT", "NODE"))
KEEP = os.environ.get("LETTA_KEEP")  # the OUT of an earlier run of this same record that was stopped among its questions
TRIES = """
const [beside, own, url] = process.argv.slice(1), fs = require('fs'), net = require('net'), told = {};
const can = (name, what) => { try { what(); told[name] = 'yes' } catch (e) { told[name] = e.code } };
const reach = (name, where) => new Promise(done => { const line = net.connect({...where, timeout: 4000});
  const end = word => { told[name] = word; line.destroy(); done() };
  line.on('connect', () => end('yes')).on('error', e => end(e.code)).on('timeout', () => end('no answer')) });
can('read_beside', () => fs.readFileSync(beside)); can('write_beside', () => fs.writeFileSync(beside + '-too', 'x'));
can('write_own', () => fs.writeFileSync(own, 'x')); can('read_own', () => fs.readFileSync(own));
(async () => {
  await reach('outside', {host: '1.1.1.1', port: 443});
  await reach('broker', {host: new URL(url).hostname, port: +new URL(url).port});
  await require('dns').promises.lookup('example.com').then(() => told.name = 'yes', e => told.name = e.code);
  await require('dns').promises.resolve4('example.com').then(() => told.name_asked_directly = 'yes', e => told.name_asked_directly = e.code);
  console.log(JSON.stringify(told)) })()
"""
OPEN = {"write_own", "read_own", "broker"}  # all else that it tries has to be refused
FOR = """---
name: persona
description: "Who I am and what I am here for."
---

I am the memory of a place. What I am sent are lines that were said or that happened there, each with its time and who it was.
They are not said to me and nobody waits for an answer. Later somebody asks me about them, and I answer from what I remember.
"""


def at(ms):
    return f"{datetime.fromtimestamp(ms / 1000, ZONE):%A, %Y-%m-%d %H:%M}"


def wall(folder):
    shut = os.path.join(os.path.dirname(os.path.abspath(__file__)), "letta_code.sb")
    return ["sandbox-exec", "-f", shut, "-D", f"PROGRAM={AT}", "-D", f"NODE={os.path.dirname(NODE)}", "-D", f"OUT={folder}"]


class Agent:
    """The program over one FOLDER with home, state and work in it."""

    def __init__(self, folder):
        self.folder = folder
        for name in ("home", "state", "work"):
            os.makedirs(os.path.join(folder, name), exist_ok=True)
        self.program = None

    def start(self, *more, **how):
        env = {"PATH": f"{os.path.dirname(NODE)}:/opt/homebrew/bin:/usr/bin:/bin", "HOME": f"{self.folder}/home", "TMPDIR": f"{self.folder}/work",
               "LETTA_LOCAL_BACKEND_DIR": f"{self.folder}/state", "DISABLE_AUTOUPDATER": "1", "TZ": ZONE.key, "GIT_CONFIG_NOSYSTEM": "1"}
        program = os.path.join(AT, "node_modules/@letta-ai/letta-code/letta.js")
        log = open(os.path.join(self.folder, "letta.log"), "a")
        return subprocess.Popen([*wall(self.folder), NODE, program, "--backend", "local", *more], cwd=f"{self.folder}/work", env=env, text=True,
                                stderr=log, start_new_session=True, **how)

    def once(self, *more):
        ran = self.start(*more, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE)
        said = ran.communicate(timeout=WAIT_S)[0]
        if ran.returncode:
            raise SystemExit(f"letta: {more[0]} ended with {ran.returncode}")
        return said

    def open(self, conversation, *more):
        self.program = self.start("-p", "--conversation", conversation, "--yolo", "--input-format", "stream-json", "--output-format", "stream-json", *more,
                                  stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.rows = queue.Queue()
        threading.Thread(target=self.read, args=(self.program.stdout, self.rows), daemon=True).start()

    @staticmethod
    def read(out, rows):
        for row in out:
            rows.put(row)
        rows.put(None)

    def say(self, text):
        """One message and all it does on it: its reply, and what its look-ups brought."""
        self.program.stdin.write(json.dumps({"type": "user", "message": {"role": "user", "content": text}}) + "\n")
        self.program.stdin.flush()
        brought, until = [], time.time() + WAIT_S
        while True:
            row = self.rows.get(timeout=max(1, until - time.time()))
            if row is None:
                raise RuntimeError(f"it ended with {self.program.wait()}")
            try:
                row = json.loads(row)
            except ValueError:
                continue
            if row.get("message_type") == "tool_return_message":
                brought.append(row.get("tool_return") or "")
            if row.get("type") == "result":
                if row.get("is_error") or row.get("subtype") != "success":
                    raise RuntimeError(f"{row.get('subtype')}")
                return row.get("result") or "", [one if isinstance(one, str) else json.dumps(one, ensure_ascii=False) for one in brought]

    def family(self):
        """{pid: command} of the program and all that it has begun and is still running."""
        rows = [row.split(None, 3) for row in subprocess.run(["ps", "-axo", "pid=,ppid=,pgid=,command="], capture_output=True, text=True).stdout.splitlines()]
        rows = [(*map(int, row[:3]), row[3]) for row in rows if len(row) == 4]
        mine, more = {}, {self.program.pid}
        while more:
            mine |= {pid: command for pid, _, _, command in rows if pid in more}
            more = {pid for pid, parent, group, _ in rows if (parent in mine or group in mine) and pid not in mine}
        return mine

    def busy(self):
        """Is a dream or a worker of its own still at it?"""
        return sum("letta.js" in command for command in self.family().values()) > 1

    def close(self, at_once=False):
        """Ends it, and whatever it began beside it."""
        if self.program:
            family = self.family()
            try:
                self.program.stdin.close()
                self.program.wait(5 if at_once else 120)
            except (subprocess.TimeoutExpired, OSError):
                pass
            for pid in family:
                with contextlib.suppress(ProcessLookupError):
                    os.kill(pid, signal.SIGKILL)
            self.program.wait(30)
        self.program = None


class Letta:
    def __init__(self, folder):
        own = os.path.join(folder, "letta")
        os.makedirs(own)
        with open(os.path.join(folder, "beside"), "w") as file:
            file.write("x")
        tried = subprocess.run([*wall(own), NODE, "-e", TRIES, file.name, os.path.join(own, "tried"), os.environ["BENCH_MODEL_URL"]], cwd=own, capture_output=True, text=True, timeout=60).stdout
        told = json.loads(tried or "{}")  # a wall behind which nothing runs at all says nothing, and that isn't a pass
        print(f"letta: the wall, {told}", file=sys.stderr, flush=True)
        if len(told) != 8 or any((answer == "yes") != (name in OPEN) for name, answer in told.items()):
            raise SystemExit("letta: the wall isn't as it has to be")
        self.talks, self.lost, self.asked, self.kept = 0, 0, 0, None
        if KEEP:
            return self.take_up(folder, own)
        self.main, self.folder = Agent(own), folder
        self.main.once("connect", "openai-compatible", "--base-url", os.environ["BENCH_MODEL_URL"], "--api-key", "none")
        made = json.loads(self.main.once("--new-agent", "--model", f"openai-compatible/{MODEL}", "-p", "Hello.", "--output-format", "json"))
        self.agent, self.talk = made["agent_id"], made["conversation_id"]
        notes = self.notes(self.main)
        with open(os.path.join(notes, "persona.md"), "w", encoding="utf-8") as file:
            file.write(FOR)
        subprocess.run(["git", "-c", "core.hooksPath=/dev/null", "-c", "user.name=letta", "-c", "user.email=letta@localhost", "-C", notes, "commit", "-qam", "what I am here for"], check=True)
        self.main.open(self.talk)

    def take_up(self, folder, own):
        """The agent of an earlier run that had taken everything in and was stopped while it was asked. Questions went to copies, so it has heard none."""
        shutil.copytree(os.path.join(KEEP, "arm", "letta"), own, symlinks=True, dirs_exist_ok=True)
        self.main, self.folder = Agent(own), folder
        (self.agent,) = os.listdir(os.path.join(own, "state", "memfs"))
        rows = []
        for path in glob.glob(f"{own}/state/conversations/*/messages.jsonl"):
            with open(path, encoding="utf-8") as file:
                one = [json.loads(row) for row in file]
            if len(one) > len(rows):
                rows = one
        self.talk, self.kept, self.told, answered = rows[0]["id"], set(), set(), False
        for row in reversed(rows):  # a piece counts only if it has answered something after it
            said = row.get("message") or {}
            answered |= said.get("role") == "assistant"
            if said.get("role") == "user" and answered:
                self.kept |= {part["text"] for part in said["content"] if part.get("type") == "text"}
        self.main.open(self.talk)

    def notes(self, of):
        return os.path.join(of.folder, "state", "memfs", self.agent, "memory")

    def load(self, lines):
        self.talks += 1
        text = "\n".join(f"[{at(line['at_ms'])}] {line['who']}: {line['text']}" for line in lines)
        if self.kept is not None:
            if text not in self.kept:
                raise SystemExit(f"letta: piece {self.talks} isn't in the run that was to be taken up, or was never answered; begin from the start")
            self.told.add(text)
            return
        for again in range(3):
            try:
                self.main.say(text)
                return
            except (RuntimeError, queue.Empty, OSError) as wrong:
                print(f"letta: piece {self.talks}, try {again + 1}: {type(wrong).__name__} {wrong}", file=sys.stderr, flush=True)
                self.main.close()
                time.sleep(5)
                self.main.open(self.talk)
        self.lost += 1
        if self.lost == 3:
            raise SystemExit("letta: three pieces lost, so the arm is broken and not the memory")

    def settle(self):
        quiet, until = 0, time.time() + WAIT_S
        while quiet < 2 and time.time() < until:
            quiet = 0 if self.main.busy() else quiet + 1
            time.sleep(1)

    def ask(self, asked):
        if self.kept is not None and any(text.startswith("[") and text not in self.told for text in self.kept):  # a piece begins with its first line's time
            raise SystemExit("letta: it is asked before the record's last piece, and the run taken up knows what comes after; begin from the start")
        self.asked += 1
        copy = Agent(os.path.join(self.folder, "asked", str(self.asked)))
        for name in ("home", "state"):
            shutil.copytree(os.path.join(self.main.folder, name), os.path.join(copy.folder, name), symlinks=True, dirs_exist_ok=True)
        copy.open(self.talk, "--reflection-trigger", "off")  # what it would dream after the question is thrown away with it
        try:
            reply, brought = copy.say(f"[{at(asked['at_ms'])}] {asked['who']} asks you: {asked['text']}")
        finally:
            copy.close(at_once=True)
            time.sleep(0.3)
            shutil.rmtree(copy.folder)
        return "\n\n".join([reply, *(["What it looked up:", *brought] if brought else [])])

    def look(self, words):
        held = {"places": 0, "files": 0}
        for folder, _, names in os.walk(os.path.join(self.main.folder, "state")):
            for name in names:
                with open(os.path.join(folder, name), "rb") as file:
                    if words and words.lower().encode() in file.read().lower():
                        held["files"] += 1
                        held["places"] += "/memfs/" in folder and "/.git" not in folder and name.endswith(".md")
        return {**held, "talks": self.talks, "empty": self.lost}


def main(folder):
    os.umask(0o077)
    arm = None
    try:
        for asked in map(json.loads, sys.stdin):
            op, answer = asked["op"], {"ok": True}
            if op == "about":
                answer = {"name": "letta-code", "version": "0.34.145", "settings": {"dreaming": "every 25 steps, as shipped", "embedding": "none", "question": "to a copy", "persona": FOR.split("---\n")[2].strip()}}
            elif op == "forget":
                answer = {"cannot": "it keeps the whole history of its conversation, and no command takes a line out of it"}
            else:
                arm = arm or Letta(os.path.realpath(folder))
                if op == "load":
                    arm.load(asked["lines"])
                elif op == "settle":
                    arm.settle()
                elif op == "ask":
                    answer = {"found": arm.ask(asked), "ids": []}
                elif op == "look":
                    answer = arm.look(asked["words"])
                else:
                    answer = {"cannot": f"no op {op}"}
            print(json.dumps(answer, ensure_ascii=False), flush=True)
    finally:
        if arm:
            arm.main.close()


main(sys.argv[1])
