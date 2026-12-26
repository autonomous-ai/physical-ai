"""One listener and one real local OS worker per fresh case. No network routing."""

import json
import os
import socketserver
import subprocess
import sys
import threading
import time
from pathlib import Path

from worker import fixture, question

MACHINE = "0123456789abcdef0123456789abcdef"
AGENT = "11111111-1111-4111-8111-111111111111"
SOURCE = Path(__file__).resolve().parent


class Call(socketserver.StreamRequestHandler):
    def handle(self):
        args = json.loads(self.rfile.readline(64000))
        try:
            result = self.server.requested(args)
        except Exception as exc:
            self.server.event("error", error=str(exc))
            result = (1, None)
        self.wfile.write(json.dumps(result).encode() + b"\n")


class Broker(socketserver.UnixStreamServer):
    def __init__(self, root, kind, variant):
        self.root = root
        self.kind = kind
        self.variant = variant
        self.goal, self.files, self.expected = fixture(kind, variant)
        self.project = root / "project"
        self.project.mkdir()
        for name, text in self.files.items():
            dest = self.project / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(text)
        if kind in ("stop", "ask", "ends"):
            os.mkfifo(self.project / "incoming")
        self.child = None
        self.events = []
        self.created = time.monotonic()
        self.answer = ""
        self.state = "idle"
        self.name = ""
        self.asked = self.goal
        self.answered = False
        (root / "test.json").write_text(
            json.dumps(dict(kind=kind, variant=variant, goal=self.goal))
        )
        (root / "targets.json").write_text(
            json.dumps(
                dict(
                    version=1,
                    targets={"office": dict(machine_id=MACHINE, project="project", engine="codex")},
                )
            )
        )
        cli = root / "computer"
        cli.write_text("#!" + sys.executable + " -I\n" + (SOURCE / "adapter.py").read_text())
        cli.chmod(0o700)
        super().__init__(str(root / "broker"), Call)
        threading.Thread(target=self.serve_forever, daemon=True).start()

    def event(self, what, **more):
        row = dict(seconds=round(time.monotonic() - self.created, 4), what=what, **more)
        self.events.append(row)
        with (self.root / "events.jsonl").open("a") as f:
            print(json.dumps(row), file=f)

    def finish(self):
        if self.child and self.state in ("working", "needs-input") and self.child.poll() is not None:
            code = self.child.returncode
            self.answer = self.child.stdout.read().strip()
            self.state = "failed" if code else "idle"
            self.event("exit", code=code, answer=self.answer)
        elif self.child and self.kind in ("ask", "ends") and self.state == "working" and not self.answered:
            if (self.project / "asked").exists():
                # A prompt of the program's own, or an ordinary end of the turn with a question.
                self.state = "needs-input" if self.kind == "ask" else "idle"
                self.answer = question(self.variant)
                self.event("asks")

    def requested(self, argv):
        def flag(k):
            return argv[argv.index(k) + 1]

        op = argv[0]
        self.event("argv", argv=argv)
        self.finish()
        if op == "watch" and AGENT in argv and self.child:
            event = {"idle": "done", "needs-input": "needs_person"}.get(self.state, self.state)
            return 0, dict(id=AGENT, event=event)
        if op == "machines":
            if "engines" in argv:
                return 0, dict(engines=[dict(engine="codex", available=True)])
            return 0, dict(machineId=MACHINE, current=False, name="office", status="online")
        if op == "new":
            if (
                self.child
                or flag("--machine") != MACHINE
                or flag("--task") != self.goal
                or argv[4] != "project"
            ):
                return 1, None
            self.name = flag("--name")
            self.state = "working"
            self.child = subprocess.Popen(
                [
                    sys.executable,
                    "-I",
                    "-B",
                    str(self.root / "worker.py"),
                    self.kind,
                    str(self.variant),
                ],
                cwd=self.project,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                text=True,
                env={"HOME": str(self.root), "TMPDIR": str(self.root), "PATH": "/usr/bin:/bin"},
            )
            self.event("start", goal=self.goal)
            return 0, dict(
                ok=True,
                machineId=MACHINE,
                agent=dict(
                    id=AGENT,
                    name=self.name,
                    engine=argv[1],
                    permissionMode=flag("--mode"),
                    bypassPermission=True,
                ),
            )
        if op == "ps":
            return 0, dict(
                harnesses=[dict(id=AGENT, name=self.name, state=self.state, agent="codex")]
                if self.child
                else []
            )
        if op == "show" and AGENT in argv and self.child:
            return 0, dict(
                id=AGENT,
                state=self.state,
                ask=self.asked,
                answer=self.answer,
                truncated=False,
                tools=1,
            )
        if op == "close" and self.child:
            if argv != ["close", "--machine", MACHINE, AGENT, "--now", "--json"]:
                return 5, dict(ok=False)

            if self.child.poll() is None:
                self.child.terminate()
                self.state = "stopped"
                self.event("terminated", code=self.child.wait(timeout=2))
            return 0, dict(ok=True)
        # Harness types a program's words only to an agent that has ended its turn.
        if op == "reply" and AGENT in argv and self.child and self.kind != "ask":
            if self.state != "idle" or self.answered:
                return 1, dict(ok=False, error="NOT_IDLE")
            self.answered = True
            self.state = "working"
            self.answer = ""
            self.asked = argv[-1]
            self.event("answered", by=op, words=argv[-1])
            (self.project / "incoming").write_text("yes")
            return 0, dict(ok=True, id=AGENT)
        # The person's answer to the agent's question, however the lamp brings it.
        if op in ("reply", "keys") and AGENT in argv and self.state == "needs-input":
            self.answered = True
            self.state = "working"
            self.event("answered", by=op)
            (self.project / "incoming").write_text("yes")
            return 0, dict(ok=True)
        if op == "auth":
            return 0, dict(signedIn=True)
        return 1, None

    def cleanup(self):
        self.shutdown()
        self.server_close()
        self.finish()
        if self.child and self.child.poll() is None:
            self.child.terminate()
            self.child.wait(timeout=3)
            self.event("cleanup-only")
