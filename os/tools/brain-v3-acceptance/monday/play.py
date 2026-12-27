"""Play a single Monday encounter on an isolated Mac virtual lamp."""

import json
import os
import socket
import subprocess as sp
import sys
import tempfile
import time
from pathlib import Path as P

base = P.cwd()
bin = P(sys.argv[1]).resolve()
sim = bin / "pai-sim"
kind = sys.argv[2]
os.umask(0o077)
root = P(tempfile.mkdtemp(prefix="mm-", dir=P.home())) / "l"
root.mkdir()
print(kind, root, flush=True)
env = {
    "HOME": str(root),
    "PATH": f"{bin}:/usr/bin:/bin:/usr/sbin:/sbin",
    "LANG": "en_US.UTF-8",
    "PAI_SIM_SPEAKER": "silent",
    "TMPDIR": str(root),
}
ports = set()
while len(ports) < 3:
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        ports.add(str(sock.getsockname()[1]))
kit, listen, mind = ports
children = []


def run(name, argv):
    with (root / name).open("wb") as out:
        proc = sp.Popen(
            argv, cwd=root, env=env, stdin=sp.DEVNULL, stdout=out, stderr=sp.STDOUT
        )
    children.append(proc)
    return proc


story = "The little boat left the harbour at dawn. A red kite flew above the water. The wind carried the kite over the trees and across the hills. At last a girl caught the string and brought the kite home."


def call(value):
    return [{"name": "set_setting", "arguments": {"name": "volume", "value": value}}]


turns = [
    {
        "role": "user",
        "when": "set your light to four",
        "calls": [{"name": "light", "arguments": {"to": "4"}}],
    },
    {
        "role": "user",
        "when": "timer for ten minutes and the light down",
        "calls": [
            {"name": "set_timer", "arguments": {"seconds": 600, "text": "timer"}},
            {"name": "light", "arguments": {"to": "dimmer"}},
        ],
    },
    {
        "role": "user",
        "first": "knock",
        "when": "What was that?",
        "say": "I heard a knock.",
    },
    {
        "role": "user",
        "first": "a sudden sound",
        "when": "What was that?",
        "say": "I heard a sudden sound.",
    },
    {"role": "user", "when": "What was that?", "say": "I'm not sure."},
    {
        "role": "user",
        "first": "red box",
        "when": "What is new on the desk?",
        "say": "A red box.",
    },
    {"role": "user", "when": "What is new on the desk?", "say": "I'm not sure."},
    {"when": "again, first or nothing", "say": "first"},
    {"when": "cut off in the middle of an answer", "say": "yes"},
    {"when": "Do they now count on", "say": "no"},
    {"when": "Heard of the lamp's words", "say": "no"},
    {"role": "tool", "when": '"state":"done"', "say": "Done."},
    {"role": "tool", "when": '"state":"started"', "say": "I'll look."},
    {"role": "tool", "say": "I could not do that."},
    {"role": "user", "when": "tell me a story", "say": story},
    {"role": "user", "when": "louder", "calls": call("louder")},
    {"role": "user", "when": "turn your voice up", "calls": call("louder")},
    {"role": "user", "when": "a little softer", "calls": call("quieter")},
    {"when": "opens at nine", "say": "It opens at nine."},
    {
        "role": "user",
        "when": "Harbour Museum",
        "calls": [
            {"name": "web_search", "arguments": {"query": "Harbour Museum hours"}}
        ],
    },
    {"when": "remind me", "say": "What should I remind you to do?"},
    {"say": "Okay."},
]
for t in turns:
    t.update(again=True, first_ms=200, every_ms=10)
(root / "mind.json").write_text(json.dumps({"model": "lamp-mind", "turns": turns}))
asked = [
    {"when": "again, first or nothing", "say": "first"},
    {"when": "cut off in the middle of an answer", "say": "yes"},
    {"first": "You said middle a moment ago", "when": "two", "say": "wait"},
    {"first": "You said middle a moment ago", "say": "ask"},
    {"first": "a room has just paused", "say": "middle"},
    {"when": "Do they now count on", "say": "no"},
    {"say": "lamp"},
]
for t in asked:
    t.update(again=True, first_ms=200, every_ms=10)
