"""One play on the real-time virtual lamp. No synthetic joint, hand or posture messages."""

import json
import os
import runpy
import subprocess
import sys
import time
from pathlib import Path

here = Path(__file__).resolve().parent
runner = runpy.run_path(str(here / "run-scene.py"))
release = here.parents[1] / "target/release"
sim = str(release / "pai-sim")
bus = str(release / "pai-bus")
seed = int(sys.argv[1])
n, kind = divmod(seed - 1, 3)
label = ("aside", "dance", "push")[kind]
folder = Path(runner["make_folder"](os.path.expanduser("~/.p"), "posture"))
env = runner["child_environment"](str(release))
pids = runner["Pids"](str(folder))


def begin(name, args):
    return runner["start"](pids, name, args, name + ".log", env, str(folder))


case = {"seed": seed, "kind": label}
script = []
if label == "aside":
    case["move"] = "aim_left" if n % 2 == 0 else "aim_right"
    script = ["--tasks", "--tasks-for", "60", "--mind-script", runner["SKILL_LOOK"][-1]]
elif label == "dance":
    case["move"] = ("dance_body_wave", "dance_529")[n % 2]
    model = {
        "model": "lamp-mind",
        "turns": [
            {
                "when": "dance",
                "first_ms": 300,
                "say": "[" + case["move"] + "] Here I go.",
            },
            {"again": True, "say": "Okay."},
        ],
    }
    (folder / "dance.json").write_text(json.dumps(model))
    script = ["--mind-script", str(folder / "dance.json")]


def stamp(name):
    case[name + "_us"] = time.monotonic_ns() // 1000
    (folder / "cases.json").write_text(json.dumps(case, indent=2) + "\n")


def stimulus(*what):
    subprocess.run([sim, *what, folder], check=True, env=env, timeout=5)


try:
    (port,) = runner["free_ports"](1)
    lamp = begin(
        "sim", [sim, "run", folder, "--brain", "--listen", f"127.0.0.1:{port}", *script]
    )
    runner["wait_alive"](lamp, 8, "lamp", str(folder), "sim.log")
    record = begin(
        "rec",
        [
            bus,
            "--root",
            folder / "bus",
            "record-all",
            "--max-mb",
            "320",
            folder / "rec.jsonl",
        ],
    )
    runner["wait_alive"](record, 1.2, "recorder", str(folder), "rec.log")
    stamp("arrive")
    stimulus("people", "1")
    if label == "aside":
        agent = begin(
            "agent",
            [sys.executable, "-I", here / "skill-moves.py", folder, bus, case["move"]],
        )
        subprocess.run(
            [sim, "units", "started", folder / "bus", str(agent.pid), "pai-control"],
            check=True,
            env=env,
        )
    time.sleep(9 + n * 0.21)
    stamp("ask")
    if label == "push":
        stimulus("push")
    else:
        stimulus(
            "hear",
            "Hey Lamp, can you look for my keys?"
            if label == "aside"
            else "Hey Lamp, do a dance.",
        )
    time.sleep(11 if label == "push" else 21)
    stamp("finish")
    assert lamp.poll() is None and record.poll() is None
finally:
    for name in ("agent", "rec", "sim"):
        pids.stop(name)
    pids.stop_all()
if (here / "measure-posture.py").exists():
    subprocess.run(
        [sys.executable, "-I", here / "measure-posture.py", folder], check=True
    )
