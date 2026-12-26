#!/usr/bin/env python3
"""After a restart of one part, does the first mute still count?

A virtual lamp with the real pai-controls and pai-gate: the button is held to
mute, one part is restarted, the button is held again, and gate/muted is read
after every hold. Status 1 if any hold or tap is not taken. See README.md.
"""

import json
import os
import re
import signal
import pathlib
import socket
import subprocess
import sys
import tempfile
import time


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


bin_dir = pathlib.Path(sys.argv[1]).resolve()
os.umask(0o022)
lamp = pathlib.Path(tempfile.mkdtemp(prefix="mute-restart-")) / "lamp"
log = open(lamp.parent / "lamp.log", "w")
run = subprocess.Popen(
    [bin_dir / "pai-sim", "run", lamp, "--bin-dir", bin_dir,
     "--listen", f"127.0.0.1:{free_port()}", "--controls", "--pads", "--brain"],
    stdout=log, stderr=subprocess.STDOUT)


signal.signal(signal.SIGTERM, lambda *_: sys.exit(1))


def bus_root():
    # A long lamp folder's bus is elsewhere; pai-sim says where.
    said = re.search(r"world/state --root ([^\s`]+)", pathlib.Path(log.name).read_text(errors="replace"))
    return said[1] if said else lamp / "bus"


def muted():
    out = subprocess.run(
        [bin_dir / "pai-bus", "--root", bus_root(), "tap", "gate/muted", "--seconds", "2"],
        capture_output=True, text=True).stdout
    said = [json.JSONDecoder().raw_decode(line, line.rindex('{"muted"'))[0]
            for line in out.splitlines() if '{"muted"' in line]
    return said[-1]["muted"] if said else None


failed = []


def press(seconds, want, label):
    (lamp / "pads").write_text("primary")
    time.sleep(seconds)
    (lamp / "pads").write_text("none")
    time.sleep(2)
    got = muted()
    ok = got is want
    print(f"{'ok  ' if ok else 'FAIL'} {label}: gate/muted muted={got}, wanted {want}", flush=True)
    if not ok:
        failed.append(label)


def restart(part):
    (lamp / f"again-{part}").write_text("")
    time.sleep(8)
    print(f"-- {part} restarted", flush=True)


try:
    for _ in range(60):
        if muted() is False:
            break
        if run.poll() is not None:
            sys.exit(f"pai-sim ended, see {log.name}")
    else:
        sys.exit(f"no gate/muted from the lamp, see {log.name}")
    press(2.6, True, "hold 1")
    press(0.25, False, "tap 1")
    press(2.6, True, "hold 2")
    press(0.25, False, "tap 2")
    restart("pai-controls")
    press(2.6, True, "first hold after pai-controls restarted")
    press(0.25, False, "tap after it")
    restart("pai-gate")
    press(2.6, True, "first hold after pai-gate restarted")
    press(0.25, False, "tap after it")
finally:
    run.terminate()
    run.wait(timeout=30)
print(f"lamp log: {log.name}")
sys.exit(1 if failed else 0)
