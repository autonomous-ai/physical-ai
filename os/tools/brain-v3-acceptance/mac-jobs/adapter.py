"""Local test executable supplied to pai-tasks via --harness. Talks only to the case's own broker."""

import json
import socket
import sys
import time
from pathlib import Path


def call():
    with socket.socket(socket.AF_UNIX) as sock:
        sock.settimeout(3)
        sock.connect(str(Path(__file__).resolve().parent / "broker"))
        sock.sendall(json.dumps(sys.argv[1:]).encode() + b"\n")
        code, data = json.loads(sock.makefile("rb").readline())
        return code, data


last = None
while True:
    code, data = call()
    if data is not None and data != last:
        print(json.dumps(data), flush=True)
    if sys.argv[1] == "watch" and data and data["event"] in ("working", "needs_person"):
        last = data
        time.sleep(0.4)
        continue
    # The Harness watch stream ends with code 4 on a stop (pai-tasks WatchEnd).
    if sys.argv[1] == "watch" and data and data["event"] == "stopped":
        sys.exit(4)
    sys.exit(code)
