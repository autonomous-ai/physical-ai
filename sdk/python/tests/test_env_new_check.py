import json
import sys
from pathlib import Path

import pytest

from pai import cli, env_check


@pytest.fixture
def folder(tmp_path, monkeypatch):
    monkeypatch.chdir(tmp_path)
    monkeypatch.delenv("PAI_ENV_JUDGE", raising=False)
    assert cli.main(["env", "new", "welcome-desk", "--author", "Sam"]) == 0
    return tmp_path / "welcome-desk"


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


@pytest.mark.parametrize("file", ["picture.jpg", "examples/good.py", "room/welcome-desk.ts", "scene.json",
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


def test_cold_start_does_not_miss_first_request(folder):
    example = folder / "examples/good.py"
    example.write_text("import time\ntime.sleep(1.6)\n" + example.read_text())
    assert cli.main(["env", "check", str(folder), "--speed", "5", "--require-score"]) == 0
