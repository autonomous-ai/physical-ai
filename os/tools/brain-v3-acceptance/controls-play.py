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
    "ears/level",
    "ears/sudden",
    "ears/classes",
    "hearing/turn",
    "hearing/line",
    "call/verdict",
    "world/events",
    "expression/state",
}


def stop(proc):
    if proc.poll() is None:
        proc.send_signal(signal.SIGINT)
        try:
            proc.wait(8)
        except subprocess.TimeoutExpired:
            proc.terminate()
            proc.wait(5)


def play(folder, case):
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

    def heartbeat():
        previous = time.monotonic()
        while not finished.wait(0.025):
            now = time.monotonic()
            wall = time.time_ns() // 1000000
            if now - previous >= 0.05:
                case["wake_gaps_ms"].append([wall, round((now - previous) * 1000)])
            previous = now
    probe = threading.Thread(target=heartbeat, daemon=True)
    with (folder / "sim.log").open("w") as log:
        probe.start()
        try:
            command = [
                BIN / "pai-sim",
                "run",
                folder,
                "--bin-dir",
                BIN,
                "--brain",
                "--mind-script",
                script,
                "--slide",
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
            # On every play, deliver a recognisable phrase and two non-verbal sounds.
            # For the person mid-sentence this also tests the late transcript.
            write("hear", "Hey Lamp, is the sky orange?", "late")
            write("sound", "door")
            write("clap", "clap\n")
            time.sleep(draw.uniform(1.15, 1.5))
            case["pending"] = [f for f in ("hear", "sound", "clap") if (folder / f).exists()]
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
            # Only after the original button observation period. A fresh utterance
            # must go through both the stand-in microphone and the hearing handoff.
            write("hear", "Hey Lamp, are you there?", "probe")
            time.sleep(3.5)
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
        errors = case["metrics"]["slide_errors"]
        label, result = ("bad", "FAIL") if errors else ("ok", "PASS")
        detail = ", ".join(errors) if errors else "privacy sign held, muted input blocked, fresh words heard"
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
