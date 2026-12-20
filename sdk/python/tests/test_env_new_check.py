import json
import sys
from pathlib import Path

import pytest

from pai import cli, env_check, env_render, testing


@pytest.fixture
def folder(tmp_path, monkeypatch):
    # A source checkout can predate the viewer build. Browser integration is
    # tested in test_env_render and required by the environment workflow.
    pages = testing.mirror_pages()
    if not pages or not (pages / "room-sources.json").is_file():
        monkeypatch.setattr(env_render, "_chrome", lambda: None)
    monkeypatch.chdir(tmp_path)
    monkeypatch.delenv("PAI_ENV_JUDGE", raising=False)
    assert cli.main(["env", "new", "welcome-desk", "--author", "Sam"]) == 0
    return tmp_path / "environments" / "welcome-desk"


def test_new_check_and_variants(folder, monkeypatch, capsys):
    challenge = folder / "challenge.json"
    job = json.loads(challenge.read_text())
    job["practice"][0]["variants"] = [{"facts": {"one": 1}, "title": "Second ring"}]
    challenge.write_text(json.dumps(job))
    monkeypatch.chdir(folder)
    capsys.readouterr()
    assert cli.main(["env", "check", "--speed", "3", "--json", "--require-score"]) == 0
    report = json.loads(capsys.readouterr().out)
    assert report["picture"] == [960, 540]
    assert report["results"] == [dict(variation=i, good=1, weak=0, source="goals") for i in range(2)]


def test_no_overwrite_or_escape(folder):
    program = folder / "starter/main.py"
    program.write_text("edited")
    assert cli.main(["env", "new", folder.name]) != 0
    assert program.read_text() == "edited"
    assert cli.main(["env", "new", "../unsafe"]) != 0


@pytest.mark.parametrize("file", ["picture.jpg", "examples/good.py", "room.json", "room/welcome-desk.ts", "scene.json",
                                  "challenge.json", "environment.json", "starter/main.py"])
def test_bad_file(folder, file):
    (folder / file).write_bytes(b"!")
    assert cli.main(["env", "check", str(folder)]) != 0


def test_crash(folder, capsys):
    (folder / "examples/good.py").write_text("raise SystemExit(7)")
    assert cli.main(["env", "check", str(folder)]) != 0
    assert "good.py exited 7" in capsys.readouterr().err


def test_tie(folder, capsys):
    (folder / "examples/good.py").write_bytes((folder / "examples/weak.py").read_bytes())
    assert cli.main(["env", "check", str(folder), "--speed", "3"]) != 0
    assert "must beat" in capsys.readouterr().err


def test_judge_and_offline(folder, monkeypatch, capsys):
    job = json.loads((folder / "challenge.json").read_text())
    job["practice"][0]["rubric"] = [{"line": "test fixture", "points": 100}]
    (folder / "challenge.json").write_text(json.dumps(job))
    monkeypatch.setattr(env_check, "_play", lambda path, *args: ([], {"test": path.stem}))
    assert cli.main(["env", "check", str(folder)]) == 0
    assert "comparison skipped" in capsys.readouterr().out
    assert cli.main(["env", "check", str(folder), "--require-score"]) != 0
    Path("judge.py").write_text('import json, sys\nx=json.load(sys.stdin)\n'
                                'print(json.dumps({"score": 85 if x["run"]["test"] == "good" else 20}))\n')
    monkeypatch.setenv("PAI_ENV_JUDGE", f'"{sys.executable}" judge.py')
    assert cli.main(["env", "check", str(folder), "--require-score"]) == 0
    assert "good 85, weak 20" in capsys.readouterr().out
    Path("judge.py").write_text('print(\'{"score": 50}\')')
    assert cli.main(["env", "check", str(folder)]) != 0


def test_missing_inherited_field(folder, capsys):
    path = folder / "scene.json"
    scene = json.loads(path.read_text())
    del scene["place"]["light"]
    path.write_text(json.dumps(scene))
    assert cli.main(["env", "check", str(folder)]) != 0
    assert "scene.json: missing 'light'" in capsys.readouterr().err


