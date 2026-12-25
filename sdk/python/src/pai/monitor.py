"""pai monitor: Robot Monitor, the page a PhysicalAI builder watches a robot think on.

The page is the checkout's own monitor/ folder, for people who work on the robot's own programs: it reads the robot
over their SSH login. The wheel has none of it, so this finds the checkout and starts it.
"""
from __future__ import annotations

import subprocess
import sys
from pathlib import Path

CLONE = "git clone https://github.com/autonomous-ai/physical-ai"


def server(start: Path) -> Path | None:
    """monitor/serve.py of the PhysicalAI checkout that `start` is in, else of the one this SDK runs from."""
    for folder in (start, *start.parents, *Path(__file__).resolve().parents):
        if (folder / "monitor" / "serve.py").is_file() and (folder / "os" / "crates" / "msgs").is_dir():
            return folder / "monitor" / "serve.py"
    return None


def name(target: str) -> str:
    """The robot's own name, as SSH reaches it: lamp-1a2b of lamp-1a2b.local:9001."""
    return target.rsplit("//", 1)[-1].split("/", 1)[0].split(":", 1)[0].removesuffix(".").removesuffix(".local")


def run(script: Path, robot: str, port: int | None, ssh: str | None, open_page: bool) -> int:
    line = [sys.executable, "-B", str(script), robot]
    if port is not None:
        line += ["--port", str(port)]
    if ssh:
        line += ["--ssh", ssh]
    if open_page:
        line.append("--open")
    return subprocess.call(line)
