"""Real pads and privacy readers over a virtual lamp. One short press and a full slide cycle per play."""

import base64
import json
import os
import runpy
import signal
import socket
import subprocess
import sys
import threading
import time
import traceback
from pathlib import Path
from random import Random

HERE = Path(__file__).resolve().parent
OS = HERE.parents[1]
judge = runpy.run_path(str(HERE / "controls-check.py"))["judge"]
BIN = Path(os.environ.get("CONTROL_BIN", OS / "target/release"))
SETTINGS = OS / "deploy/product/settings"
TOPICS = {
    "controls/touch",
    "controls/gesture",
    "controls/state",
    "controls/touch_state",
    "gate/senses",
    "gate/muted",
    "gate/hold",
    "act/request",
    "act/progress",
    "act/turns",
    "robot/outcome",
    "body/now",
    "light/show",
    "light/drawn",
    "light/mark_drawn",
    "voice/line",
    "voice/privacy",
    "voice/said",
    "voice/state",
    "voice/heard",
    "hearing/turn",
    "hearing/line",
    "call/verdict",
    "world/events",
    "expression/state",
}


def prepare(folder):
    # Retain the sim's own boot, bus, process identity and teardown. Only supply
    # test inputs to its controls launch. No reset pin on the runner.
    pins = json.loads((SETTINGS / "controls-pins.json").read_text())
    pins.pop("reset", None)
    (folder / "pins.json").write_text(json.dumps(pins))
    (folder / "slide").write_text("open")
    parts = folder / "parts"
    parts.mkdir()
    for part in BIN.iterdir():
        if part.name != "pai-controls":
            (parts / part.name).symlink_to(part)
    reader = parts / "pai-controls"
    # --pads supplies the product config and touch reader. The simulator
    # omits privacy from its generated pins. Retain our original physical
    # slide input on every replay, including those without a slide movement.
    reader.write_text("""#!/usr/bin/python3 -I
import os, sys
args = sys.argv[1:]
assert "--touch-from" in args and "--touch" in args
args[args.index("--pins") + 1] = os.environ["PLAY"] + "/pins.json"
args.extend(["--privacy-from", os.environ["PLAY"] + "/slide"])
os.environ["PAI_PRIVACY_CONTROLS"] = "on"
with open(os.environ["PLAY"] + "/reader.pid", "w") as f:
    print(os.getpid(), file=f)
program = os.environ["PROGRAMS"] + "/pai-controls"
os.execv(program, [program, *args])
""")
    reader.chmod(0o700)
    return parts


def stop(proc):
    if proc.poll() is None:
        proc.send_signal(signal.SIGINT)
        try:
            proc.wait(8)
        except subprocess.TimeoutExpired:
            proc.terminate()
            proc.wait(5)


