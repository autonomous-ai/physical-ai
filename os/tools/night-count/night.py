"""Real-time virtual lamp, private pipe to counters. No microphones, media or bus logs."""

import collections as C
import json
import os
import pathlib
import re
import socket
import subprocess as sp
import sys
import threading
import time

P = pathlib.Path
TOPICS = "call/verdict hearing/line world/state voice/state tasks/progress memory/today memory/week name/heard act/progress act/turns voice/line schedule/due air/state call/pause mind/decision stop/heard hearing/turn act/request tasks/request search/ask memory/recall ears/classes".split()
SERVICES = ("memory/recall", "search/ask")
ROOT, BIN = P(sys.argv[1]), P(sys.argv[2])
SMOKE = "--smoke" in sys.argv
N = 1 if SMOKE else 48
SECONDS = 100 if SMOKE else 28800
ROOT.mkdir(mode=0o700)
os.umask(0o077)
ENV = dict(
    HOME=str(ROOT),
    PATH=f"{BIN}:/usr/bin:/bin:/usr/sbin:/sbin",
    TZ="Asia/Ho_Chi_Minh",
    PAI_SIM_COUNTERS_ONLY="1",
    PAI_SIM_SPEAKER="silent",
    LANG="en_US.UTF-8",
    TMPDIR=str(ROOT),
)
SIM = str(BIN / "pai-sim")


def port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return str(sock.getsockname()[1])


def design():
    turns = [
        dict(
            when="What is due: a timer:", holds=["timer is done"], again=True, say="yes"
        ),
        dict(when="Heard of the lamp's words", again=True, say="no"),
        dict(
            when="you to tell them is due now",
            again=True,
            say="Your tea timer is done.",
        ),
        dict(
            role="user",
            when="seconds for the tea",
            again=True,
            first_ms=400,
            say="Tea timer set.",
            calls=[dict(name="set_timer", arguments=dict(text="tea", seconds=20))],
        ),
        dict(role="user", when="can you hear me", again=True, say="I can hear you."),
        dict(role="user", when="at my desk", again=True, say="Welcome back."),
        dict(role="user", when="going for a walk", again=True, say="Enjoy your walk."),
        dict(again=True, say="Okay."),
    ]
    (ROOT / "model.json").write_text(json.dumps(dict(model="lamp-mind", turns=turns)))
    out = []
    for i in range(N):
        for offset, event in [
            (4, ["arrive", "arrive left", "arrive right"][i % 3]),
            (7, "sit"),
            (10, "speak %s Hey Lamp, can you hear me?" % (i * 600 + 12)),
            (22, "say Hey Lamp, I am back at my desk."),
            (34, "say Hey Lamp, set a timer of twenty seconds for the tea."),
            (75, "say Hey Lamp, I am going for a walk."),
            (85, "stand"),
            (89, "leave"),
        ]:
            out.append(f"{i * 600 + offset} {event}")
    (ROOT / "night.scene").write_text("\n".join(out + [f"{SECONDS} end", ""]))


def launch(args, **kw):
    return sp.Popen(args, cwd=ROOT, env=ENV, stdin=sp.DEVNULL, **kw)


def main():
    design()
    sp.run([SIM, "scene-clock", ROOT], cwd=ROOT, env=ENV, check=True)
    kit, listen = port(), port()
    while kit == listen:
        listen = port()
    lamp = launch(
        [
            SIM,
            "run",
            ROOT,
            "--kit=" + kit,
            "--listen",
            "127.0.0.1:" + listen,
            "--full",
            "--brain",
            "--mind-script",
            ROOT / "model.json",
            "--thought-script",
            P(__file__).resolve().parents[2]
            / "crates/model-standin/scripts/stream.json",
        ],
        stderr=sp.PIPE,
        stdout=sp.DEVNULL,
    )
    err = C.deque(maxlen=6)

    servo = C.Counter()

    def output():
        for b in lamp.stderr:
            if SMOKE:
                err.append(b.decode(errors="replace")[:200].strip())
            if SMOKE and any(
                word in b.lower()
                for word in [
                    b"failed",
                    b"denied",
                    b"error",
                    b"refused",
                    b"missing",
                    b"panic",
                    b"cannot",
                    b"no such",
                    b"not found",
                    b"ends",
                    b"not permitted",
                    b"shut down",
                    b"unable",
                ]
            ):
                print(b.decode(errors="replace")[:200].strip(), flush=True)
            if b"servo bus replies were left unsent" in b:
                values = list(map(int, re.findall(rb"\d+", b)))
                if len(values) == 3:
                    servo["unsent"] = values[1]
                    servo["max_poll_ms"] = max(servo["max_poll_ms"], values[2])
            if b"servo bus was not served for" in b:
                values = list(map(int, re.findall(rb"\d+", b)))
                if len(values) == 4:
                    servo["holds"] += 1
                    for k, value in zip(
                        ("max_hold_ms", "max_step_ms", "max_wait_ms"), values
                    ):
                        servo[k] = max(servo[k], value)
            if b"no fresh servo port" in b:
                servo["renewal_errors"] += 1
                print("ALERT port renewal", flush=True)
            if b"pai-body started again" in b:
                servo["respawned"] += 1
            if b"pai-body ended (" in b:
                servo["body_exits"] += 1
                print("ALERT body exit", dict(servo), flush=True)
            if b"panicked" in b:
                print("ALERT panic", flush=True)

    threading.Thread(target=output, daemon=True).start()
    children = [lamp]
    try:
        time.sleep(12 if SMOKE else 20)
        if lamp.poll() != None:
            print(list(err))
            raise RuntimeError(f"lamp exit {lamp.returncode}")
        pipe = launch(
            [BIN / "night-watch", ROOT]
            + [t + "/done" if t in SERVICES else t for t in TOPICS],
            stdout=sp.PIPE,
        )
        children.append(pipe)
        from meter import Meter

        meter = Meter(ROOT, TOPICS, lamp.pid, SMOKE)
        meter.servo = servo
        threading.Thread(target=meter.consume, args=(pipe.stdout,), daemon=True).start()
        time.sleep(2)
        scene = launch(
            [SIM, "scene", ROOT / "night.scene", ROOT, "--speed", "1"],
            stdout=sp.DEVNULL,
            stderr=None if SMOKE else sp.DEVNULL,
        )
        children.append(scene)
        meter.monitor(scene, lamp, pipe, SECONDS)
    finally:
        for proc in reversed(children):
            if proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=25)
                except sp.TimeoutExpired:
                    proc.kill()
                    proc.wait()


if __name__ == "__main__":
    main()
