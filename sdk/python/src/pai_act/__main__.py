"""``python3 -m pai_act FOLDER [FOLDER...]``: plays one act of the robot's library, or lists them.

``pai-act`` has it started for each act and talks to it in JSON lines. The first line in says what is
wanted: ``{"list": true}``, answered with ``{"acts": [{"name", "line"}]}``, or ``{"act": NAME, "args"?}``.
Then each thing the act asks is a line out, ``{"id", "action", "drawn"?, "with"?}``, an ``ActRequest``'s
own fields without who asks: whose act it is, ``pai-act`` knows. How each ended is a line in,
``{"id", "went", "why"?}``. The last line out is ``{"done": true}`` or ``{"failed": why}``. The lines in
closed is a stop: ``pai-act`` has taken back what was asked, and the script ends at once.

A file in a later folder counts before one of the same name in an earlier folder.
"""

from __future__ import annotations

import ast
import asyncio
import importlib.util
import json
import os
import sys
import threading
import traceback
from pathlib import Path
from typing import Any, BinaryIO

from .motion import Library
from .robot import End, NotDone, Robot


def acts(library: Library) -> list[dict[str, str]]:
    """Each act's name and line, read from its file and never by running it. A file that is no act is
    said in the journal and left out."""
    out = []
    for name, file in library.files("acts", ".py").items():
        try:
            out.append({"name": name, "line": _line(name, file)})
        except (OSError, SyntaxError, ValueError) as error:
            print(f"pai_act: {file} is no act: {error}", file=sys.stderr)
    return out


def _line(name: str, file: Path) -> str:
    for part in ast.parse(file.read_text(), file.name).body:
        if isinstance(part, ast.AsyncFunctionDef) and part.name == name:
            if said := ast.get_docstring(part):
                return said.splitlines()[0]
            raise ValueError(f"the line under `async def {name}` that says what it shows is missing")
    raise ValueError(f"it has no `async def {name}(robot)`")


class Lines:
    """The lines out, which nothing but the asks goes to."""

    def __init__(self) -> None:
        self._out = os.dup(1)
        os.dup2(2, 1)  # what an act prints goes to the journal

    def say(self, line: dict[str, Any]) -> None:
        left = (json.dumps(line, separators=(",", ":"), ensure_ascii=False) + "\n").encode()
        while left:
            left = left[os.write(self._out, left) :]


async def play(library: Library, name: str, args: dict[str, Any], out: Lines, lines: BinaryIO) -> None:
    file = library.files("acts", ".py").get(name)
    if file is None:
        raise NotDone(f"there is no act {name!r}")
    robot = Robot(library, out.say)
    # Read beside the act, so that a stop reaches it in the middle of a sum too.
    threading.Thread(target=_ends, args=(lines, robot, asyncio.get_running_loop()), daemon=True).start()
    spec = importlib.util.spec_from_file_location(name, file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    await getattr(module, name)(robot, **args)
    await robot.over()


def _ends(lines: BinaryIO, robot: Robot, loop: asyncio.AbstractEventLoop) -> None:
    for line in lines:
        said = json.loads(line)
        loop.call_soon_threadsafe(robot.ended, said["id"], End(said["went"], said.get("why")))
    os._exit(0)


def main(folders: list[str]) -> int:
    if not folders:
        print(__doc__, file=sys.stderr)
        return 2
    library, out, lines = Library(*folders), Lines(), sys.stdin.buffer
    wanted = json.loads(lines.readline() or "null")
    if wanted is None:
        return 0
    if wanted.get("list"):
        out.say({"acts": acts(library)})
        return 0
    try:
        asyncio.run(play(library, wanted["act"], wanted.get("args") or {}, out, lines))
    except NotDone as why:
        out.say({"failed": str(why)})
        return 1
    except Exception as error:  # the act's own fault: its journal says where
        traceback.print_exc()
        out.say({"failed": f"{type(error).__name__}: {error}"})
        return 1
    out.say({"done": True})
    return 0


if __name__ == "__main__":
    code = main(sys.argv[1:])
    sys.stderr.flush()
    os._exit(code)  # the reading thread still waits for a line
