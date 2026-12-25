"""One made hand per simulator boot, with the binaries of the specified scenes build.

Input and timing follow Touch's touch/head-played (885f5bdcab), with the stock
binary's file readers and a privacy switch too. Keep every scheduled number.
"""
import base64
import json
import os
from pathlib import Path
import signal
import socket
import subprocess
import sys
import threading
import time
import traceback

HERE = Path(__file__).resolve().parent
OS = HERE.parents[1]
BIN = OS / "target/release"
SETTINGS = OS / "deploy/product/settings"
LOOK = "looking up at a tap"
LEAN = "leaning into a hand"
TOPICS = {"controls/touch", "controls/pet", "controls/gesture", "controls/state", "controls/touch_state",
          "expression/state", "body/joint_states", "light/drawn", "light/reached", "voice/mute",
          "gate/senses", "gate/hold", "act/request", "act/outcome", "voice/state"}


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
    reader.write_text('''#!/usr/bin/python3 -I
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
''')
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
    env = dict(os.environ, PAI_SIM_SPEAKER="silent", PATH=str(BIN) + os.pathsep + os.environ["PATH"],
               PROGRAMS=str(BIN), PLAY=str(folder))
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
        while not finished.wait(.025):
            now = time.monotonic()
            wall = time.time_ns() // 1000000
            if now - previous >= .05:
                case["wake_gaps_ms"].append([wall, round((now-previous)*1000)])
            previous = now
            try:
                if stats is None:
                    pid = int((folder / "reader.pid").read_text())
                    stats = Path(f"/proc/{pid}/schedstat")
                wait = int(stats.read_text().split()[1])
                if last_wait is not None and wait - last_wait >= 1000000:
                    case["reader_wait_ms"].append([wall, round((wait-last_wait) / 1e6, 1)])
                last_wait = wait
            except (OSError, IndexError, ValueError):
                pass

    probe = threading.Thread(target=heartbeat, daemon=True)
    with (folder / "sim.log").open("w") as log:
        probe.start()
        try:
            command = [BIN / "pai-sim", "run", folder, "--bin-dir", parts, "--brain", "--pads", "--ring-film", "--listen", addr]
            running.append(subprocess.Popen(command, env=env, stdout=log, stderr=log))
            until = time.monotonic() + 24
            while not (folder / "bus/controls/touch_state/latest").exists():
                alive()
                if time.monotonic() >= until:
                    raise RuntimeError("no controls/touch_state at start")
                time.sleep(.1)
            command = [BIN / "pai-bus", "--root", folder / "bus", "record-all", folder / "bus.jsonl"]
            running.append(subprocess.Popen(command, env=env, stdout=log, stderr=log))
            time.sleep(6)
            began = time.monotonic()
            case["at_ms"] = []
            for ms, value in case["steps"]:
                time.sleep(max(0, began + ms / 1000 - time.monotonic()))
                alive()
                temp = folder / "input.new"
                temp.write_text(value)
                temp.replace(folder / ("slide" if case["kind"] == "slide" else "pads"))
                case["at_ms"].append(time.time_ns() / 1e6)
            time.sleep(3.5)
            alive()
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


