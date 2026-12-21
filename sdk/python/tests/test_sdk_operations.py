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
    with pytest.warns(DeprecationWarning, match="pai.think") as seen:
        assert conn.think_fast("Hi") == pai.think("Hi")
    assert seen[0].filename == __file__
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


@pytest.mark.parametrize("name, internal, replacement, args", [
    ("think_fast", "_fast", "pai.think", ("hi",)),
    ("think_slow", "_slow", "pai.think(text, slow=True)", ("plan",)),
    ("deploy", "_program_deploy", "pai.program.deploy", ("hello.py",)),
    ("apps", "_program_ls", "pai.program.ls", ()),
    ("logs", "_program_logs", "pai.program.logs", ("hello",)),
    ("start_app", "_program_start", "pai.program.start", ("hello",)),
    ("stop_app", "_program_stop", "pai.program.stop", ("hello",)),
    ("remove_app", "_program_rm", "pai.program.rm", ("hello",)),
])
def test_legacy_module_warning_points_to_caller(monkeypatch, conn, name, internal, replacement, args):
    import inspect

    monkeypatch.setattr(conn, internal, lambda *a, **kw: "ok")
    with warnings.catch_warnings(record=True) as seen:
        warnings.simplefilter("always", DeprecationWarning)
        caller = inspect.currentframe().f_lineno + 1
        assert getattr(pai, name)(*args) == "ok"
    warning, = seen
    assert warning.category is DeprecationWarning
    assert (warning.filename, warning.lineno) == (__file__, caller)
    assert replacement in str(warning.message)
