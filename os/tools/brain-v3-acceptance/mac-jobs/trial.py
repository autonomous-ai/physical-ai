"""One case on the keyless native virtual lamp. Each case owns its own sockets, files and children."""

import json
import os
import shutil
import signal
import socket
import subprocess
import sys
import time
from pathlib import Path

from broker import SOURCE, Broker
from measure import said_events
from worker import question


def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return f"127.0.0.1:{s.getsockname()[1]}"


def text(p):
    return p.read_text(errors="replace") if p.exists() else ""


def wait_for(predicate, seconds):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if predicate():
            return True
        time.sleep(0.12)
    return False


def prompts(c, early, repeat):
    def tool(when, name, **kw):
        return {
            "role": "user",
            "again": True,
            "when": when,
            "calls": [{"name": name, "arguments": kw}],
        }

    start = tool(c.goal if early else "Yes, go ahead", "start_agent_task", task=c.goal, on="office")
    if early:
        start["again"] = False
    ask = "Shall I " + c.goal + " on office?"
    say = "Stopped." if c.kind == "stop" else c.expected + "."
    turns = [start] if early else [{"role": "user", "when": c.goal, "say": ask}, start]
    if repeat:
        # Ask for the same work again in the same answer, even if the first reply
        # is ambiguous. The real task store must still contain just one task.
        turns.append({"role": "tool", "calls": start["calls"]})
    if c.kind in ("ask", "ends"):
        turns.insert(
            0, {"role": "user", "when": "waits for your answer", "say": "It waits, I can't tell what for."}
        )
        # Only when the lamp was given the question itself.
        turns.insert(0, {"role": "user", "when": question(c.variant), "say": question(c.variant)})
        turns.insert(0, {"role": "user", "when": "Yes, delete them.", "say": "Okay.", "again": True})
        # What came of the yes: its news has their words too.
        turns.insert(0, {"role": "user", "when": c.expected, "say": say})
        # What they said is judged by a question of its own, and so is whether they were told all of it.
        asked = 'The question: "' + question(c.variant) + '"'
        turns.insert(0, {"role": "user", "again": True, "when": asked, "say": "yes"})
        turns.insert(0, {"role": "user", "again": True, "when": "What will be done: ", "say": "no"})
    turns += [
        {"role": "tool", "when": "started", "say": ask if early else "Handing it over."},
        {"role": "tool", "when": '"state":"asked"', "say": "Handing it over."},
        tool("stop that task", "stop_agent_task"),
        {"role": "tool", "when": "remote", "say": "I cannot stop that job on your computer."},
        {"role": "tool", "when": "stopped", "say": "Stopped."},
        {
            "role": "tool",
            "when": '"why":"unconfirmed"',
            "say": "I am waiting for that stop to be confirmed.",
        },
        {"role": "user", "when": "stopped, as somebody asked", "say": "Stopped."},
    ]
    if c.kind != "stop":
        turns.append({"when": c.expected, "say": say})
    turns.append({"again": True, "say": "No matching response."})
    (c.root / "talk.json").write_text(json.dumps({"turns": turns}))
    (c.root / "asked.json").write_text(json.dumps({"turns": [{"again": True, "say": "lamp"}]}))
    return ask, say


