"""pai monitor: which robot, which checkout, and what it starts. No robot and no page."""
import sys
from pathlib import Path

import pytest

from pai import cli, monitor


@pytest.fixture
def checkout(tmp_path):
    (tmp_path / "monitor").mkdir()
    (tmp_path / "monitor" / "serve.py").write_text("")
    (tmp_path / "os" / "crates" / "msgs").mkdir(parents=True)
    return tmp_path


@pytest.fixture
def started(monkeypatch):
    lines = []
    monkeypatch.setattr(monitor.subprocess, "call", lambda line: lines.append(line) or 0)
    return lines


def test_it_starts_the_checkouts_own_page_for_the_named_robot(checkout, started, monkeypatch):
    inside = checkout / "os" / "crates"
    monkeypatch.chdir(inside)
    assert cli.main(["monitor", "lamp-1a2b"]) == 0
    assert started == [[sys.executable, "-B", str(Path.cwd().parents[1] / "monitor" / "serve.py"), "lamp-1a2b", "--open"]]


def test_the_port_the_ssh_command_and_no_open_go_with_it(checkout, started, monkeypatch):
    monkeypatch.chdir(checkout)
    assert cli.main(["monitor", "lamp-1a2b", "--no-open", "--port", "8791", "--ssh", "ssh me@there"]) == 0
    assert started[0][3:] == ["lamp-1a2b", "--port", "8791", "--ssh", "ssh me@there"]


@pytest.mark.parametrize("given", ["lamp-1a2b", "lamp-1a2b.local", "lamp-1a2b.local:8765", "ws://lamp-1a2b.local:8765/x"])
def test_ssh_takes_the_robots_name_alone(given):
    assert monitor.name(given) == "lamp-1a2b"


def test_outside_a_checkout_it_says_how_to_get_one(tmp_path, started, monkeypatch, capsys):
    monkeypatch.chdir(tmp_path)
    monkeypatch.setattr(monitor, "__file__", str(tmp_path / "pai" / "monitor.py"))
    assert cli.main(["monitor", "lamp-1a2b"]) == cli.USAGE
    assert "git clone" in capsys.readouterr().err
    assert started == []


def test_a_robot_saved_under_the_persons_own_name_is_found(checkout, started, monkeypatch):
    monkeypatch.chdir(checkout)
    saved = {"current": "kitchen", "robots": {"kitchen": {"model": "lamp", "host": "lamp-1a2b.local"}, "pip": {"model": "lamp", "id": "0" * 32}}}
    monkeypatch.setattr(cli.robots, "read", lambda: saved)
    for line in (["monitor", "kitchen"], ["monitor", "--robot", "kitchen"], ["monitor"]):
        assert cli.main([*line, "--no-open"]) == 0
        assert started.pop()[3:] == ["lamp-1a2b"]


@pytest.mark.parametrize("saved", [None, {"current": "pip", "robots": {"pip": {"model": "lamp", "id": "0" * 32}}}])
def test_with_no_real_robot_named_it_asks_for_one(checkout, started, monkeypatch, capsys, saved):
    monkeypatch.chdir(checkout)
    monkeypatch.setattr(cli.robots, "read", lambda: saved)
    assert cli.main(["monitor"]) == cli.USAGE
    assert "lamp-1a2b" in capsys.readouterr().err
    assert started == []


def test_ctrl_c_ends_it_and_warns_of_nothing(checkout, monkeypatch, capsys):
    monkeypatch.chdir(checkout)

    def stopped(line):
        raise KeyboardInterrupt

    monkeypatch.setattr(monitor.subprocess, "call", stopped)
    assert cli.main(["monitor", "lamp-1a2b"]) == 0
    assert capsys.readouterr().err == ""