def test_local_registration_is_explicit(folder, monkeypatch, tmp_path):
    from pai import environments

    assert "room/welcome-desk.ts" in (folder / "AGENTS.md").read_text(encoding="utf-8")
    assert not Path("welcome-desk").exists()
    other = tmp_path / "elsewhere"
    (other / "environments" / folder.name).mkdir(parents=True)
    monkeypatch.chdir(other)
    assert environments.resolve(folder.name)[1] == folder.resolve()
    index = tmp_path / "index.json"
    index.write_text(json.dumps({"entries": {folder.name: {"info": {"name": folder.name}}}}))
    monkeypatch.setattr(environments, "INDEX", index)
    assert "folder" not in environments.catalog()["entries"][folder.name]
    folder.rename(tmp_path / "old")
    folder.mkdir()
    assert environments.created(folder.name) is None


def test_live_preview(folder, tmp_path, monkeypatch):
    import threading
    from types import SimpleNamespace
    from pai import env_cli, env_preview, testing

    pages = tmp_path / "pages"
    pages.mkdir()
    (pages / "index.html").write_text("<head></head>")
    monkeypatch.setattr(testing, "mirror_pages", lambda: pages)
    info = folder / "environment.json"
    info.write_text(json.dumps({"title": 'Desk"><script>'}))
    target = env_cli._viewer(folder, folder.name)
    assert "&lt;script&gt;" in (target / "index.html").read_text()
    assert not (target / "starter").exists()
    module = target / "local-room-welcome-desk.js"
    source = folder / "room/welcome-desk.ts"
    assert not source.exists()
    assert b"export const paiLayout" in module.read_bytes()
    initial = module.read_bytes()
    scenes = []
    player = SimpleNamespace(file={"name": folder.name}, playing=True, scene=scenes.append,
                             bridge=SimpleNamespace(lock=threading.RLock()))
    preview = env_preview.Preview(target, player)
    source.write_text("export function build(ctx) {}")
    preview.tick()
    assert module.read_bytes() == initial
    player.playing = False
    preview.tick()
    assert module.read_bytes().startswith(source.read_bytes())
    source.unlink()
    preview.tick()
    assert module.read_bytes() == initial
    path = folder / "room.json"
    layout = json.loads(path.read_text())
    path.write_text("{")
    preview.tick()
    assert "room.json" in json.loads((target / "preview.json").read_text())["error"]
    assert module.read_bytes() == initial
    layout["parts"][0]["top"] = "#123456"
    path.write_text(json.dumps(layout))
    preview.tick()
    assert b"#123456" in module.read_bytes()
    assert not scenes
    scene = folder / "scene.json"
    saved = json.loads(scene.read_text())
    scene.write_text("{")
    preview.tick()
    assert json.loads((target / "preview.json").read_text())["error"]
    scene.write_text(json.dumps(dict(saved, title="Updated")))
    preview.tick()
    preview.tick()
    assert [s["title"] for s in scenes] == ["Updated"]
    assert not json.loads((target / "preview.json").read_text())["error"]
    env_cli._viewer(folder, "other")
    assert not module.exists()
    assert "pai-local-room" not in (target / "index.html").read_text()


@pytest.mark.skipif(sys.platform == "win32", reason="creating symlinks can require developer mode")
def test_reject_builder_symlink(folder, tmp_path):
    from pai import env_preview

    source = folder / "room/welcome-desk.ts"
    source.symlink_to(folder / "starter/main.py")
    with pytest.raises(ValueError, match="regular file"):
        env_preview.select(folder, folder.name, tmp_path)


def test_agent_guide_practice(folder):
    import re

    guide = (folder / "AGENTS.md").read_text(encoding="utf-8")
    people, steps, goals, wait = map(json.loads, re.findall(r"```json\n(.*?)\n```", guide, re.S))
    scene = folder / "scene.json"
    data = json.loads(scene.read_text())
    data["place"]["spots"]["visitor"] = [-0.50, -0.90, 6]
    data["place"]["people"] = people
    scene.write_text(json.dumps(data))
    challenge = folder / "challenge.json"
    data = json.loads(challenge.read_text())
    data["practice"][0].update(start={"maya": {"at": "away"}}, steps=steps, goals=[*goals, wait])
    challenge.write_text(json.dumps(data))
    assert cli.main(["env", "check", str(folder), "--require-score", "--speed", "3"]) == 0


