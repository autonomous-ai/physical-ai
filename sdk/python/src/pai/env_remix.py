"""Copy an environment's public authoring inputs, never a working directory."""
from __future__ import annotations

import json
from pathlib import Path
import shutil

from . import environments as data, env_room


def copy_public(name: str, target: Path, robot=None):
    info, source = data.resolve(name, examples=True)
    source = source.resolve()
    entry = data.catalog()["entries"][name]
    local = "folder" in entry and data.created(name) == source
    pinned = None if "folder" in entry else set(entry["files"]) | set(entry.get("examples", {}))

    def public_file(rel):
        return pinned is None or Path(rel).as_posix() in pinned

    new = target.name
    title = new.replace("-", " ").title()

    def read(rel):
        path = source / rel
        if not public_file(rel) or not path.is_file() or path.resolve() != path:
            raise ValueError(f"Expected a regular public file at {rel}")
        return data.read(path)

    def write(rel, value):
        (target / rel).write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

    def copy(rel, dest=None):
        file = source / rel
        if not public_file(rel) or file.resolve() != file or not file.is_file():
            raise ValueError(f"Missing public file {rel} in {name}. Update the SDK or check the source.")
        out = target / (dest or rel)
        out.parent.mkdir(exist_ok=True, parents=True)
        shutil.copyfile(file, out)

    raw = read("scene.json")
    scene = {key: raw[key] for key in ("scene", "moments", "name", "place", "title") if key in raw}
    scene.update(name=new, title=title)
    job = read("challenge.json")
    public = {k: job[k] for k in ("needs", "role", "ideas", "job", "senses", "great", "facts", "kinds",
                                  "practice", "starts", "level") if k in job}
    public.update(id=new, room=new, title=title, starter="starter/")
    write("scene.json", scene)
    write("challenge.json", public)
    metadata = data.read(target / "environment.json")
    metadata.update(robot=robot or info.get("robot", "lamp"),
                    scored_by=info.get("scored_by", "judge" if any(i.get("rubric") for i in job["practice"]) else "goals"))
    metadata.update(teaser=info["teaser"], remixed_from={k: info[k] for k in ("name", "author", "version")})
    write("environment.json", metadata)
    for rel in ("picture.jpg", "starter/main.py", "examples/good.py", "examples/weak.py"):
        copy(rel)
    for rel in ("NOTES.md", "starter/facts.json"):
        if public_file(rel) and (source / rel).is_file():
            copy(rel)
    cases = public["practice"]
    voices = {(case["name"], f"v{i}") for case in cases for i in range(1 + len(case.get("variants", [])))}
    for sub in ("room", "voices"):
        for file in (source / sub).rglob("*"):
            rel = file.relative_to(source)
            if not public_file(rel) or not file.is_file() or any(piece.startswith(".") for piece in rel.parts):
                continue
            if sub == "room" and len(rel.parts) == 2 and file.suffix.lower() in {
                    ".glb", ".gltf", ".bin", ".hdr", ".webp", ".jpg", ".jpeg", ".png"}:
                copy(rel)
            if sub == "voices" and len(rel.parts) == 4 and rel.parts[1:3] in voices:
                if file.name == "manifest.json" or file.suffix.lower() in {".wav", ".mp3", ".ogg"}:
                    copy(rel)

    # Compiled rooms can include TypeScript imports. Reuse the installed builder
    # instead of promoting arbitrary downloaded text to executable browser code.
    code = f"room/{name}.ts"
    if public_file("room.json") and (source / "room.json").is_file():
        copy("room.json")
    elif local:
        (target / "room.json").unlink()
    else:
        spec = {**env_room.TEMPLATE, "base": name, "parts": []}
        if "base" not in env_room.clean(spec, target)[0]:
            raise ValueError(f"Mirror has no bundled room for {name}. Install its matching SDK.")
        write("room.json", spec)
    if local and (source / code).is_file():
        copy(code, f"room/{new}.ts")
    env_room.validate(target)
