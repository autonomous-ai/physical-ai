"""A single virtual-only conversation in a fresh, private folder. No device, camera, host microphone or stored words."""

import argparse
import base64
import json
import os
import runpy
import shutil
import socket
import struct
import subprocess
import tempfile
import threading
import time
from contextlib import ExitStack
from pathlib import Path

cases = runpy.run_path(str(Path(__file__).with_name("scenarios.py")))
clock = time.monotonic


def port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def finish(proc):
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=20)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
            raise


def wait_for(ok, children, seconds, name):
    until = clock() + seconds
    while clock() < until:
        if any(p.poll() is not None for p in children):
            raise RuntimeError("program exited before " + name)
        if ok():
            return True
        time.sleep(0.08)
    return False


def drain(sock, sound):
    try:
        while True:
            head = sock.recv(5, socket.MSG_WAITALL)
            if not head:
                return
            kind, n = struct.unpack("<BI", head)
            if kind != 2 or n > 65536 or len(sock.recv(n, socket.MSG_WAITALL)) != n:
                raise ValueError("bad speaker frame")
            sound.append((clock(), n))
    except OSError:
        return


def send(sock, pcm):
    start = clock()
    sent = 0
    while sent < len(pcm):
        at = start + sent / 32000
        time.sleep(max(0, at - clock()))
        chunk = pcm[sent : sent + 640]
        sock.sendall(struct.pack("<BI", 1, len(chunk)) + chunk)
        sent += len(chunk)


def records(log):
    for raw in log:
        if not raw.endswith(b"\n"):
            log.seek(-len(raw), 1)
            return
        row = json.loads(raw)
        h = row.get("header", {})
        topic = h.get("topic")
        if topic not in (
            "name/heard",
            "hearing/line",
            "call/verdict",
            "voice/line",
            "world/state",
            "memory/forgot",
            "memory/forgot_one",
            "voice/state",
            "humans/faces/tracked",
            "mic1/audio",
        ):
            continue
        if topic == "mic1/audio":
            yield topic, {}
            continue
        if "payload_b64" in row:
            yield topic, json.loads(base64.b64decode(row["payload_b64"]))


class Read:
    def __init__(self, log):
        self.log = log
        self.events = []
        self.faces = set()
        self.by = {}
        self.people = set()
        self.mic = 0
        self.talk = False
        self.answers = 0
        self.in_view = False

    def read(self):
        for t, p in records(self.log):
            if t == "world/state":
                self.in_view = bool(p.get("people"))
                self.people.update(
                    x["person"] for x in p.get("people", []) if x.get("person")
                )
                line = p.get("signals", {}).get("line") or {}
                if isinstance(line, dict) and line.get("face"):
                    self.faces.add(line["face"])
                for entry in p.get("happened", {}).get("entries", []):
                    heard = entry.get("heard") or {}
                    if heard.get("face"):
                        self.faces.add(heard["face"])
                        self.by[entry["ref"]] = [heard["face"], heard.get("person")]
                continue
            if t == "mic1/audio":
                self.mic += 1
                continue
            if t == "humans/faces/tracked":
                if any(
                    (f.get("speaking") or {}).get("state") == "yes"
                    for f in p.get("faces", [])
                ):
                    self.talk = True
                continue
            if t == "voice/state" or (t == "hearing/line" and not p.get("final")):
                continue
            if t == "voice/line" and p.get("source") == "reply":
                self.answers += 1
            self.events.append((t, p))
        return self


def recorder_for(root, override):
    path = override.resolve() if override else root / "pai-bus"
    if not path.is_file() or not os.access(path, os.X_OK):
        raise RuntimeError(
            "The virtual lamp needs a recorder. Build pai-bus with sim-paths "
            "and pass --recorder PATH (see tools/forget-voice/README.md)."
        )
    return path


def voice_ready(folder):
    # pai-sim opens a separate log for each real voice process.
    try:
        return "pai-speak: ready" in (folder / "pai-speak.log").read_text(
            errors="replace"
        )
    except FileNotFoundError:
        return False


