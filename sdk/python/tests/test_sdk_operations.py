"""Operation names use the existing transport and warn only on old calls."""
import warnings

import pytest

import pai
from pai import skills


def test_names_use_the_same_bridge(bridge, conn):
    bridge.add_service("apps/list", lambda _: [{"name": "hello"}])
    bridge.add_service("skills/list", lambda _: {"ok": True, "skills": []})
    with warnings.catch_warnings():
        warnings.simplefilter("error", DeprecationWarning)
        assert pai.think("Hi") == conn.think("Hi")
        assert pai.program.ls() == conn.program.ls() == [{"name": "hello"}]
        assert pai.skill.ls() == []
    with pytest.warns(DeprecationWarning, match="pai.think"):
        pai.think_fast("Hi")
    with pytest.warns(DeprecationWarning, match="pai.program.ls"):
        pai.apps()
    with pytest.warns(DeprecationWarning, match="pai.skill.ls"):
        skills.list_skills()


def test_registry_and_working_folder_are_isolated(tmp_path, monkeypatch):
    monkeypatch.setenv("PAI_HOME", str(tmp_path / "config"))
    monkeypatch.setenv("XDG_STATE_HOME", str(tmp_path / "state"))
    assert pai.robot.info() in pai.robot.ls()
    (tmp_path / "pai.py").write_text("raise RuntimeError('shadowed')")
    with pytest.raises(pai.LampError, match="working folder"):
        pai.env.test(tmp_path)