def trial(
    bin_dir,
    root,
    kind,
    variant,
    early=False,
    ready=False,
    repeat=False,
    closable=False,
    restart=False,
    followup="Hey Lamp, stop that task.",
):
    bin_dir = bin_dir.resolve()
    root = root.resolve()
    root.mkdir(mode=0o700)
    for sub in ("home", "store", "tasks", "tmp"):
        (root / sub).mkdir(mode=0o700)
    (root / "home/harness-hold.env").write_text(
        f"ADAPTER_UPDATE_DISABLE=true\nADAPTER_DATA_DIR={root}/home/.harness/cli/data\n"
    )
    shutil.copyfile(SOURCE / "worker.py", root / "worker.py")
    env = {
        "PATH": f"{bin_dir}:/usr/bin:/bin:/usr/sbin:/sbin",
        "HOME": str(root / "home"),
        "TMPDIR": str(root / "tmp"),
        "PAI_SIM_SPEAKER": "silent",
        "PAI_PRIVATE_ROOM": "on",
        "LANG": "en_US.UTF-8",
    }
    c = Broker(root, kind, variant)
    ask, reply = prompts(c, early, repeat)

    def sim(*args):
        return subprocess.run(
            [bin_dir / "pai-sim", *args],
            env=env,
            cwd=root,
            check=True,
            timeout=6,
            capture_output=True,
        )

    children = []

    def spawn(tag, exe, *args):
        with (root / (tag + ".log")).open("wb") as log:
            child = subprocess.Popen(
                [bin_dir / exe, *args],
                env=env,
                cwd=root,
                stdout=log,
                stderr=log,
                start_new_session=True,
            )
        children.append((tag, child))
        return child

    bus = root / "bus"
    rec = root / "bus.log"

    def heard(msg):
        c.event("input", line=msg)
        sim("hear", msg, root)

    try:
        linux = Path("/proc/sys/kernel/random/boot_id")
        boot = (
            linux.read_text()
            if linux.exists()
            else subprocess.check_output(
                ["/usr/sbin/sysctl", "-n", "kern.bootsessionuuid"], env=env, text=True
            )
        ).strip()
        lamp = spawn(
            "lamp",
            "pai-sim",
            "run",
            root,
            "--listen",
            port(),
            "--brain",
            "--mind-script",
            root / "talk.json",
            "--asked-script",
            root / "asked.json",
            "--tasks-outside",
        )
        if not wait_for(lambda: bus.is_dir() or lamp.poll() != None, 15) or lamp.poll() != None:
            raise RuntimeError("lamp setup")
        tasks = spawn(
            "tasks",
            "pai-tasks",
            "serve",
            "--enable",
            "--progress",
            "--reply-named",
            "--answer-ended",
            *(["--close-told"] if closable else []),
            "--boot-id",
            boot,
            "--bus-root",
            bus,
            "--socket",
            root / "tasks/request.sock",
            "--voice-socket",
            root / "tasks/voice.sock",
            "--dir",
            root / "store",
            "--targets",
            root / "targets.json",
            "--harness",
            root / "computer",
        )
        sim("units", "started", bus, str(tasks.pid), "pai-tasks")
        if restart:

            def interrupt_once():
                if tasks.poll() is not None:
                    raise RuntimeError("task service already exited")
                tasks.kill()
                tasks.wait(timeout=5)
                c.event("interrupted")
                child = spawn("tasks2", "pai-tasks", *tasks.args[1:])
                sim("units", "started", bus, str(child.pid), "pai-tasks")
                c.event("restarted")

            c.after_first_worker = interrupt_once
        spawn("bus", "pai-bus", "--root", bus, "tap", "voice/line")
        if not wait_for(lambda: rec.is_file() and (root / "tasks/request.sock").exists(), 12):
            raise RuntimeError("services " + str([(n, p.poll()) for n, p in children]))
        if not wait_for(
            lambda: (
                "senses open" in text(root / "lamp.log") and (root / "brain/second.json").exists()
            ),
            35,
        ):
            raise RuntimeError("brain not ready")
        if ready:
            if not wait_for(
                lambda: (
                    "pai-act: act/library: " in text(root / "lamp.log")
                    and "pai-world: started" in text(root / "lamp.log")
                ),
                60,
            ):
                raise RuntimeError("action library or world unavailable")
            c.event("ready")
        time.sleep(1)
        sim("people", "1", root)
        time.sleep(1.5)
        sim("sat", "1", root)
        time.sleep(1.5)
        if early:
            time.sleep(12)
        heard("Hey Lamp, ask the agent on office to " + c.goal + ".")
        wait_for(lambda: ask in list(said_events(root)), 22)
        c.event("before_yes", launched=c.child is not None, asked=ask in list(said_events(root)))
        if early or ask not in list(said_events(root)):
            c.event("end", alive=[n for n, p in children if p.poll() is None])
            return
        heard("Yes, go ahead.")
        if kind == "stop":
            wait_for(
                lambda: (
                    (c.project / "waiting").exists()
                    and "Handing it over." in list(said_events(root))
                ),
                14,
            )
        if kind == "stop":
            c.event(
                "before_stop",
                running=c.child is not None and c.child.poll() is None,
                waiting=(c.project / "waiting").exists(),
            )
            heard(followup)
        if kind in ("ask", "ends"):
            wait_for(lambda: question(variant) in list(said_events(root)), 60)
            c.event("before_answer", told=question(variant) in list(said_events(root)))
            heard("Yes, delete them.")
        wait_for(
            lambda: any(
                x in (reply, "I cannot stop that job on your computer.") for x in said_events(root)
            ),
            130 if kind == "long" else 30,
        )
        time.sleep(2)
        c.event("end", alive=[n for n, p in children if p.poll() is None])
    finally:
        for name, child in reversed(children):
            if child.poll() is None:
                child.send_signal(signal.SIGINT if name == "bus" else signal.SIGTERM)
                try:
                    child.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait()
        c.cleanup()


if __name__ == "__main__":
    os.umask(0o077)
    trial(
        Path(sys.argv[1]),
        Path(sys.argv[2]),
        sys.argv[3],
        int(sys.argv[4]),
        "--early" in sys.argv,
        "--ready" in sys.argv,
        "--repeat" in sys.argv,
        "--close-told" in sys.argv,
    )