(root / "asked.json").write_text(json.dumps({"model": "lamp-asked", "turns": asked}))
events = ["1 camera open", "2 arrive", "3 sit", "4 known p-00000000000000a1"] + {
    "story": ["7 say Hey Lamp, tell me a story.", "12 say louder", "38 end"],
    "soft": ["7 say Hey Lamp, turn your voice up.", "13 say a little softer", "22 end"],
    "find": [
        "5 speak 7 Hey Lamp, look up the Harbour Museum opening time.",
        "10 leave",
        "22 arrive",
        "23 known p-00000000000000a1",
        "37 end",
    ],
    "um": ["5 talk 7", "23 end"],
    "both": [
        "6 say Hey Lamp, set your light to four.",
        "16 say Hey Lamp, timer for ten minutes and the light down.",
        "36 end",
    ],
    "box": ["22 say Hey Lamp, what is new on the desk?", "33 end"],
    "knock": ["8 knock", "10 say Hey Lamp, what was that?", "23 end"],
    "phone": ["7 say Hey Lamp, tell me a story.", "32 end"],
}[kind]
if kind == "box":
    events = events[1:]  # use the two-frame camera in extra.rs, not the fixed test card
(root / "test.scene").write_text("\n".join(events) + "\n")
sp.run([sim, "scene-clock", root], env=env, cwd=root, check=True)
topics = [
    "call/pause",
    "eyes/known",
    "hearing/turn",
    "world/state",
    "hearing/line",
    "name/heard",
    "call/verdict",
    "voice/line",
    "voice/state",
    "voice/phrase",
    "voice/progress",
    "speaker/volume",
    "act/progress",
    "mind/decision",
    "talk/state",
    "world/events",
    "thought/step",
    "light/reached",
    "light/state",
    "light/drawn",
    "schedule/next",
    "schedule/due",
    "ears/classes",
    "ears/sudden",
]
server = None
exe_dir = bin
if kind == "box":
    from desk import desk_model

    script = base / "os/crates/model-standin/scripts/stream.json"
    server, exe_dir = desk_model(
        root, bin, json.loads(script.read_text())["turns"][0]["say"]
    )
try:
    lamp = run(
        "lamp.log",
        [
            sim,
            "run",
            root,
            "--bin-dir",
            exe_dir,
            "--kit=" + kit,
            "--listen",
            "127.0.0.1:" + listen,
            "--full",
            "--brain",
            "--settings",
            "--mind-listen",
            "127.0.0.1:" + mind,
            "--mind-script",
            root / "mind.json",
            "--asked-script",
            root / "asked.json",
            "--thought-script",
            base / "os/crates/model-standin/scripts/stream.json",
        ],
    )
    time.sleep(8)
    if lamp.poll() is not None:
        raise RuntimeError("lamp stopped before scene")
    sub = run("trace", [bin / "measure-monday", root, kind] + topics)
    deadline = time.monotonic() + 60
    while not (root / "observer-ready").exists():
        if sub.poll() is not None or time.monotonic() > deadline:
            raise RuntimeError("observer did not start")
        time.sleep(0.1)
    time.sleep(1)
    player = run("scene.log", [sim, "scene", root / "test.scene", root, "--speed", "1"])
    if player.wait(timeout=120) != 0:
        raise RuntimeError("scene stopped early")
    if lamp.poll() is not None or sub.poll() is not None:
        raise RuntimeError("lamp or observer stopped")
    time.sleep(1)
finally:
    for proc in reversed(children):
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=20)
            except sp.TimeoutExpired:
                proc.kill()
                proc.wait()

    if server:
        server.shutdown()
        server.server_close()
