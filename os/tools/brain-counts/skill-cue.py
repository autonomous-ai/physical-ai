#!/usr/bin/env python3
"""Play the documented backstage cue on a fresh virtual lamp without a model key."""
import argparse
import base64
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import tempfile

OS = Path(__file__).resolve().parents[2]
trial = runpy.run_path(str(OS / "tools/brain-v3-acceptance/run-scene.py"))


def build():
    # Use the same packages and caller names as the other Brain v3 scenes.
    binary = (OS / os.environ.get("CARGO_TARGET_DIR", "target") / "debug").resolve()
    command, _ = trial["build_commands"](str(binary))
    command.remove("--release")
    subprocess.run(command, cwd=OS, check=True)
    return binary


def play(binary, cue, model, scene):
    folder = Path(tempfile.mkdtemp(dir=Path.home(), prefix="cue."))
    print("Trial folder", folder, flush=True)
    if len(os.fsencode(folder)) > trial["LONGEST_FOLDER"]:
        raise SystemExit("Use a shorter private home path for the virtual lamp's sockets.")
    shutil.copytree(cue, folder / "skills" / cue.name)
    env = trial["child_environment"](str(binary))
    pids = trial["Pids"](str(folder))
    subprocess.run(["pai-sim", "scene-clock", folder, "--at-last", "10:00"], env=env, check=True)
    kit, port = trial["free_ports"](2)
    recording = folder / "rec.jsonl"
    try:
        lamp = trial["start"](pids, "lamp", [
            "pai-sim", "run", folder, f"--kit={kit}", "--listen", f"127.0.0.1:{port}",
            "--full", "--brain", "--mind-script", model,
        ], "sim.log", env, folder)
        trial["wait_alive"](lamp, 20, "lamp", folder, "sim.log")
        recorder = trial["start"](pids, "recorder", [
            "pai-bus", "--root", folder / "bus", "--clock-file", folder / "scene-clock",
            "--boot-id", "pai-sim-scene", "record-all", "--max-mb", "700", recording,
        ], "rec.log", env, folder)
        trial["wait_alive"](recorder, 3, "recorder", folder, "rec.log")
        if not recording.is_file():
            raise SystemExit("Recorder did not start. See rec.log.")
        subprocess.run(["pai-sim", "scene", scene, folder, "--speed", "1"],
                       env=env, check=True, timeout=90)
    finally:
        pids.stop_all()
    return recording


def report(path):
    """Show requests and actual ring changes separately. The conversation can win the ring."""
    print("Recording", path)
    events = []
    topics = {"skills/events", "light/request", "light/reached", "light/drawn"}
    with path.open() as stream:
        for line in stream:
            row = json.loads(line)
            header = row.get("header", {})
            topic = header.get("topic")
            if topic in topics:
                body = json.loads(base64.b64decode(row["payload_b64"]))
                events.append((header["at_us"], topic, body))
    previous = start = None
    requested = reached = done = False
    for at, topic, body in sorted(events, key=lambda event: event[0]):
        if start is None:
            start = at
        if topic == "skills/events":
            if body.get("skill") != "scene-cue":
                continue
            message = body["stage"]
            done |= message == "done"
        elif topic == "light/drawn":
            if body == previous:
                continue
            previous = body
            message = colour(body)
        elif topic == "light/request":
            if body["claim"]["source"] != "skill:scene-cue":
                continue
            requested |= bool(body.get("id"))
            message = "cue asks for " + colour(body["light"]) if body.get("id") else "cue releases"
        else:
            if body["source"] != "skill:scene-cue":
                continue
            reached = True
            message = "cue reached " + colour(body["light"])
        print(f"{(at - start) / 1e6:6.3f}s  {topic:15} {message}")
    if not (requested and reached and done):
        raise SystemExit("Incomplete cue. Check skills.log, sim.log and rec.log in the trial folder.")


def colour(light):
    return f"{light.get('colour')} {light.get('level')}" if light.get("on") else "off"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cue", type=Path)
    parser.add_argument("model", type=Path)
    parser.add_argument("scene", type=Path)
    args = parser.parse_args()
    if args.cue.name != "scene-cue" or not (args.cue / "skill.toml").is_file():
        parser.error("pass the scene-cue folder from skills/README.md")
    binary = build()
    report(play(binary, args.cue.resolve(), args.model.resolve(), args.scene.resolve()))


if __name__ == "__main__":
    main()