def test_generated_guest_and_two_inputs(folder):
    import re

    scene = json.loads((folder / "scene.json").read_text())
    guest, = scene["place"]["people"]
    assert guest["at"] in scene["place"]["spots"] and guest["at"] != "away"
    guide = (folder / "AGENTS.md").read_text(encoding="utf-8")
    program, = re.findall(r"```python\n(.*?)\n```", guide, re.S)
    (folder / "examples/good.py").write_text(program, encoding="utf-8")
    challenge = folder / "challenge.json"
    data = json.loads(challenge.read_text())
    moment = data["practice"][0]
    moment["steps"].insert(1, dict(at=2, do="say", who=guest["id"], text="Is it open?", takes=1.5))
    challenge.write_text(json.dumps(data))
    assert cli.main(["env", "check", str(folder), "--require-score", "--speed", "3"]) == 0


def test_cold_start_does_not_miss_first_request(folder):
    example = folder / "examples/good.py"
    example.write_text("import time\ntime.sleep(1.6)\n" + example.read_text())
    assert cli.main(["env", "check", str(folder), "--speed", "5", "--require-score"]) == 0


@pytest.mark.parametrize("change", [
    {"part": "countr"}, {"part": "model", "file": "../model.glb"},
    {"part": "model", "file": "absent.glb"}, {"part": "table", "rows": 3},
    {"part": "shelf", "rows": 1}, {"part": "sign", "text": ""},
    {"part": "oven", "topic": "sim/stage"}, {"part": "bell", "topic": "bad input"},
    {"part": "lamp-spot"}, {"size": [1, 1, 0]}, {"turn": True},
    {"position": [1, 2]}, {"position": [1, 2, float("nan")]}, {"color": "azure"},
])
def test_clean_bad_room_part(folder, change):
    path = folder / "room.json"
    data = json.loads(path.read_text())
    data["parts"][0] = {"part": "box", "position": [0, 0, 0], **change}
    path.write_text(json.dumps(data))
    from pai import env_room
    notes = []
    cleaned = env_room.layout(folder, notes)
    assert any("parts[0]" in note for note in notes)
    assert not env_room.clean(cleaned, folder)[1]
    assert path.read_text() == json.dumps(data)


def test_every_kit_part_is_documented_and_normalized(folder):
    from pai import env_room

    path = folder / "room.json"
    data = json.loads(path.read_text())
    guide = (folder / "AGENTS.md").read_text(encoding="utf-8")
    data["parts"] = []
    for name in env_room.PARTS:
        assert f"**{name}**" in guide
        if name != "model":
            data["parts"].append({"part": name, "position": [-.42, 0, -.1]})
    path.write_text(json.dumps(data))
    for item in env_room.layout(folder)["parts"]:
        assert len(item["size"]) == 3 and item["turn"] == 0 and item["color"].startswith("#")


def test_legacy_code_only_and_optional_code(folder, tmp_path):
    from pai import env_preview

    code = folder / "room/welcome-desk.ts"
    code.write_text("export async function build(ctx) { return {} }")
    (tmp_path / "index.html").write_text("<head></head>")
    env_preview.select(folder, folder.name, tmp_path, trusted=True)
    module = tmp_path / "local-room-welcome-desk.js"
    assert b"paiHasCode" in module.read_bytes()
    (folder / "room.json").unlink()
    env_check._validate(folder)
    env_preview.select(folder, folder.name, tmp_path, trusted=True)
    assert module.read_bytes() == code.read_bytes()
    code.unlink()
    with pytest.raises(ValueError, match="room.json"):
        env_check._validate(folder)


