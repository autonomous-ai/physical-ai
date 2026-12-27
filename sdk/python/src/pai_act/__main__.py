"""``python3 -m pai_act FOLDER [FOLDER...]``: plays one act of the robot's library, or lists them.

``pai-act`` has it started for each act and talks to it in JSON lines. The first line in says what is
wanted: ``{"list": true}``, answered with
``{"acts": [{"name", "line", "digest", "needs", "open"?, "voice"?, "voice_only"?, "says"?, "reflex"?}]}``, or ``{"act": NAME, "args"?}``.
Then each thing the act asks is a line out, ``{"id", "action", "drawn"?, "with"?}``, an ``ActRequest``'s
own fields without who asks: whose act it is, ``pai-act`` knows. As the body begins a move of the act's, a line
in says so, ``{"id", "begins": true}``, and how each thing asked ended is another, ``{"id", "went", "why"?}``. The last line out is ``{"done": true}`` or ``{"failed": why, "id"?}``: ``id`` is
the ask the act could not go on without. The lines in closed is a stop: ``pai-act`` has taken back what was asked, and the script ends at once.

A file in a later folder counts before one of the same name in an earlier folder.
"""

from __future__ import annotations

import ast
import asyncio
import hashlib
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


def acts(library: Library) -> list[dict[str, Any]]:
    """Each act's name and line, read from its file and never by running it. A file that is no act is
    said in the journal and left out.

    ``digest`` is the same on two robots whose act is the same: a hash of its file and of every file of the
    library that the file, or a pose it names, names. ``open`` is there where the file says ``OPEN = True``:
    another robot may ask for it. ``voice`` is its ``VOICE = "whispers"``: how the voice says the words the
    act is marked on. ``voice_only`` is there where the file has that and waits for nothing of the robot.
    ``says`` is what the act itself says (``robot.say``), as its file has it written out: the voice makes it
    ahead. ``reflex`` is there where the file says ``REFLEX = True``: the robot does it by itself for what was
    done to it, and no mind chooses it."""
    out = []
    for name, file in library.files("acts", ".py").items():
        try:
            tree = ast.parse(file.read_text(), file.name)
            act = {"name": name, "line": _line(name, tree), "digest": _digest(library, file, tree)}
            if says := _says(tree):
                act["says"] = says
            if voice := _voice(tree):
                act["voice"] = voice
                if not says and not any(isinstance(part, ast.Await) for part in ast.walk(tree)):
                    act["voice_only"] = True
            if _set(tree, "REFLEX") is True:
                act["reflex"] = True
            act["needs"] = _needs(tree, act)
            out.append(act | ({"open": True} if _open(tree) else {}))
        except Exception as error:  # one bad file takes no other act with it
            print(f"pai_act: {file} is no act: {error}", file=sys.stderr)
    return out


def _needs(tree: ast.Module, act: dict[str, Any]) -> list[str]:
    """The complete performance, including cues waiting on another part. Never execute a file to list it."""
    voice = bool(act.get("voice") or act.get("says"))
    declarations = [part.value for part in tree.body if isinstance(part, ast.Assign)
                    and any(getattr(to, "id", None) == "NEEDS" for to in part.targets)]
    if not declarations:
        # Older files are moves unless they only colour the voice.
        return ([] if act.get("voice_only") else ["body"]) + (["voice"] if voice else [])
    parts = ast.literal_eval(declarations[0])
    if (len(declarations) != 1 or not isinstance(parts, (tuple, list)) or not parts
            or any(p not in ("body", "light", "voice") for p in parts)
            or len(set(parts)) != len(parts) or (voice and "voice" not in parts)):
        raise ValueError("NEEDS must list each required part once, including the voice when used")
    if act.get("voice_only") and list(parts) != ["voice"]:
        # An act can ask light without awaiting anything.
        del act["voice_only"]
    return list(parts)


def _line(name: str, tree: ast.Module) -> str:
    for part in tree.body:
        if isinstance(part, ast.AsyncFunctionDef) and part.name == name:
            if said := ast.get_docstring(part):
                return said.splitlines()[0]
            raise ValueError(f"the line under `async def {name}` that says what it shows is missing")
    raise ValueError(f"it has no `async def {name}(robot)`")


def _set(tree: ast.Module, name: str) -> Any:
    """What the file sets ``name`` to at its top, written out; None for nothing or anything worked out."""
    for part in tree.body:
        if isinstance(part, ast.Assign) and [getattr(to, "id", None) for to in part.targets] == [name]:
            return part.value.value if isinstance(part.value, ast.Constant) else None
    return None


def _open(tree: ast.Module) -> bool:
    return _set(tree, "OPEN") is True


def _voice(tree: ast.Module) -> str | None:
    voice = _set(tree, "VOICE")
    return voice.strip() if isinstance(voice, str) else None


def _says(tree: ast.Module) -> list[str]:
    """The words the file has in a call of ``say``, each once, in their order. Words worked out as the act
    goes can't be known here."""
    calls = (part for part in ast.walk(tree) if isinstance(part, ast.Call) and part.args)
    first = [part.args[0] for part in calls if isinstance(part.func, ast.Attribute) and part.func.attr == "say"]
    words = [part.value for part in first if isinstance(part, ast.Constant) and isinstance(part.value, str)]
    return list(dict.fromkeys(words))


def _digest(library: Library, file: Path, tree: ast.Module) -> str:
    named = {part.value for part in ast.walk(tree) if isinstance(part, ast.Constant) and isinstance(part.value, str)}
    kinds = {kind: library.files(kind) for kind in ("poses", "rhythms", "recordings", "lights")}
    for name in named & set(kinds["poses"]):  # a pose may have a rhythm of its own
        does = json.loads(kinds["poses"][name].read_text()).get("with") or []
        named |= {does} if isinstance(does, str) else set(does)
    parts = [("acts", file)] + [(kind, files[name]) for kind, files in kinds.items() for name in files if name in named]
    whole = hashlib.sha256()
    for kind, part in parts:
        held = part.read_bytes()
        whole.update(f"{kind}/{part.name} {len(held)}\n".encode() + held)
    return whole.hexdigest()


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
        if said.get("begins"):
            loop.call_soon_threadsafe(robot.began, said["id"])
            continue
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
        out.say({"failed": str(why)} | ({"id": why.ident} if why.ident else {}))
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
