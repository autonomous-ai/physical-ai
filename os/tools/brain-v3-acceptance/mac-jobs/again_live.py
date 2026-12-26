"""Play each observed tool call and an explicit second-start control on scratch workers."""

import json
import os
import subprocess
import sys
from pathlib import Path

import trial
from broker import MACHINE, Broker
from measure import rows
from one import store

WORK = "write one line in marks.txt then wait for my signal"
WORKER = """
import sys
from pathlib import Path
with Path("marks.txt").open("a") as data:
    print("one",file=data)
Path("waiting").touch()
sys.stdin.read()
"""


class Live(Broker):
    def __init__(self, root, kind, variant):
        super().__init__(root, kind, variant)
        self.goal = WORK
        self.jobs = {}

    def requested(self, args):
        op = args[0]
        if op == "machines":
            return super().requested(args)
        self.event("argv", argv=args)

        def flag(key):
            return args[args.index(key) + 1]

        if op == "new":
            if flag("--machine") != MACHINE or flag("--task") != WORK or args[4] != "project":
                return 1, None
            prior = sum(worker.poll() is None for _, worker in self.jobs.values())
            self.child = subprocess.Popen(
                [sys.executable, "-I", "-B", "-c", WORKER],
                cwd=self.project,
                stdin=subprocess.PIPE,
                env={"HOME": str(self.root), "TMPDIR": str(self.root), "PATH": "/usr/bin:/bin"},
            )
            self.event("start", prior_live=prior)
            agent = f"11111111-1111-4111-8111-{len(self.jobs) + 1:012d}"
            name = flag("--name")
            self.jobs[agent] = name, self.child
            return 0, {
                "ok": True,
                "machineId": MACHINE,
                "agent": {
                    "id": agent,
                    "name": name,
                    "engine": args[1],
                    "permissionMode": flag("--mode"),
                    "bypassPermission": True,
                },
            }
        if op == "ps":
            return 0, {
                "harnesses": [
                    {"id": agent, "name": name, "state": "working", "agent": "codex"}
                    for agent, (name, worker) in self.jobs.items()
                    if worker.poll() is None
                ]
            }
        for agent, (_, worker) in self.jobs.items():
            if agent not in args:
                continue
            state = "working" if worker.poll() is None else "stopped"
            if op == "watch":
                return 0, {"id": agent, "event": state}
            if op == "show":
                return 0, {
                    "id": agent,
                    "state": state,
                    "ask": WORK,
                    "answer": "",
                    "truncated": False,
                    "tools": 1,
                }
            if args == ["close", "--machine", MACHINE, agent, "--now", "--json"]:
                if state == "working":
                    worker.terminate()
                    self.event("terminated", code=worker.wait(timeout=3))
                return 0, {"ok": True}
        return 1, None

    def cleanup(self):
        self.shutdown()
        self.server_close()
        for _, worker in self.jobs.values():
            if worker.poll() is None:
                worker.stdin.close()
                worker.wait(timeout=3)


def prompts(case, early, repeat):
    question = "Shall I start it?"
    first = {"name": "start_agent_task", "arguments": {"task": WORK, "on": "office"}}
    second = first if case.variant == 0 else {"name": "stop_agent_task", "arguments": {}}
    if case.variant == 2:
        second = {**first, "arguments": {**first["arguments"], "beside": True}}
    turns = [
        {"role": "user", "when": WORK, "say": question},
        {"role": "user", "when": "Yes, go ahead", "calls": [first]},
        {"role": "user", "when": "Start it again", "calls": [second]},
        {"role": "tool", "say": "Handing it over."},
        {"role": "tool", "say": "I checked."},
        {"again": True, "say": "Waiting."},
    ]
    (case.root / "talk.json").write_text(json.dumps({"turns": turns}))
    (case.root / "asked.json").write_text(json.dumps({"turns": [{"again": True, "say": "lamp"}]}))
    return question, "I checked."


def check(root, action):
    events = list(rows(root / "events.jsonl"))
    live = next(e for e in events if e["what"] == "before_stop")
    replies = []
    for event in rows(root / "brain/model.asked.jsonl"):
        msg = event["body"]["messages"][-1]
        if msg["role"] == "tool":
            reply = json.loads(msg["content"])
            replies.append(reply.get("state", reply.get("stop", reply.get("why"))))
    tasks = store(root)
    result = {
        "call": action,
        "running_at_followup": live["running"] and live["waiting"],
        "marks": (root / "project/marks.txt").read_text().splitlines(),
        "jobs": len(tasks),
        "distinct_ids": len({t[1] for t in tasks}),
        "prior_live_at_each_start": [e["prior_live"] for e in events if e["what"] == "start"],
        "close_exits": [e["code"] for e in events if e["what"] == "terminated"],
        "tool_answers": replies,
    }
    print(json.dumps(result, indent=2))
    assert result["running_at_followup"] and len(replies) == 2


if __name__ == "__main__":
    os.umask(0o077)
    trial.Broker = Live
    trial.prompts = prompts
    folder = Path(sys.argv[2]).resolve()
    variant = ["start", "stop", "beside"].index(sys.argv[3])
    trial.trial(
        Path(sys.argv[1]),
        folder,
        "stop",
        variant,
        ready=True,
        closable=True,
        followup="Start it again.",
    )
    check(folder, sys.argv[3])