def test_kit_model_is_local_and_self_contained(folder):
    import struct
    from pai import env_room

    spec = folder / "room.json"
    data = json.loads(spec.read_text())
    data["parts"].append({"part": "model", "position": [0, 0, 0], "file": "prop.glb"})
    spec.write_text(json.dumps(data))
    model = folder / "room/prop.glb"
    model.write_bytes(b"wrong")
    notes = []
    env_room.layout(folder, notes)
    assert "GLB header" in notes[0]
    doc = {"asset": {"version": "2.0"}, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0}],
           "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
           "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                          "min": [0, 0, 0], "max": [1, 1, 1]}],
           "bufferViews": [{"buffer": 0, "byteLength": 36}], "buffers": [{"byteLength": 36}]}

    def write():
        text = json.dumps(doc).encode()
        text += b" " * (-len(text) % 4)
        model.write_bytes(struct.pack("<4sIII4s", b"glTF", 2, 64 + len(text), len(text), b"JSON") + text
                          + struct.pack("<I4s9f", 36, b"BIN\x00", 0, 0, 0, 1, 0, 0, 0, 1, 1))

    write()
    spec_data = env_room.layout(folder)
    assert spec_data["parts"][-1]["file"] == "prop.glb"
    mesh = env_room.world(spec_data)["solids"][-1]
    assert mesh["shape"] == "mesh" and mesh["file"] == "room/prop.glb" and mesh["size"] == [1, 1, 1]
    doc["buffers"][0]["uri"] = "another.bin"
    write()
    notes = []
    env_room.layout(folder, notes)
    assert "self-contained" in notes[0]


def test_parts_bounds_and_changed_values(capsys):
    from pai import env_room

    assert cli.main(["env", "parts", "--json"]) in (0, None)
    palette = json.loads(capsys.readouterr().out)
    assert palette["parts"]["shelf"]["numbers"]["rows"] == [2, 12, 4]
    spec = {"parts": [{"part": "missing"}, {"part": "shelf", "rows": 45, "position": [45, -.5, 1]},
                      {"part": "monitor", "glow": "not a number", "turn": -460}], "floor": {"width": 0}}
    result, changes = env_room.clean(spec)
    assert result["floor"]["width"] == 2
    shelf, monitor = result["parts"]
    assert shelf["rows"] == 12 and shelf["position"] == [30, -.5, 1]
    assert monitor["glow"] == 1.6 and monitor["turn"] == -360
    assert len(changes) == 6
    assert env_room.clean(result) == (result, [])


def test_remix_only_copies_public_files(folder):
    from pai import environments

    (folder / "extra.json").write_text("private")
    (folder / ".env").write_text("private")
    (folder / "room/unused.ts").write_text("private")
    (folder / "starter/secret.py").write_text("private")
    (folder / "room/welcome-desk.ts").write_text("export function build(ctx) {}")
    path = folder / "challenge.json"
    job = json.loads(path.read_text())
    job["exam"] = [{"name": "private"}]
    path.write_text(json.dumps(job))
    assert cli.main(["env", "new", "guest-house", "--from", folder.name, "--author", "Samira"]) == 0
    info, copy = environments.resolve("guest-house")
    assert info["remixed_from"] == {"name": "welcome-desk", "author": "Sam", "version": "1.0.0"}
    assert info["author"] == "Samira"
    assert (copy / "room/guest-house.ts").is_file()
    assert not any(b"private" in f.read_bytes() for f in copy.rglob("*") if f.is_file())
    assert json.loads((copy / "scene.json").read_text())["name"] == copy.name
    env_check._validate(copy)


def test_render_waits_for_loading_screen(monkeypatch):
    from pai import env_render

    clock = iter([0, 0, 4, 7, 7.2])
    states = iter([{"loading": True}, {"loading": True}, {"drawn": "shop"}, {"drawn": "shop"}])
    monkeypatch.setattr(env_render.time, "monotonic", lambda: next(clock))
    monkeypatch.setattr(env_render.time, "sleep", lambda seconds: None)
    monkeypatch.setattr(env_render, "_call", lambda *a, **kw: {"result": {"value": {"place": "shop", **next(states)}}})
    env_render._wait(None, "shop", set())


