"""One request during a spoken answer or a dance, on a fresh virtual lamp."""

import argparse
import gzip
import http.server
import json
import re
import runpy
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

here = Path(__file__).resolve().parent
base = runpy.run_path(str(here / "play.py"))
release = here.parents[1] / "target/release"


def scripts(folder, seed):
    n, group = divmod(seed - 1, 4)
    # Seeds 1-80 are the 4-m count (speech, dance). From 81 on, the fifth
    # kind: the ask is sent while nothing is said and nothing moves.
    quiet = seed > 80
    topic = "tasks/request" if (seed % 2 == 0 if quiet else group < 2) else "search/ask"
    kind = "quiet" if quiet else "talk" if group % 2 == 0 else "dance"
    move = ("dance_529", "dance_body_wave")[n % 2]
    line, answer = (
        (
            "tell me about the sea",
            "The sea rises and falls twice a day in many places because the moon pulls on the oceans as the Earth turns beneath it.",
        )
        if kind != "dance"
        else ("do a dance", f"[{move}] Here I go.")
    )
    mind = {
        "model": "lamp-mind",
        "turns": [
            {"when": line, "say": answer, "first_ms": 300, "every_ms": 20},
            {"again": True, "say": "Okay."},
        ],
    }
    (folder / "mind.json").write_text(json.dumps(mind))
    # Use a step of the running thought stream. Cue speech after the first
    # 15 requests. Leave several neutral steps before the step with the ask.
    stream = json.loads(
        (Path(base["SCENES"]) / "thought-skill.thought.json").read_text()
    )
    rest = dict(stream["turns"][-1], first_ms=510, again=False)
    action = (
        f'- task: be a {base["WORDS"][n % 30]} waking up {{"skill": "act-it-out"}}'
        if topic == "tasks/request"
        else f"- search: tide near {base['WORDS'][n % 30]}"
    )
    ask = dict(rest, say=rest["say"].replace("actions: nothing", "actions:\n" + action))
    cue = 15
    step = cue + 5 + n % 5
    stream["turns"] = [rest] * step + [ask, dict(rest, again=True)]
    (folder / "thought.json").write_text(json.dumps(stream))
    return {
        "seed": seed,
        "kind": kind,
        "topic": topic,
        "action": action,
        "line": line,
        "move": move if kind == "dance" else None,
        "cue": cue,
        "step": step,
        "delay_ms": (n // 5) * 87,
    }


def play(folder, case):
    lamp = base["Lamp"](argparse.Namespace(bin=release, folder=folder))
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 7741), base["Found"])
    threading.Thread(target=server.serve_forever, daemon=True).start()

    def send(*args):
        subprocess.run(
            [lamp.program("pai-sim"), *args, folder],
            env=lamp.environment,
            check=True,
            timeout=8,
        )

    def wait_for(condition, name):
        until = time.monotonic() + 36
        while not condition():
            if sim.poll() is not None or time.monotonic() > until:
                raise RuntimeError(
                    name + ": " + (folder / "sim.log").read_text()[-400:]
                )
            time.sleep(0.025)

    try:
        sim = lamp.start(
            [
                lamp.program("pai-sim"),
                "run",
                folder,
                "--brain",
                "--kit=18765",
                "--tasks",
                "--tasks-for",
                "3",
                "--listen",
                "127.0.0.1:17731",
                "--mind-script",
                folder / "mind.json",
                "--thought-script",
                folder / "thought.json",
            ],
            "sim.log",
        )
        wait_for(lambda: " up on " in (folder / "sim.log").read_text(), "lamp startup")
        secret = folder / "credentials"
        secret.mkdir(mode=0o700)
        (secret / "search-token").write_text("made-up\n")
        search = lamp.start(
            [lamp.program("pai-search"), "--bus-root", lamp.bus],
            "search.log",
            "pai-search",
            dict(lamp.environment, CREDENTIALS_DIRECTORY=str(secret)),
        )
        wait_for(
            lambda: "serving search/ask" in (folder / "search.log").read_text(),
            "search startup",
        )
        send("people", "1")
        prompts = folder / "brain/thought.asked.jsonl"
        wait_for(
            lambda: (
                prompts.exists() and prompts.read_bytes().count(b"\n") >= case["cue"]
            ),
            "thought startup",
        )
        time.sleep(case["delay_ms"] / 1000)
        if case["kind"] == "quiet":
            # Nobody speaks to the lamp: wait for the thought stream to reach its ask on its own.
            lamp.mark(cue="quiet")
            wait_for(
                lambda: prompts.read_bytes().count(b"\n") > case["step"], "quiet ask"
            )
            time.sleep(6)
        else:
            lamp.mark(cue=case["line"])
            send("hear", "Hey Lamp, " + case["line"] + ".")
            time.sleep(19)
        assert sim.poll() is None and search.poll() is None
        lamp.mark(over=True)
    finally:
        lamp.close()
        server.shutdown()
        server.server_close()


def main(seed, folder):
    folder.mkdir(mode=0o700)
    case = scripts(folder, seed)
    (folder / "cases.json").write_text(json.dumps(case) + "\n")
    # Keep the relevant wire traffic plus the thread-to-program mapping.
    # No sockets, environment, HTTP traffic, model prompts or credentials.
    keep = re.compile(
        rb' (?:execve|clone3?|v?fork)\(|\\?"topic\\?":\\?"(?:tasks/request|tasks/progress|robot/outcome|search/ask/(?:request|reply)|act/progress|voice/state)\\?"'
    )
    with tempfile.TemporaryDirectory(dir=folder.parent) as trace:
        cmd = [
            "strace",
            "-ff",
            "--seccomp-bpf",
            "-ttt",
            "-T",
            "-s",
            "1536",
            "-e",
            "trace=write,sendto,sendmsg,recvfrom,recvmsg,execve,clone,clone3,fork,vfork",
            "-e",
            "signal=none",
            "-o",
            trace + "/t",
            sys.executable,
            "-B",
            "-I",
            __file__,
            str(seed),
            str(folder),
        ]
        result = subprocess.run(cmd, timeout=95, check=False)
        with gzip.open(folder / "wire.gz", "wb") as out:
            for path in Path(trace).glob("t.*"):
                prefix = path.suffix[1:].encode() + b" "
                with path.open("rb") as f:
                    for line in f:
                        if keep.search(line[:440]):
                            out.write(prefix + line)
        result.check_returncode()
    subprocess.run([sys.executable, "-I", here / "check-ask.py", folder], check=True)


if __name__ == "__main__":
    seed = int(sys.argv[1])
    if len(sys.argv) == 2:
        main(seed, Path.home() / ".p" / str(seed))
    else:
        folder = Path(sys.argv[2])
        play(folder, json.loads((folder / "cases.json").read_text()))
