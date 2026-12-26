"""Local replay probes on an isolated Mac simulation of the tasks/request topic."""

import json
import os
import signal
import sqlite3
import subprocess
import sys
import threading
import time
from pathlib import Path

from numbered import JOBS, Pair
from trial import port, text, wait_for


class Computer(Pair):
    """No duplicate suppression. The caller may interrupt the service before its reply."""

    def __init__(self, root, interrupt):
        self.interrupt = interrupt
        self.reached = threading.Event()
        self.release = threading.Event()
        super().__init__(root, "list", 0)

    def requested(self, argv):
        code, body = super().requested(argv)
        if argv[0] == "new" and code == 0 and not self.reached.is_set():
            self.reached.set()
            if self.interrupt and not self.release.wait(timeout=2):
                self.event("gate_expired")
        return code, body


def store(root):
    db = root / "store/tasks.sqlite3"
    if not db.is_file():
        return []
    conn = sqlite3.connect(db.as_uri() + "?mode=ro", uri=True)
    try:
        row = conn.execute("select snapshot from state").fetchone()
        if not row:
            return []
        saved = json.loads(row[0])["tasks"]
        return [[t["id"], t["prepare_request_id"], t["dispatch"]["state"]] for t in saved]
    finally:
        conn.close()


def exercise(bins, root, scenario):
    if sys.platform != "darwin":
        raise RuntimeError("this probe is for the Mac simulator")
    root.mkdir(mode=0o700)
    for sub in ("home", "tmp", "store", "tasks", "bus"):
        (root / sub).mkdir(mode=0o700)
    (root / "home/harness-hold.env").write_text(
        f"ADAPTER_UPDATE_DISABLE=true\nADAPTER_DATA_DIR={root}/home/.harness/cli/data\n"
    )
    env = {
        "PATH": f"{bins}:/usr/bin:/bin:/usr/sbin:/sbin",
        "HOME": str(root / "home"),
        "TMPDIR": str(root / "tmp"),
        "LANG": "en_US.UTF-8",
    }
    broker = Computer(root, scenario in ("interrupt", "queued"))
    if scenario == "identity":
        # Distinguish a valid second destination from an unconfigured one.
        targets = root / "targets.json"
        catalog = json.loads(targets.read_text())
        catalog["targets"]["studio"] = {
            "machine_id": "fedcba9876543210fedcba9876543210",
            "engine": "codex",
            "project": "project",
        }
        targets.write_text(json.dumps(catalog))
    bus = root / "bus"
    children = []
    for script in ["talk.json", "asked.json"]:
        (root / script).write_text(json.dumps({"turns": [{"again": True, "say": "Okay."}]}))
    with (root / "lamp.log").open("wb") as log:
        lamp = subprocess.Popen(
            [
                bins / "pai-sim",
                "run",
                root,
                "--listen",
                str(port()),
                "--brain",
                "--mind-script",
                root / "talk.json",
                "--asked-script",
                root / "asked.json",
                "--tasks-outside",
            ],
            env={**env, "PAI_SIM_SPEAKER": "silent", "PAI_PRIVATE_ROOM": "on"},
            cwd=root,
            stdout=log,
            stderr=log,
            start_new_session=True,
        )
    children.append(lamp)
    boot = subprocess.check_output(
        ["/usr/sbin/sysctl", "-n", "kern.bootsessionuuid"], env=env, text=True
    ).strip()

    def start():
        n = len(children)
        sock = root / f"tasks/r{n}.sock"
        args = [
            bins / "pai-tasks",
            "serve",
            "--enable",
            "--progress",
            "--close-told",
            "--boot-id",
            boot,
            "--bus-root",
            bus,
            "--socket",
            sock,
            "--voice-socket",
            root / f"tasks/v{n}.sock",
            "--dir",
            root / "store",
            "--targets",
            root / "targets.json",
            "--harness",
            root / "computer",
        ]
        with (root / f"service-{n}.log").open("wb") as log:
            child = subprocess.Popen(
                args, env=env, cwd=root, stdout=log, stderr=log, start_new_session=True
            )
        children.append(child)
        subprocess.run(
            [bins / "pai-sim", "units", "started", bus, str(child.pid), "pai-tasks"],
            env=env,
            cwd=root,
            capture_output=True,
            check=True,
            timeout=5,
        )
        if (
            not wait_for(lambda: sock.exists() or child.poll() is not None, 12)
            or child.poll() is not None
        ):
            raise RuntimeError("task service did not start")
        if not wait_for(lambda: any((bus / "tasks/request/subs").glob(f"*.{child.pid}.*.sock")), 6):
            raise RuntimeError("No request subscriber")
        if not wait_for(lambda: (bus / "tasks/progress/latest").exists(), 6):
            raise RuntimeError("No progress from tasks")
        # Let the running virtual lamp publish its current gate and world to the service.
        time.sleep(1.5)
        broker.event("service", generation=n)
        return child

    def request(index):
        # Use the virtual lamp's clock, as the real talker does.
        with (bus / "tasks/progress/latest").open() as frame:
            now = json.loads(frame.readline())["at_us"]
        return {
            "id": f"job-{index + 1}",
            "from": "talk",
            "at_us": now,
            "line_us": now,
            "cause": f"line-{index + 1}",
            "person": "p-0123456789abcdef",
            "on": "office",
            "words": JOBS[index],
        }

    def publish(message):
        result = subprocess.run(
            [
                bins / "pai-bus",
                "--root",
                bus,
                "pub",
                "tasks/request",
                "event",
                json.dumps(message),
                "--type",
                "pai_msgs/TasksRequest",
                "--at-us",
                str(message["at_us"]),
            ],
            env=env,
            cwd=root,
            capture_output=True,
            check=True,
            text=True,
            timeout=6,
        )
        broker.event("publish", number=message["id"], delivered=result.stdout.strip())
        if "delivered 1 " not in result.stdout:
            raise RuntimeError(f"no delivery: {result.stdout!r}")

    def accepted(count):
        def done():
            rows = store(root)
            return len(rows) >= count and all(r[2] == "accepted" for r in rows[:count])

        return wait_for(done, 12)

    try:
        if not wait_for(
            lambda: (
                "pai-world: started" in text(root / "lamp.log")
                and "senses open" in text(root / "lamp.log")
            ),
            40,
        ):
            raise RuntimeError("no simulated lamp")
        with (root / "ends.jsonl").open("wb") as out:
            tap = subprocess.Popen(
                [bins / "pai-bus", "--root", bus, "tap", "robot/outcome"],
                cwd=root,
                env=env,
                stdout=out,
                stderr=out,
                start_new_session=True,
            )
        children.append(tap)
        service = start()
        first = request(0)
        publish(first)
        if not broker.reached.wait(12):
            raise RuntimeError("no first worker")
        before_restart = []
        second = None
        if scenario == "queued":
            # Commit the second job, keeping the first launch reply in the
            # test adapter until the first service has actually exited.
            second = request(1)
            publish(second)
            if not wait_for(lambda: len(store(root)) == 2, 1.4):
                raise RuntimeError("no queued job before restart")
        if scenario in ("interrupt", "queued"):
            # Only this trial's own disposable task service. The first worker has
            # finished and the adapter has yet to return the identity to pai-tasks.
            before_restart = store(root)
            service.kill()
            service.wait(timeout=5)
            broker.release.set()
            broker.event("interrupted", at_state=store(root))
            start()
        else:
            if not accepted(1):
                raise RuntimeError("no first acceptance")
            if scenario == "restart":
                service.kill()
                service.wait(timeout=5)
                start()
        # The first reply is deliberately unread. Retry without looking at progress.
        if second is None:
            publish(first)
            second = request(1)
            publish(second)
        recovered = accepted(2)
        if scenario == "queued" and not recovered:
            raise RuntimeError(f"job lost before any resend: {store(root)}")
        # The replay case never reads outcomes before resending. The identity
        # case waits for both original outcomes and isolates one change at a time.
        replies = {}
        if scenario == "identity":

            def outcomes():
                out = []
                for line in text(root / "ends.jsonl").splitlines():
                    if '"ask":"job-' in line:
                        row = json.loads(line.split("} ", 1)[1])
                        out.append((row["ask"], row["outcome"], row["why"]))
                return out

            if not wait_for(lambda: any(e[0] == "job-2" for e in outcomes()), 8):
                raise RuntimeError("second outcome missing")
            for name, change in [
                ("other_person", {"person": "p-fedcba9876543210"}),
                ("other_line", {"cause": "line-3"}),
                ("other_place", {"on": "computer 2"}),
                ("unconfigured", {"on": "robot"}),
                ("other_job", {"words": JOBS[1]}),
                ("same", {}),
            ]:
                before = len(outcomes())
                publish({**first, **change})
                wait_for(lambda before=before: len(outcomes()) > before, 3)
                replies[name] = outcomes()[before:]
        else:
            publish(first)
            publish({**first, "words": JOBS[1]})
            publish({**first, "person": "p-fedcba9876543210"})
            publish(second)
        time.sleep(2)
        seen = store(root)
        workers = [e["mark"] for e in broker.events if e["what"] == "worker"]
        new = sum(e.get("argv", [""])[0] == "new" for e in broker.events)
        marks = (broker.project / "marks.txt").read_text().splitlines()
        result = {
            "case": scenario,
            "before_restart": before_restart,
            "recovered_before_extra_probes": recovered,
            "probes": replies,
            "jobs": seen,
            "workers": workers,
            "launches": new,
            "marks": marks,
            "publications": sum(e["what"] == "publish" for e in broker.events),
            "gate_expired": any(e["what"] == "gate_expired" for e in broker.events),
        }
        print(json.dumps(result, indent=2), flush=True)
        assert not result["gate_expired"]
        if scenario == "queued":
            assert before_restart[1][2] == "queued"
        if scenario == "identity":
            for name, receipt in replies.items():
                expected = (
                    ("job-1", "did", None)
                    if name == "same"
                    else ("job-1", "dropped", "request_conflict")
                )
                if name == "unconfigured":
                    assert receipt in ([expected], [("job-1", "dropped", "no_agent_there")]), (
                        receipt
                    )
                else:
                    assert receipt == [expected], (name, receipt)
        assert sorted(workers) == sorted(marks) == ["one", "two"] and new == 2
        assert seen == [[1, "job-1", "accepted"], [2, "job-2", "accepted"]]
    finally:
        broker.release.set()
        for child in children:
            if child.poll() is None:
                child.send_signal(signal.SIGTERM)
                try:
                    child.wait(timeout=6)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait()
        broker.cleanup()


if __name__ == "__main__":
    os.umask(0o077)
    exercise(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), sys.argv[3])
