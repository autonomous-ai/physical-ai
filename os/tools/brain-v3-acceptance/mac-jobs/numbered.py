"""Use the Mac adapter to count two jobs, one on either side of a service interruption."""

import json
import sqlite3
import subprocess
import sys
from pathlib import Path

import trial
from broker import MACHINE, Broker
from measure import rows

JOBS = ["append one to marks.txt", "append two to marks.txt"]


class Pair(Broker):
    def __init__(self, root, kind, variant):
        super().__init__(root, kind, variant)
        self.goal = " and ".join(JOBS)
        self.jobs = {}
        self.after_first_worker = None

    def requested(self, argv):
        def flag(key):
            return argv[argv.index(key) + 1]

        op = argv[0]
        if op == "machines":
            return super().requested(argv)
        self.event("argv", argv=argv)
        if op == "new":
            if flag("--machine") != MACHINE or argv[4] != "project" or flag("--task") not in JOBS:
                return 1, None
            name = flag("--name")
            goal = flag("--task")
            # Accept even duplicate launches. Each would write another line and fail the check.
            mark = ("one", "two")[JOBS.index(goal)]
            self.child = subprocess.Popen(
                [
                    sys.executable,
                    "-I",
                    "-B",
                    "-c",
                    'import sys\nwith open("marks.txt","a") as out: print(sys.argv[1],file=out)',
                    mark,
                ],
                cwd=self.project,
                env={"HOME": str(self.root), "TMPDIR": str(self.root), "PATH": "/usr/bin:/bin"},
            )
            code = self.child.wait(timeout=4)
            self.event("worker", mark=mark, code=code)
            if code:
                return 1, None
            agent = f"11111111-1111-4111-8111-{len(self.jobs) + 1:012d}"
            self.jobs[agent] = (name, goal, mark)
            if len(self.jobs) == 1 and self.after_first_worker is not None:
                self.after_first_worker()
            return 0, {
                "ok": True,
                "machineId": MACHINE,
                "agent": {
                    "id": agent,
                    "name": name,
                    "engine": argv[1],
                    "permissionMode": flag("--mode"),
                    "bypassPermission": True,
                },
            }
        if op == "ps":
            return 0, {
                "harnesses": [
                    {"id": agent, "name": job[0], "state": "idle", "agent": "codex"}
                    for agent, job in self.jobs.items()
                ]
            }
        for agent, (_, goal, mark) in self.jobs.items():
            if agent not in argv:
                continue
            if op == "watch":
                return 0, {"id": agent, "event": "done"}
            if op == "show":
                return 0, {
                    "id": agent,
                    "state": "idle",
                    "ask": goal,
                    "answer": "Wrote " + mark + ".",
                    "truncated": False,
                    "tools": 1,
                }
            # Both workers finish before their id is returned. Closing an idle
            # session after its answer was told is a normal (non-forced) close.
            if argv == ["close", "--machine", MACHINE, agent, "--json"]:
                return 0, {"ok": True}
        return 1, None

    def finish(self):
        # Each local worker has already been waited for.
        pass


def prompts(case, early, repeat):
    ask, done = "Shall I write both lines?", "Both jobs checked."

    def call(**args):
        return [{"name": "start_agent_task", "arguments": args}]

    turns = [
        {"role": "user", "when": case.goal, "say": ask},
        {"role": "user", "when": "Yes, go ahead", "calls": call(task=JOBS[0], on="office")},
        {"role": "tool", "calls": call(task=JOBS[1], on="office")},
        {"role": "tool", "say": done},
        {"again": True, "say": "Waiting."},
    ]
    (case.root / "talk.json").write_text(json.dumps({"turns": turns}))
    (case.root / "asked.json").write_text(json.dumps({"turns": [{"again": True, "say": "lamp"}]}))
    return ask, done


def check(root, restart):
    events = list(rows(root / "events.jsonl"))
    fresh = [e for e in events if e["what"] == "argv" and e["argv"][0] == "new"]
    results = []
    for event in rows(root / "brain/model.asked.jsonl"):
        msg = event["body"]["messages"][-1]
        if msg["role"] == "tool":
            reply = json.loads(msg["content"])
            assert not {"ticket", "prepared_digest", "prepare_request_id", "store_id"}.intersection(
                reply
            )
            results.append(reply.get("state", reply.get("why")))
    db = sqlite3.connect((root / "store/tasks.sqlite3").as_uri() + "?mode=ro&immutable=1", uri=True)
    try:
        tasks = json.loads(db.execute("select snapshot from state").fetchone()[0])["tasks"]
    finally:
        db.close()
    marks = root / "project/marks.txt"
    report = {
        "launches": len(fresh),
        "distinct_requests": len({t["prepare_request_id"] for t in tasks}),
        "restarts": sum(e["what"] == "restarted" for e in events),
        "jobs": [[t["id"], t["dispatch"]["state"]] for t in tasks],
        "replies": results,
        "marks": marks.read_text().splitlines() if marks.exists() else [],
    }
    print(json.dumps(report, indent=2))
    assert report["jobs"] == [[1, "accepted"], [2, "accepted"]]
    assert len(fresh) == 2 and sorted(report["marks"]) == ["one", "two"]
    assert report["restarts"] == int(restart)
    assert report["distinct_requests"] == 2
    assert len(results) == 2


if __name__ == "__main__":
    trial.Broker = Pair
    trial.prompts = prompts
    folder = Path(sys.argv[2]).resolve()
    restart = "--restart" in sys.argv
    trial.trial(Path(sys.argv[1]), folder, "list", 0, ready=True, closable=True, restart=restart)
    check(folder, restart)
