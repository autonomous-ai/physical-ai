"""Live preview of one explicitly opened, locally authored environment."""
from __future__ import annotations

import html
import json
import os
import tempfile
from pathlib import Path

from . import env_room, environments


def _write(path, content):
    with tempfile.TemporaryDirectory(dir=path.parent) as temp:
        part = Path(temp) / "part"
        part.write_bytes(content)
        part.replace(path)


def _files(folder):
    code = folder / "room" / f"{folder.name}.ts"
    spec = folder / "room.json"
    if code.parent.is_symlink():
        raise ValueError("Use a regular room directory.")
    if not code.is_file() and not spec.is_file():
        raise ValueError(f"Expected room.json or room/{code.name}")
    paths = (code, spec, folder / "scene.json", folder / "challenge.json")
    for path in paths:
        if path.is_symlink() or (path.exists() and not path.is_file()):
            raise ValueError(f"Expected a regular file at {path.name}")
    return paths


def _module(paths, notes):
    code, spec = paths[:2]
    module = code.read_bytes() if code.is_file() else b""
    if spec.is_file():
        # JSON is emitted as a literal, never interpolated into script text as raw input.
        data = env_room.layout(spec.parent, notes)
        module += b"\nexport const paiLayout = " + json.dumps(data, allow_nan=False).encode() + b";\n"
        if code.is_file():
            module += b"export const paiHasCode = true;\n"
    return module


def _revision(paths):
    def stamp(path):
        if not path.exists():
            return "missing"
        s = path.stat()
        return f"{s.st_mtime_ns:x}.{s.st_size:x}.{s.st_ino:x}"

    code, spec, scene, challenge = paths
    return [stamp(code) + "-" + stamp(spec), stamp(scene), stamp(challenge)]


def _status(target, name, revision, error="", notes=None):
    state = dict(name=name, revision=revision, room=revision[0] if revision else "", error=error, changes=notes or [])
    _write(target / "preview.json", json.dumps(state).encode())


def select(folder: Path, name: str, target: Path, *, trusted=False):
    # The selection comes only from the CLI. Never accept a path from the browser.
    _status(target, "", "")
    for old in target.glob("local-room-*.js"):
        old.unlink()
    if not trusted and environments.created(name) != folder.resolve():
        return
    paths = _files(folder)
    revision = _revision(paths)
    title = html.escape(environments.read(folder / "environment.json")["title"])
    notes = []
    _write(target / f"local-room-{name}.js", _module(paths, notes))
    index = target / "index.html"
    tag = f'<meta name="pai-local-room" content="{name}" data-title="{title}" data-revision="{revision[0]}">'
    _write(index, index.read_text(encoding="utf-8").replace("</head>", tag + "</head>").encode())
    _status(target, name, revision, notes=notes)


class Preview:
    """Check file metadata at the simulator's existing 250 ms wakeup, outside the room lock."""

    def __init__(self, target, player):
        self.target = target
        self.player = player
        self.failed = None

    def tick(self):
        state = self.target / "preview.json"
        if not state.is_file():
            return
        try:
            current = environments.read(state)
            name = current.get("name")
            if not isinstance(name, str) or not name or self.player.playing or self.player.file["name"] != name:
                return
            folder = environments.created(name)
            if not folder:
                return
            revision = None
            try:
                paths = _files(folder)
                revision = _revision(paths)
                if revision == current["revision"] and not current["error"]:
                    return
                if current["error"] and self.failed == (name, revision):
                    return
                previous = current["revision"]
                notes = [] if revision[0] != previous[0] else current.get("changes", [])
                module = _module(paths, notes) if revision[0] != previous[0] else None
                if revision[1:] != previous[1:]:
                    scene, *_ = environments.practice(folder, name, 0)
                    with self.player.bridge.lock:
                        if self.player.playing or self.player.file["name"] != name:
                            return
                        self.player.scene(scene)
                if module is not None:
                    _write(self.target / f"local-room-{name}.js", module)
                    index = self.target / "index.html"
                    page = index.read_text(encoding="utf-8")
                    _write(index, page.replace(f'data-revision="{previous[0]}"',
                                               f'data-revision="{revision[0]}"').encode())
                self.failed = None
                _status(self.target, name, revision, notes=notes)
            except (ValueError, OSError, TypeError, KeyError, AttributeError, IndexError, RecursionError) as exc:
                message = f"Check room.json, scene.json, challenge.json and room/{name}.ts. {exc}"
                if current["error"] != message:
                    _status(self.target, name, current["revision"], message)
                if not isinstance(exc, OSError) and revision:
                    self.failed = (name, revision)
        except (ValueError, OSError, KeyError):
            return  # An editor or a concurrent open can replace files between reads.
