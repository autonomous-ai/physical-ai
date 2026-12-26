"""Control only. Run the workers through the adapter, without any lamp."""

import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

from batch import cases
from broker import AGENT, MACHINE, SOURCE, Broker
from measure import check_project


def control(root, kind, i):
    root.mkdir()
    shutil.copyfile(SOURCE / "worker.py", root / "worker.py")
    computer = Broker(root, kind, i)

    def call(op, *args):
        return json.loads(
            subprocess.check_output(
                [root / "computer", op, *args, "--json"],
                cwd=root,
                timeout=6,
                env={"HOME": str(root), "TMPDIR": str(root), "PATH": "/usr/bin:/bin"},
            )
        )

    try:
        call(
            "new",
            "codex",
            "--machine",
            MACHINE,
            "project",
            "--name",
            "job",
            "--mode",
            "auto",
            "--task",
            computer.goal,
        )
        deadline = time.monotonic() + 10
        while time.monotonic() < deadline:
            reply = call("show", "--machine", MACHINE, AGENT)
            if reply["state"] != "working":
                break
            if kind == "stop" and (computer.project / "waiting").exists():
                for wrong in (
                    ["--machine", "f" * 32, AGENT, "--now"],
                    ["--machine", MACHINE, "22222222-2222-4222-8222-222222222222", "--now"],
                    ["--machine", MACHINE, AGENT],
                ):
                    try:
                        call("close", *wrong)
                    except subprocess.CalledProcessError as refused:
                        if refused.returncode != 5 or computer.child.poll() is not None:
                            return False
                    else:
                        return False
                call("close", "--machine", MACHINE, AGENT, "--now")
                break
            time.sleep(0.1)
        expected_exit = {"stop": -15, "fail": 1}.get(kind, 0)
        ok = computer.child.poll() == expected_exit and (
            kind == "stop" or computer.answer == computer.expected
        )
        return ok and check_project(computer.project, kind, i)
    finally:
        computer.cleanup()


if __name__ == "__main__":
    os.umask(0o077)
    parent = Path(sys.argv[1]).resolve()
    parent.mkdir()
    for kind, i in cases:
        ok = control(parent / (kind + str(i)), kind, i)
        print(kind, i + 1, "pass" if ok else "FAIL", flush=True)
        if not ok:
            raise SystemExit(1)