def test_remix_fetches_pinned_examples_and_ignores_unlisted_cache(folder, monkeypatch, tmp_path):
    from pai import environments

    info = json.loads((folder / "environment.json").read_text())
    files = {p.relative_to(folder).as_posix(): "digest" for p in folder.rglob("*") if p.is_file()}
    examples = {k: files.pop(k) for k in list(files) if k.startswith("examples/")}
    entry = dict(info=info, files=files, examples=examples)
    monkeypatch.setattr(environments, "_catalog", lambda: {"revision": "pin", "entries": {folder.name: entry}})
    monkeypatch.setenv("XDG_CACHE_HOME", str(tmp_path / "cache"))

    def fetch(url, path, digest):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes((folder / url.split(f"/{folder.name}/")[1]).read_bytes())

    monkeypatch.setattr(environments, "_fetch", fetch)
    _, cache = environments.resolve(folder.name)
    assert not (cache / "examples").exists()
    (cache / "room").mkdir()
    (cache / "room" / "private.jpg").write_bytes(b"private")
    assert cli.main(["env", "new", "new-shop", "--from", folder.name]) == 0
    result = tmp_path / "environments" / "new-shop"
    assert not (result / "room" / "private.jpg").exists()
    for rel in examples:
        assert (result / rel).read_bytes() == (folder / rel).read_bytes()


def test_generate_robot_metadata(folder):
    info = json.loads((folder / "environment.json").read_text())
    assert (info["robot"], info["scored_by"]) == ("lamp", "goals")
    assert cli.main(["env", "new", "guide-bot", "--robot", "reachy-mini"]) == 0
    info = json.loads((folder.parent / "guide-bot/environment.json").read_text())
    assert info["robot"] == "reachy-mini" and info["scored_by"] == "goals"
    assert cli.main(["env", "new", "bad-bot", "--robot", "../bad"]) != 0


def test_world_without_robot_or_renderer(folder, capsys):
    from pai import env_room

    raw = json.loads((folder / "room.json").read_text())
    assert raw["frame"]["units"] == "m" and raw["frame"]["handedness"] == "right"
    assert all("size" in item and "collision" in item for item in raw["parts"])
    capsys.readouterr()
    assert cli.main(["env", "parts", "--world", str(folder)]) == 0
    result = json.loads(capsys.readouterr().out)
    assert result["changes"] == []
    solids = {s["part"]: s for s in result["solids"]}
    assert "lamp-spot" not in solids
    assert solids["floor"]["position"][1] + solids["floor"]["size"][1] == pytest.approx(-.75)
    assert solids["left"]["position"][0] + solids["left"]["size"][0] / 2 == pytest.approx(-3)
    assert solids["back"]["position"][2] + solids["back"]["size"][2] / 2 == pytest.approx(-2)
    assert solids["bell"]["shape"] == "cylinder"
    assert solids["counter"]["size"] == [2.6, .75, 1.2]
    assert solids["counter"]["position"][1] + solids["counter"]["size"][1] == 0
    raw["parts"] = [{"part": "sphere", "position": [1, 2, 3], "turn": 90}, {"part": "footprint"},
                    {"part": "counter", "collision": "none"}]
    spec, notes = env_room.clean(raw)
    assert notes == []
    solid = env_room.world(spec)["solids"][4:]
    assert solid == [dict(index=0, part="sphere", shape="sphere", size=[.2]*3, position=[1, 2, 3], turn=90)]
    spec["parts"][0].update(color="#010203")
    assert env_room.world(spec)["solids"][4:] == solid


def test_collision_defaults_and_fallbacks():
    from pai import env_room

    items = [{"part": name} for name in env_room.PARTS if name != "model"]
    spec, changes = env_room.clean({"parts": items})
    assert changes == []
    for item in spec["parts"]:
        assert item["collision"] == env_room.palette()["parts"][item["part"]]["collision"]
    spec, changes = env_room.clean({"frame": {"units": "ft"}, "parts": [
        {"part": "sphere", "collision": "sphere", "size": [.4, .2, .2]},
        {"part": "table", "collision": "mesh"}, {"part": "box", "collision": {}}]})
    assert len(changes) == 4
    assert all(item["collision"] == "box" for item in spec["parts"])
    assert env_room.clean(spec) == (spec, [])
