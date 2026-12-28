"""Test only the duplicate-timer receipt between pai-schedule and pai-mind.

Run from os with a prebuilt sim-paths kit. Synthetic model, no external services.
"""
import base64
import json
from pathlib import Path
import runpy
import subprocess
import tempfile

HERE = Path("tools/brain-v3-acceptance").resolve()
RUN = runpy.run_path(str(HERE / "run-scene.py"))
TOPICS = ("schedule/next",)


def prepare(root):
    turns = []
    for when, seconds in [("ten minutes", 600), ("five minutes", 300)]:
        calls = [dict(name="set_timer", arguments=dict(seconds=seconds, text="tea"))]
        turns.append(dict(role="user", when=when, first_ms=200, say="Okay.", calls=calls))
    turns.append(dict(role="tool", say="Two tea timers are running."))
    (root / "calls.json").write_text(json.dumps(dict(model="lamp-mind", turns=turns)))
    (root / "calls.scene").write_text("""1 arrive
2 sit
6 say Hey Lamp, set a tea timer for ten minutes.
17 say Hey Lamp, set another tea timer for five minutes.
30 end
""")


def play(root, kit):
    prepare(root)
    env = dict(HOME=str(root), PATH=f"{kit}:/usr/bin:/bin:/usr/sbin:/sbin",
               PAI_SIM_SPEAKER="silent", TMPDIR=str(root), LANG="en_US.UTF-8")
    procs = RUN["Pids"](str(root))
    sim = kit / "pai-sim"
    subprocess.run([sim, "scene-clock", root], env=env, check=True)
    kit_port, listen, mind = RUN["free_ports"](3)

    def start(name, cmd, wait):
        p = RUN["start"](procs, name, cmd, name + ".log", env, str(root))
        RUN["wait_alive"](p, wait, name, str(root), name + ".log")
        return p

    try:
        lamp = start("lamp", [sim, "run", root, "--bin-dir", kit, f"--kit={kit_port}",
                     "--listen", f"127.0.0.1:{listen}", "--mind-listen", f"127.0.0.1:{mind}",
                     "--full", "--brain",
                     "--mind-script", root / "calls.json", "--thought-script",
                     HERE.parents[1] / "crates/model-standin/scripts/stream.json"], 12)
        recorder = start("bus", [kit / "pai-bus", "--root", root / "bus",
                         "--clock-file", root / "scene-clock", "--boot-id", "pai-sim-scene",
                         "record", root / "events", *TOPICS, "--max-mb", "8"], 1)
        with (root / "scene.log").open("w") as log:
            subprocess.run([sim, "scene", root / "calls.scene", root, "--speed", "1"],
                           stdout=log, stderr=subprocess.STDOUT, check=True, env=env, timeout=210)
        RUN["wait_alive"](recorder, 1, "bus", str(root), "bus.log")
        RUN["wait_alive"](lamp, 0, "lamp", str(root), "lamp.log")
    finally:
        procs.stop("bus")
        procs.stop_all()


def read(root):
    for topic in TOPICS:
        path = root / "events" / (topic.replace("/", "_") + ".jsonl")
        with path.open() as records:
            for line in records:
                row = json.loads(line)
                if "header" in row:
                    yield topic, row["header"]["at_us"], json.loads(base64.b64decode(row["payload_b64"]))


def new_folder():
    parent = Path.home() / ".p"
    parent.mkdir(exist_ok=True, mode=0o700)
    return Path(tempfile.mkdtemp(dir=parent, prefix="tc-"))


root = new_folder()
play(root, Path("target/release").resolve())
sets = []
for _, _, row in read(root):
    timers = {e["id"]: (e["due_unix_ms"] - e["set_unix_ms"]) // 1000
              for e in row["items"] if e["text"] == "tea" and e["kind"] == "timer"}
    if timers and (not sets or timers != sets[-1]):
        sets.append(timers)
print("Tea timers by id and seconds", sets)
check = runpy.run_path(str(HERE / "check.py"))
asks = map(json.loads, (root / "brain/model.asked.jsonl").read_text().splitlines())
talks = [r.get("body", r)["messages"] for r in check["talk_requests"](asks)]
print("Last roles", [m[-1]["role"] for m in talks])
assert len(sets) == 2 and list(sets[0].values()) == [600] and sorted(sets[1].values()) == [300, 600]
assert sets[0].items() <= sets[1].items()
assert [m[-1]["role"] for m in talks] == ["user", "user", "tool"]
receipt = talks[-1][-1]["content"]
print("Synthetic follow-up receipt", receipt[:800])
assert "tell_them" in receipt and "two timers" in receipt and "still_running" in receipt