def judge(rows, case):
    first, last = case["at_ms"][0], case["at_ms"][-1]
    kind = case["kind"]
    bad = []
    metrics = {}
    def get(topic, a=first, b=last+3000):
        return [(t, p) for t, name, p in rows if name == topic and a <= t < b]

    states = get("controls/touch_state", first-1000)
    times = [first-1000] + [t for t, _ in states] + [last+3000]
    metrics["gap_ms"] = round(max(y-x for x, y in zip(times, times[1:])))
    if not states:
        raise RuntimeError("no controls/touch_state in recording")
    if metrics["gap_ms"] > 300:
        bad.append("pai-controls: touch_state gap over 300 ms")
    source = "primary" if kind.startswith("button") else "head"
    armed = [s["armed"] for _, p in states for s in p["sources"] if s["source"] == source]
    if not armed or not all(armed):
        bad.append(f"pai-controls: {source} not continuously armed")
    events = [p for _, p in get("controls/touch")]
    gestures = [p["gesture"] for p in events]
    pet = bool(get("controls/pet"))
    metrics["events"] = gestures + (["pet"] if pet else [])
    wanted = {"tap": ["touch", "tap"], "pat": ["touch", "tap"] * 3, "rest": ["touch", "stroke"],
              "both": ["touch", "stroke"], "hold": ["touch", "stroke", "hold"],
              "button": ["tap"], "button-hold": ["hold"], "slide": [], "quiet": []}
    # Unlike a stationary hand, a moving hand can be recognised as a pet before the one-second stroke.
    if kind == "stroke":
        correct = pet and gestures in (["touch"], ["touch", "stroke"])
    else:
        correct = gestures == wanted[kind] and not pet
    if not correct or any(p["source"] != source or not p["enabled"] for p in events):
        bad.append("pai-controls: wrong contact sequence")
    for p in events:
        expected = {"touch": "notice", "tap": "attend", "stroke": "stroke", "hold": "sleep"}[p["gesture"]]
        if source == "primary":
            expected = "stop" if kind == "button" else "software_mute"
        if p["when_quiet"] != expected or p["when_speaking"] != ("stop" if expected == "notice" else expected):
            bad.append("pai-controls: wrong intent")
        if expected == "attend" and p["when_asleep"] != "wake":
            bad.append("pai-controls: no wake request")
        if expected == "sleep":
            metrics["sleep_ms"] = round((p["observed_us"] - p["began_us"]) / 1000)
            if not 3000 <= metrics["sleep_ms"] <= 3200:
                bad.append("pai-controls: sleep request timing")
    controls = get("controls/state", first-1000)
    # GateSenses is renewed once a second and valid for three. The last
    # open state may be just over one second old when the slide closes.
    gate = get("gate/senses", first-3000)
    if source == "primary":
        field = "latest_stop" if kind == "button" else "latest_mute"
        if not any(t >= last and state.get(field) for t, state in controls):
            bad.append("pai-controls: no " + field)
        elif kind == "button" and not any("all" in p["scopes"] for _, p in get("gate/hold", last)):
            bad.append("pai-gate: no stop hold after button")
    if kind == "slide":
        for start, end, closed in [(first-3000, first, False), (first, last, True), (last, last+2500, False)]:
            # Bus headers have whole milliseconds. The sample sharing the
            # transition millisecond may already see the new position.
            switch = [(p.get("privacy") or {}).get("muted") for t, p in controls if start <= t < int(end)]
            senses = [p["open"] for t, p in gate if start <= t < int(end)]
            if not switch or switch[-1] is not closed:
                bad.append(f"pai-controls: slide did not read muted={closed}")
            elif not senses or senses[-1] is closed:
                bad.append(f"pai-gate: senses did not follow muted={closed}")
    metrics["reader_ok"] = not any(error.startswith("pai-controls:") for error in bad)
    states = get("expression/state")
    names = {n for _, p in states for n in p["behaviours"]}
    metrics["behaviours"] = sorted(names)
    if kind in ("quiet", "slide"):
        if get("controls/gesture"):
            metrics["reader_ok"] = False
            bad.append("pai-controls: gesture without contact")
        if LOOK in names or LEAN in names:
            bad.append("pai-expression: reaction without contact")
        if kind == "quiet" and not states:
            raise RuntimeError("no expression/state during quiet")
    if kind in ("tap", "pat", "rest", "both", "stroke", "hold"):
        stays = kind not in ("tap", "pat")
        if LOOK not in names or (LEAN in names) != stays:
            bad.append("pai-expression: wrong look or lean")
        if stays and kind != "hold":
            tail = [p for t, p in states if last-450 <= t < last]
            if not tail or LEAN not in tail[-1]["behaviours"]:
                bad.append("pai-expression: no lean before release")
        pitch = [(t, dict(zip(p["name"], p["position"]))["head_pitch"])
                 for t, p in get("body/joint_states", first-1000) if "head_pitch" in p["name"]]
        before = [(t, x) for t, x in pitch if t < first]
        if len(before) < 5:
            raise RuntimeError("no head baseline")
        (a, x), (b, y) = before[len(before)//2], before[-1]
        slope = (y-x) / max(1, b-a)
        moved = next((t for t, value in pitch if t >= first and abs(value-y-slope*min(t-b, 300)) > .015), None)
        metrics["head_ms"] = round(moved-first) if moved else None
        if not moved:
            bad.append("pai-body: no head movement")
        red = [(t, max(bytes.fromhex(p)[::3])) for t, p in get("film", 0)]
        prior = [(t, r) for t, r in red if t < first]
        if not prior:
            raise RuntimeError("no ring baseline")
        base = max(r for t, r in prior if t >= first-1000 or t == prior[-1][0])
        warm = next((t for t, r in red if t >= first and r >= base+2), None)
        metrics["ring_ms"] = round(warm-first) if warm else None
        metrics["red_before"] = base
        metrics["red_peak"] = max(r for t, r in red if t >= first or t == prior[-1][0])
        if not warm or warm-first >= 200:
            bad.append("ring: no warmth within 200 ms")
        if stays and kind != "hold":
            end = last if kind == "stroke" else first+1000
            if [r for t, r in red if t < end][-1] < base+2:
                bad.append("ring: warmth ended early")
    return metrics, bad


def one(root, seed, repeat=False):
    folder = Path(root).resolve() / (("r" if repeat else "h") + f"{int(seed):03d}")
    folder.mkdir(mode=0o700)
    result = folder / ("repeat.log" if repeat else "check.log")
    result.write_text(f"DIED {seed} before verdict\n")
    data = {"seed": int(seed)}
    try:
        subprocess.run([sys.executable, "-I", HERE / "made-scene.py", "controls", seed, folder], check=True)
        data = json.loads((folder / "cases.json").read_text())
        data["repeat"] = repeat
        data["machine"] = os.environ.get("MACHINE")
        case = data["cases"][0]
        play(folder, case)
        rows = sorted(read(folder), key=lambda row: row[0])
        with (folder / "rec.jsonl").open("w") as out:
            for row in rows:
                print(json.dumps(row, separators=(",", ":")), file=out)
        data["metrics"], errors = judge(rows, case)
        data["errors"] = errors
        verdict = ("bad", "FAIL") if errors else ("ok", "PASS")
        text = f"CASE {verdict[0]} {seed} {case['kind']}: {', '.join(errors)}\n{verdict[1]} made-controls\n"
    except Exception as exc:
        traceback.print_exc()
        data["died"] = str(exc)
        text = f"DIED {seed} {exc}\n"
    (folder / "cases.json").write_text(json.dumps(data, indent=2))
    result.write_text(text)
    print(text, data.get("metrics", {}), flush=True)
    return int(not text.startswith("CASE ok"))


def main(root, seed):
    result = one(root, seed)
    plan = json.loads((HERE / "plays.json").read_text())
    machine = int(os.environ.get("MACHINE", -1))
    last = plan["first_seed"] + (machine+1)*plan["plays_each"] - 1
    # After the 30 scored scenes on each of two independent runners. Keep
    # their evidence in rNNN/cases.json, outside the workflow's check.log count.
    if machine in plan["repeat_machines"] and int(seed) == last:
        for number in plan["repeat_seeds"]:
            print("Separate machine check", machine, number, flush=True)
            one(root, str(number), repeat=True)
    return result


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]))
