#!/usr/bin/env python3
"""Harness stand-in for one isolated virtual lamp. No account, model, desktop or shell."""
import json
import os
import sys
import time
from pathlib import Path

home = Path(os.environ["HOME"])
case = json.loads((home / "case.json").read_text())
args = sys.argv[1:]
op = args[0]
lamp = "1234567890abcdef1234567890abcdef"
mac = "0123456789abcdef0123456789abcdef"
desk = "abcd1234abcd1234abcd1234abcd1234"
job = home / "job.json"


def emit(**fields):
    print(json.dumps(fields), flush=True)


def mark(event):
    with (home / "trace.jsonl").open("a") as out:
        print(json.dumps(dict(ms=time.time_ns() // 1_000_000, event=event, args=args)), file=out)


def flag(name):
    return args[args.index(name) + 1] if name in args else ""


def show():
    item = json.loads(job.read_text())
    over = time.time() >= item.pop("end")
    stopped = (home / "closed").exists()
    state = "stopped" if stopped else "idle" if over else "working"
    ask = None
    if case.get("question") and state == "idle" and not (home / "reply").exists():
        state, ask = "idle", case["task"]
    return dict(**item, state=state, ask=ask, truncated=False, tools=1,
                answer=case["question"] if ask else case["result"] if state == "idle" else "")


mark(op)
if op == "--version":
    print("0.7.99")
elif op == "start":
    pass
elif op == "auth":
    emit(loggedIn=True, computerId=lamp)
elif args[:2] == ["machines", "engines"]:
    emit(machineId=args[2], engine="codex", installed=True, signedIn=True)
elif op == "machines":
    emit(machineId=lamp, current=True, name="Lamp", status="online")
    if case["kind"] in ("second", "omit"):
        emit(machineId=desk, current=False, name="Desk", status="online")
    if case["kind"] != "unpaired":
        emit(machineId=mac, current=False, name="Windows" if case["kind"] == "second" else "Mac",
             status="offline" if case["kind"] == "asleep" else "online")
elif op == "new":
    if case["kind"] == "refused" or flag("--machine") != mac:
        emit(ok=False, error={"code": "SPAWN_FAILED", "message": "No job created."})
        sys.exit(1)
    if case["kind"] == "delayed":
        time.sleep(5)
    with job.open("x") as out:
        json.dump(dict(id="93a862a0-a22c-460c-8be6-1c59617321af", name=flag("--name"),
                       engine=args[1], end=time.time() + case["work_s"]), out)
    mark("accepted")
    item = show()
    emit(ok=True, machineId=mac, agent=dict(id=item["id"], name=item["name"], engine=args[1],
         permissionMode=flag("--mode") or None, bypassPermission="--mode" in args))
elif op == "ps":
    emit(you=None, machine="Windows" if case["kind"] == "second" else "Mac", harnesses=[show()] if job.exists() else [], next=[])
elif op == "watch" and job.exists() and show()["id"] in args:
    emit(event="working", id=show()["id"])
    while show()["state"] == "working":
        time.sleep(0.1)
    emit(event="done", id=show()["id"])
elif op == "show" and job.exists() and show()["id"] in args:
    emit(**show())
elif op == "reply" and job.exists() and show()["id"] in args and show()["ask"]:
    if flag("--machine") != mac or not case["reply"] or args[-1] != case["reply"]:
        sys.exit(2)
    with (home / "reply").open("x") as out:
        out.write(args[-1])
    emit(ok=True, id=show()["id"], state="working")
elif op == "close" and job.exists() and show()["id"] in args:
    (home / "closed").touch()
    emit(ok=True, id=show()["id"], state="stopped")
else:
    print(f"Unexpected fixture operation {op}", file=sys.stderr)
    sys.exit(2)