def run(args):
    os.umask(0o077)
    root = args.bin.resolve()
    sim = root / "pai-sim"
    recorder = recorder_for(root, args.recorder)
    env = dict(os.environ)
    env.pop("XDG_RUNTIME_DIR", None)
    env["PATH"] = str(root) + os.pathsep + env["PATH"]
    live = args.mode == "voice"
    if live:
        result = subprocess.run(
            [sim, "keys"], env=env, check=True, capture_output=True, text=True
        )
        if not any(
            l.startswith("relay.key: set (") for l in result.stdout.splitlines()
        ):
            raise SystemExit("No relay configured. Refusing to count a stand-in.")
    base = Path.home() / ".vf7"
    base.mkdir(mode=0o700, exist_ok=True)
    if (
        base.is_symlink()
        or base.stat().st_mode & 0o077
        or base.stat().st_uid != os.getuid()
    ):
        raise RuntimeError("A private fixture parent is required")
    folder = Path(tempfile.mkdtemp(prefix="v", dir=base)).resolve()
    print("virtual", folder, "mode", args.mode, flush=True)
    if live or (root / "name.onnx").exists():
        (folder / "models").mkdir()
        for name in (
            "name.onnx",
            "melspectrogram.onnx",
            "embedding_model.onnx",
            "yamnet.onnx",
            "yamnet.data",
        ):
            shutil.copyfile(root / name, folder / "models" / name)
    case = cases["scene"](args.kind, args.num)
    if not live:
        case["utterances"] = case["utterances"][:1]
    clips = list(cases["speech"](case, folder / "clips"))
    (folder / "virtual-person").write_text(
        "unknown" if args.kind == "unknown" else "known"
    )
    (folder / "case.json").write_text(json.dumps(case))
    cmd = [
        sim,
        "run",
        folder,
        "--kit=" + str(port()),
        "--full",
        "--brain",
        "--page-audio",
        "--listen",
        "127.0.0.1:" + str(port()),
    ]
    if live:
        cmd += ["--real-voice=second"]
    with ExitStack() as ctx:
        children = []

        def start(cmd, name):
            log = ctx.enter_context((folder / name).open("wb"))
            proc = subprocess.Popen(
                cmd,
                env=env,
                stdout=log,
                stderr=subprocess.STDOUT,
                stdin=subprocess.DEVNULL,
            )
            children.append(proc)
            ctx.callback(finish, proc)

        start(cmd, "sim.log")
        page = folder / "page-audio.sock"
        sock = ctx.enter_context(socket.socket(socket.AF_UNIX, socket.SOCK_STREAM))

        def connected():
            try:
                sock.connect(str(page))
            except (FileNotFoundError, ConnectionRefusedError):
                return False
            return True

        if not wait_for(connected, children, 200, "page audio"):
            raise RuntimeError("page audio did not start")
        sound = []
        threading.Thread(target=drain, args=(sock, sound), daemon=True).start()
        rec = folder / "rec.jsonl"
        start(
            [
                recorder,
                "--root",
                folder / "bus",
                "record-all",
                "--max-mb",
                "400",
                rec,
            ],
            "rec.log",
        )
        if not wait_for(rec.exists, children, 30, "recorder"):
            raise RuntimeError("no recording")
        rd = Read(ctx.enter_context(rec.open("rb")))

        def ready():
            rd.read()
            seen = rd.in_view and (
                not rd.people if args.kind == "unknown" else bool(rd.people)
            )
            log = (folder / "sim.log").read_text(errors="replace")
            return (
                seen
                and "pai-name: started models=" in log
                and (not live or voice_ready(folder))
            )

        if not wait_for(ready, children, 90, "virtual person"):
            raise RuntimeError(
                "missing face, name detector or voice startup, see sim.log and pai-speak.log"
            )
        if live and (
            "using the stand-in voice" in (folder / "sim.log").read_text()
            or (folder / "brain/model.asked.jsonl").exists()
        ):
            raise RuntimeError("stand-in detected")
        send(sock, bytes(64000))
        first_mic = rd.read().mic
        for i, pcm in enumerate(clips):
            before = rd.read().answers
            mark = len(rd.events)
            print("sending", i, flush=True)
            flag = folder / "virtual-speaking"
            flag.touch()
            try:
                send(sock, pcm)
            finally:
                flag.unlink(missing_ok=True)

            def answered(before=before):
                return (
                    rd.read().answers > before
                    and sound
                    and clock() - sound[-1][0] > 0.85
                )

            done = wait_for(answered, children, 32 if live else 3, "reply")
            rd.read()
            report = {
                "n": i,
                "reply": bool(done),
                "by": rd.by,
                "audio_frames": len(sound),
                "events": rd.events[mark:],
            }
            with (folder / "turns.jsonl").open("a") as f:
                print(json.dumps(report), file=f)
            print(
                i,
                "replied",
                bool(done),
                "events",
                [t for t, _ in rd.events[mark:]],
                flush=True,
            )
            if (
                live
                and not done
                and not any(t == "hearing/line" for t, _ in rd.events[mark:])
            ):
                break
        print(
            "person count",
            len(rd.people),
            "moving lips",
            rd.talk,
            "face count",
            len(rd.faces),
            "voice frames",
            len(sound),
            flush=True,
        )
        if (
            not rd.talk
            or rd.mic == first_mic
            or (live and (not sound or not rd.answers))
        ):
            raise RuntimeError("incomplete evidence")
    print(
        "Review the recording and the memory records. No score inferred from process success."
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bin", type=Path)
    parser.add_argument("mode", choices=("transport", "voice"))
    parser.add_argument("kind", choices=cases["kinds"])
    parser.add_argument("num", type=int, choices=range(20))
    parser.add_argument(
        "--recorder", type=Path, help="Path to a matching pai-bus built with sim-paths"
    )
    run(parser.parse_args())