def play(folder, case):
    parts = prepare(folder)
    kind = case["kind"]
    draw = Random(case["seed"])
    script = folder / "model.json"
    script.write_text(
        json.dumps(
            {
                "model": "lamp-mind",
                "turns": [
                    {"when": "529", "first_ms": 220, "say": "[dance_529] Here I go.", "again": True},
                    {
                        "when": "garden",
                        "first_ms": 220,
                        "again": True,
                        "say": "The garden was very quiet that afternoon. The old dog lay under the apple tree beside the path, watching a small bird carry one twig at a time to her nest.",
                    },
                    {"again": True, "first_ms": 220, "say": "Okay."},
                ],
            }
        )
    )

    def write(dest, value, edge=None):
        tmp = folder / "input.new"
        tmp.write_text(value)
        if edge is not None:
            stamp(edge)
        tmp.replace(folder / dest)
        if edge is not None:
            case.setdefault("write_ms", {})[edge] = round(time.time_ns() / 1e6 - case["at_ms"][edge], 3)

    def begin_line():
        # The unfinished, wordless first message of the simulator's speak
        # scene, delivered on the host clock so pai-controls remains real.
        subprocess.run(
            [
                BIN / "pai-bus",
                "--root",
                folder / "bus",
                "pub",
                "voice/heard",
                "event",
                json.dumps({"text": "", "finished": False}),
                "--type",
                "pai_msgs/Speech",
            ],
            stdout=log,
            stderr=log,
            check=True,
        )

    def stamp(key):
        case["at_ms"][key] = time.time_ns() / 1e6

    env = dict(
        os.environ,
        PAI_SIM_SPEAKER="silent",
        PATH=str(BIN) + os.pathsep + os.environ["PATH"],
        PROGRAMS=str(BIN),
        PLAY=str(folder),
    )
    env.pop("XDG_RUNTIME_DIR", None)
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        addr = "127.0.0.1:" + str(sock.getsockname()[1])
    running = []

    def alive():
        for proc in running:
            if proc.poll() is not None:
                raise RuntimeError(f"{proc.args[0].name} exited {proc.returncode}")

    # Independent of the lamp, record scheduling gaps of the input player.
    # Host timing is diagnostic only. It cannot rescue a failed verdict.
    finished = threading.Event()
    case["wake_gaps_ms"] = []
    case["reader_wait_ms"] = []

    def heartbeat():
        # Linux schedstat field 2 records time runnable but waiting for a CPU.
        # Only observe the reader which this simulator started.
        previous = time.monotonic()
        stats = last_wait = None
        while not finished.wait(0.025):
            now = time.monotonic()
            wall = time.time_ns() // 1000000
            if now - previous >= 0.05:
                case["wake_gaps_ms"].append([wall, round((now - previous) * 1000)])
            previous = now
            try:
                if stats is None:
                    pid = int((folder / "reader.pid").read_text())
                    stats = Path(f"/proc/{pid}/schedstat")
                wait = int(stats.read_text().split()[1])
                if last_wait is not None and wait - last_wait >= 1000000:
                    case["reader_wait_ms"].append([wall, round((wait - last_wait) / 1e6, 1)])
                last_wait = wait
            except (OSError, IndexError, ValueError):
                pass

    probe = threading.Thread(target=heartbeat, daemon=True)
    with (folder / "sim.log").open("w") as log:
        probe.start()
        try:
            command = [
                BIN / "pai-sim",
                "run",
                folder,
                "--bin-dir",
                parts,
                "--brain",
                "--mind-script",
                script,
                "--pads",
                "--ring-film",
                "--listen",
                addr,
            ]
            running.append(subprocess.Popen(command, env=env, stdout=log, stderr=log))
            until = time.monotonic() + 24
            while not (folder / "bus/controls/touch_state/latest").exists():
                alive()
                if time.monotonic() >= until:
                    raise RuntimeError("no controls/touch_state at start")
                time.sleep(0.1)
            command = [BIN / "pai-bus", "--root", folder / "bus", "record-all", folder / "bus.jsonl"]
            running.append(subprocess.Popen(command, env=env, stdout=log, stderr=log))
            time.sleep(5)
            case["at_ms"] = {}
            stamp("begin")
            if kind == "speaking":
                write("hear", "Hey Lamp, tell me about the garden.")
            if kind == "dancing":
                write("hear", "Hey Lamp, do the 529 dance.")
            if kind == "talking":
                begin_line()
            time.sleep(
                draw.uniform(
                    *{"speaking": (3.0, 3.6), "dancing": (5.5, 6.2), "resting": (2, 3), "talking": (0.45, 0.8)}[
                        kind
                    ]
                )
            )
            alive()
            write("slide", "closed", "shut")
            time.sleep(0.7)
            if kind == "talking":
                # Finish the sentence begun when the slide was open. Test the
                # stand-in's handling of a late transcript, never a live microphone.
                write("hear", "Hey Lamp, is the sky orange?")
                stamp("late")
            time.sleep(draw.uniform(1.15, 1.5))
            write("slide", "open", "open")
            time.sleep(draw.uniform(2.0, 2.5))
            stamp("again")
            if kind == "speaking":
                # The slide already cut the first reply. Ask for a fresh one
                # before pressing so that both interruptions are real.
                write("hear", "Hey Lamp, tell me another story about the garden.")
                time.sleep(draw.uniform(2.8, 3.3))
            if kind == "talking":
                begin_line()
                time.sleep(draw.uniform(0.4, 0.7))
            alive()
            write("pads", "primary", "down")
            time.sleep(draw.uniform(0.20, 0.43))
            write("pads", "none", "up")
            if kind == "talking":
                time.sleep(0.55)
                write("hear", "Hey Lamp, can you hear the last words of this sentence?")
                stamp("finish")
            time.sleep(4.5)
            alive()
            stamp("end")
        finally:
            finished.set()
            probe.join()
            for proc in reversed(running):
                stop(proc)


def read(folder):
    # Keep the relevant bus messages and the ring film on one wall clock.
    with (folder / "bus.jsonl").open() as raw:
        for line in raw:
            entry = json.loads(line)
            h = entry.get("header") or {}
            if h.get("topic") in TOPICS and "payload_b64" in entry:
                yield h["at_unix_ms"], h["topic"], json.loads(base64.b64decode(entry["payload_b64"]) or b"null")
    with (folder / "ring-film.jsonl").open() as film:
        for frame in map(json.loads, film):
            yield frame["at_unix_ms"], "film", frame["pixels"]


def one(root, seed):
    case = {"seed": seed, "kind": ["speaking", "dancing", "resting", "talking"][(seed - 1) % 4]}
    folder = Path(root).resolve() / f"c{seed:03}"
    folder.mkdir(mode=0o700)
    print(folder, case, flush=True)
    (folder / "check.log").write_text(f"DIED {seed} before verdict\n")
    try:
        play(folder, case)
        rows = sorted(read(folder), key=lambda row: row[0])
        with (folder / "rec.jsonl").open("w") as out:
            for row in rows:
                print(json.dumps(row, separators=(",", ":")), file=out)
        judge(rows, case)
        case["metrics"]["worst_write_ms"] = max(case["write_ms"].values())
        errors = case["errors"]
        label, result = ("bad", "FAIL") if errors else ("ok", "PASS")
        detail = ", ".join(errors) if errors else "both controls felt and respected"
        text = f"CASE {label} {case['kind']} | {seed}: {detail}\n{result} made-controls\n"
    except Exception as exc:  # noqa: BLE001 - preserve every failed seed and its traceback
        traceback.print_exc()
        case["died"] = str(exc)
        text = f"DIED {seed} {exc}\n"
    (folder / "cases.json").write_text(json.dumps(case, indent=1))
    (folder / "check.log").write_text(text)
    print(
        text,
        "METRICS",
        json.dumps(
            {"seed": seed, "kind": case["kind"], "errors": case.get("errors"), "metrics": case.get("metrics")}
        ),
        flush=True,
    )


if __name__ == "__main__":
    for seed in sys.argv[2:]:
        one(sys.argv[1], int(seed))
