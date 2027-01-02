"""The named robot CLI only uses isolated state and loopback test bridges."""
from contextlib import closing
import json
import shutil
import socket
import time
import urllib.request

import pytest

import pai
from pai import cli, client, robot_cli, robots, sim_background, testing
from pai.testing import lamp_bridge


@pytest.fixture(autouse=True)
def isolated(monkeypatch, tmp_path):
    monkeypatch.setenv("PAI_HOME", str(tmp_path / "user config"))
    monkeypatch.setenv("XDG_STATE_HOME", str(tmp_path / "user state"))
    for key in ("ROBOT", "PAI_ROBOT_ID", "PAI_ROBOT_MODEL"):
        monkeypatch.delenv(key, raising=False)


@pytest.fixture
def command(capsys):
    def run(*args):
        assert cli.main(["robot", *args, "--json"]) == 0
        return json.loads(capsys.readouterr().out)
    return run


def test_lifecycle_two_workers_and_rename(command):
    assert command("ls") == [dict(name="lamp", model="lamp", address="", virtual=True, current=True)]
    try:
        a = command("start", "lamp")
        b = command("new", "lamp")
        assert b["name"] == "lamp-2" and b["address"] != a["address"]
        assert command("start", b["name"]) == b
        assert command("use", b["name"])["current"]
        assert command("rename", "lamp-2", "desk")["address"] == b["address"]
        assert command("info")["name"] == "desk"
        assert command("info", "--robot", "lamp") == dict(a, current=False)
        assert robots.default() == (b["address"], "saved")
        assert command("stop", "lamp")["address"] == ""
        assert robot_cli.resolve("desk").address == b["address"]
        assert command("rm", "desk") == {"removed": "desk"}
        assert command("info")["name"] == "lamp"
    finally:
        for row in command("ls"):
            if row["address"]:
                command("stop", row["name"])


@pytest.fixture
def viewer(monkeypatch, tmp_path):
    """A small build of the viewer. Returns where the lamp keeps its own copy."""
    pages = tmp_path / "pages"
    (pages / "assets").mkdir(parents=True)
    (pages / "index.html").write_text("<title>the viewer</title>")
    (pages / "assets" / "main.js").write_text("// the lamp")
    monkeypatch.setattr(testing, "mirror_pages", lambda: pages)
    with robots.registry() as db:
        ident = db["robots"]["lamp"]["id"]
    return sim_background.folder(ident) / "environment-viewer"


def page(row, path=""):
    with urllib.request.urlopen(f"http://{row['address']}/{path}", timeout=5) as answer:
        return answer.read().decode()


def test_new_robot_shows_the_viewer_at_its_address(command, viewer):
    row = command("new", "lamp", "desk")
    try:
        assert page(row) == "<title>the viewer</title>"
        assert page(row, "assets/main.js") == "// the lamp"
    finally:
        command("stop", "desk")


def test_empty_page_from_an_older_kit_is_filled_at_the_next_start(command, viewer):
    viewer.mkdir(parents=True)
    (viewer / "index.html").touch()
    row = command("start", "lamp")
    try:
        assert page(row) == "<title>the viewer</title>"
    finally:
        command("stop", "lamp")


def test_an_opened_room_stays_after_a_restart(command, viewer):
    viewer.mkdir(parents=True)
    (viewer / "index.html").write_text("a room")
    row = command("start", "lamp")
    try:
        assert page(row) == "a room"
        assert not (viewer / "assets").exists()
    finally:
        command("stop", "lamp")


def test_an_interrupted_copy_starts_over(viewer, monkeypatch):
    viewer.mkdir(parents=True)
    copy = shutil.copyfile

    def interrupted(source, target, **options):
        if target == viewer / ".index.html.new":
            raise KeyboardInterrupt
        return copy(source, target, **options)

    monkeypatch.setattr(shutil, "copyfile", interrupted)
    with pytest.raises(KeyboardInterrupt):
        robot_cli._show_viewer(viewer)
    assert (viewer / "assets" / "main.js").is_file()
    assert not (viewer / "index.html").exists()
    monkeypatch.setattr(shutil, "copyfile", copy)
    robot_cli._show_viewer(viewer)
    assert (viewer / "index.html").read_text() == "<title>the viewer</title>"


def test_without_a_viewer_build_the_robot_still_starts(command, viewer, monkeypatch):
    monkeypatch.setattr(testing, "mirror_pages", lambda: None)
    row = command("start", "lamp")
    try:
        assert page(row) == ""
    finally:
        command("stop", "lamp")


def test_add_probes_bridge_select_nods_then_forget(command, monkeypatch):
    calls = []
    with closing(lamp_bridge(metadata={"robot_kind": "reachy-mini"})) as bridge:
        address = f"127.0.0.1:{bridge.port}"
        row = command("add", "mini", address)
        assert not row["virtual"] and row["model"] == "reachy-mini"
        assert not row["current"]
        monkeypatch.setattr(client.Lamp, "gesture", lambda self, name, **kw: calls.append(name))
        assert command("use", "--robot", "mini")["current"]
        assert calls == ["nod"]
        assert robot_cli.resolve() == ("mini", "reachy-mini", address)
        assert not robot_cli.is_virtual()
        assert robot_cli.resolve(virtual=True).name == "lamp"
        assert cli.main(["robot", "stop", "mini"]) != 0
        assert robot_cli.resolve("mini").address == address
    assert cli.main(["robot", "use", "mini"]) != 0
    assert robot_cli.resolve().name == "mini"
    assert cli.main(["robot", "rm", "mini"]) == 0
    assert robot_cli.resolve().name == "lamp"


def test_environment_auto_create_once_no_explicit_substitution():
    options = dict(virtual=True, models=["reachy-mini"], create=True)
    mini = robot_cli.resolve(**options)
    assert mini == ("reachy-mini", "reachy-mini", "")
    assert robot_cli.resolve(**options) == mini
    for name in ("lamp", "typo", "127.0.0.1:8765"):
        with pytest.raises(ValueError):
            robot_cli.resolve(name, **options)
    assert len(robots.read()["robots"]) == 2


def test_bad_names_and_conflicting_requests_preserve_registry(command):
    command("ls")
    before = robots.read()
    for args in (["rename", "lamp", "../x"], ["new", "lamp", "lamp"], ["rm"],
                 ["use", "lamp", "--robot", "other"], ["info", "unknown"]):
        assert cli.main(["robot", *args]) != 0
        assert robots.read() == before


def test_failed_start_does_not_register_robot(monkeypatch):
    def fail(options):
        raise sim_background.SimFailed("occupied")
    monkeypatch.setattr(sim_background, "start", fail)
    assert cli.main(["robot", "new", "lamp", "failed"]) != 0
    assert robot_cli.resolve().name == "lamp"
    assert "failed" not in robots.read()["robots"]


def test_corrupt_registry_is_never_overwritten(command):
    command("ls")
    path = robots._file()
    path.write_text("broken", encoding="utf-8")
    with pytest.raises(ValueError, match="Cannot read"):
        robot_cli.resolve()
    assert path.read_text() == "broken"


def test_ambiguous_address_is_rejected_before_connect(monkeypatch):
    monkeypatch.setattr(robots.socket, "getaddrinfo", lambda *a, **kw: [
        (None, None, None, None, (f"192.0.2.{n}", 8765)) for n in (1, 2)])
    with pytest.raises(ValueError, match="multiple addresses"):
        robots.probe("mini")


def test_one_ipv4_address_beside_ipv6_is_one_robot(monkeypatch):
    monkeypatch.setattr(robots.socket, "getaddrinfo", lambda *a, **kw: [
        (None, None, None, None, (at, 8765)) for at in ("fe80::1", "2001:db8::1", "192.0.2.1")])
    monkeypatch.setattr(robots, "identify", lambda target: "lamp")
    assert robots.probe("lamp-1a2b") == ("lamp-1a2b.local", "lamp")


@pytest.fixture
def on_network(monkeypatch):
    """A lamp that answers at lamp-1a2b.local, and no other."""
    with closing(lamp_bridge(metadata={"robot_kind": "lamp"})) as bridge:
        real = client.connect
        asked = []

        def connect(target, **options):
            asked.append(target)
            return real(f"127.0.0.1:{bridge.port}" if target in ("lamp-1a2b.local", "192.0.2.1:8765") else target, **options)

        look_up = robots.socket.getaddrinfo

        def found(host, *rest, **options):
            if host == "127.0.0.1":
                return look_up(host, *rest, **options)
            if host != "lamp-1a2b.local":
                raise robots.socket.gaierror(-2, "Name or service not known")
            return [(None, None, None, None, ("192.0.2.1", 8765))]

        monkeypatch.setattr(client, "connect", connect)
        monkeypatch.setattr(robots.socket, "getaddrinfo", found)
        monkeypatch.setattr(client.Lamp, "gesture", lambda self, name, **kw: None)
        yield asked


@pytest.mark.parametrize("typed", ["lamp-1a2b", "lamp-1a2b.local"])
def test_use_adds_a_lamp_by_its_network_name(typed, command, on_network, capsys):
    assert cli.main(["robot", "use", typed]) == 0
    out, err = capsys.readouterr()
    assert err == "Looking for lamp-1a2b on your network...\nAdded to your robots: lamp-1a2b\n" and out.startswith("* lamp-1a2b  lamp  real  lamp-1a2b.local")
    assert robots.read()["robots"]["lamp-1a2b"] == {"model": "lamp", "host": "lamp-1a2b.local"}
    command("use", "lamp")
    assert command("use", typed)["name"] == "lamp-1a2b"
    assert len(robots.read()["robots"]) == 2
    command("stop", "lamp")


def test_use_knows_a_lamp_added_under_another_name(command, on_network):
    command("add", "kitchen-lamp", "lamp-1a2b.local")
    assert command("use", "lamp-1a2b")["name"] == "kitchen-lamp"
    assert len(robots.read()["robots"]) == 2


def test_use_says_it_is_looking_before_it_looks(command, on_network, monkeypatch, capsys):
    command("ls")
    said = []
    probe = robots.probe

    def look(name):
        said.append(capsys.readouterr())
        return probe(name)

    monkeypatch.setattr(robots, "probe", look)
    assert command("use", "lamp-1a2b")["current"]  # --json: one object on stdout, nothing else
    assert [(each.out, each.err) for each in said] == [("", "Looking for lamp-1a2b on your network...\n")]
    command("use", "lamp-1a2b")
    assert len(said) == 1  # already one of your robots: nothing is looked for


def test_use_says_what_to_do_when_the_lamp_isnt_there(command, on_network, monkeypatch, capsys):
    command("ls")
    assert cli.main(["robot", "use", "lamp-9z9z"]) == cli.UNREACHABLE
    said = capsys.readouterr().err
    # It may also be a slip in one of their own names, as lamp-kidz for lamp-kids.
    assert "wasn't found on this network" in said and "your own robots, run pai robot ls" in said
    assert cli.main(["robot", "use", "127.0.0.1:1"]) == cli.UNREACHABLE
    assert "Connect SDK" in capsys.readouterr().err
    assert list(robots.read()["robots"]) == ["lamp"] and robots.read()["current"] == "lamp"


def test_a_mistyped_name_asks_the_network_nothing(command, on_network, capsys):
    assert cli.main(["robot", "use", "my-lmap"]) == cli.USAGE
    assert "pai robot ls" in capsys.readouterr().err and not on_network
    assert cli.main(["robot", "info", "lamp-1a2b"]) == cli.USAGE
    assert "run pai robot use lamp-1a2b" in capsys.readouterr().err and not on_network


class Names:
    """A network's names as a Mac looks them up: an address it doesn't get an answer for takes ``wait`` s."""

    def __init__(self, monkeypatch, ipv4=None, ipv6=None, wait=1.0):
        self.ipv4, self.ipv6, self.wait, self.asked, self.connected = ipv4, ipv6, wait, [], []
        monkeypatch.setattr(robots.socket, "getaddrinfo", self.look_up)
        monkeypatch.setattr(robots, "identify", lambda at: self.connected.append(at) or "lamp")

    def look_up(self, host, port, family=0, kind=0, *rest):
        self.asked.append(family)
        found = [(each, kind, 6, "", (address, port)) for each, address in
                 ((socket.AF_INET, self.ipv4), (socket.AF_INET6, self.ipv6)) if address and family in (0, each)]
        if family != socket.AF_INET or not self.ipv4:
            time.sleep(self.wait)
        if not found:
            raise socket.gaierror(8, "nodename nor servname provided, or not known")
        return found


def test_a_robots_name_is_looked_up_once_and_never_waits_for_ipv6(monkeypatch):
    # 2 Jan, pai robot use on a Mac: 5 s for the IPv6 address, and again to connect, 12 s in all.
    names = Names(monkeypatch, ipv4="192.0.2.7", ipv6="fe80::7")
    started = time.monotonic()
    assert robots.probe("lamp-1a2b") == ("lamp-1a2b.local", "lamp")  # kept by its name: its address may change
    assert time.monotonic() - started < 0.5
    assert names.connected == ["192.0.2.7:8765"]
    assert robots.probe("lamp-1a2b:9000")[0] == "lamp-1a2b.local:9000" and names.connected[-1] == "192.0.2.7:9000"


def test_a_robot_with_an_ipv6_address_alone_is_found(monkeypatch):
    names = Names(monkeypatch, ipv6="2001:db8::7", wait=0.05)
    assert robots.probe("lamp-1a2b") == ("lamp-1a2b.local", "lamp")
    assert names.connected == ["lamp-1a2b.local"]


def test_a_name_nobody_has_is_said_after_one_wait(monkeypatch):
    names = Names(monkeypatch, wait=0.5)
    started = time.monotonic()
    with pytest.raises(pai.NotConnected, match="cannot resolve lamp-0000.local") as said:
        robots.probe("lamp-0000")
    assert time.monotonic() - started < 0.9 and names.connected == []
    assert isinstance(said.value.__cause__, socket.gaierror)


def test_working_folder_follows_rename_but_never_name_reuse(command, monkeypatch, tmp_path):
    command("ls")
    key = robots.read()["robots"]["lamp"]["id"]
    project = dict(name="photo-booth", robot_name="lamp", robot_id=key, kind="lamp")
    monkeypatch.chdir(tmp_path)
    (tmp_path / ".pai-env.json").write_text(json.dumps(project), encoding="utf-8")
    command("rename", "--robot", "lamp", "stage")
    with robots.registry() as db:
        robots.add(db, "lamp", "lamp")
    assert robot_cli.project_robot(project).name == "stage"
    assert robot_cli.project_robot(project, "stage").name == "stage"
    with pytest.raises(ValueError, match="uses stage"):
        robot_cli.project_robot(project, "lamp")
    assert cli.main(["env", "submit", "--robot", "lamp", "--dry-run"]) == 2
    assert cli.main(["robot", "rm", "stage"]) == 0
    with pytest.raises(ValueError, match="removed"):
        robot_cli.project_robot(project)


def test_created_sources_follow_the_user_across_robot_switches(tmp_path, monkeypatch):
    from pai import environments
    monkeypatch.chdir(tmp_path)
    with robots.registry() as db:
        robots.add(db, "lamp", "desk")
    assert cli.main(["env", "new", "night-desk", "--robot", "desk"]) == 0
    monkeypatch.delenv("PAI_ROBOT_ID", raising=False)
    assert environments.resolve("night-desk")[1] == tmp_path / "environments/night-desk"
    assert cli.main(["env", "fork", "night-desk", "other-desk", "--robot", "lamp"]) == 0
    robot_cli.resolve("desk")
    assert environments.resolve("other-desk")[1] == tmp_path / "environments/other-desk"


def test_first_reachy_start_fetches_the_model_but_listing_does_not(command, monkeypatch):
    from pai import reachy_body
    fetches = []
    monkeypatch.setattr(reachy_body, "model_path", lambda *, fetch=False: fetches.append(fetch))
    monkeypatch.setattr(sim_background, "start", lambda options: ({"robot": "127.0.0.1:8765"}, True))
    command("new", "reachy-mini", "mini")
    command("ls")
    assert fetches == [True]
    command("start", "mini")
    assert fetches == [True, True]


def test_selected_robot_does_not_rescope_the_process(monkeypatch):
    import os

    with robots.registry() as db:
        current = db["robots"][db["current"]]["id"]
    monkeypatch.setenv("PAI_ROBOT_ID", "a" * 32)

    def lookup(ident):
        assert ident == current
        assert os.environ["PAI_ROBOT_ID"] == "a" * 32
        return "127.0.0.1:8765"

    monkeypatch.setattr(sim_background, "background_address", lookup)
    assert robots.selected() == "127.0.0.1:8765"


def test_rc9_selection_migrates_once_and_say_reaches_that_bridge(tmp_path, monkeypatch):
    monkeypatch.setenv("XDG_CONFIG_HOME", str(tmp_path))
    old = tmp_path / "pai" / "robot"
    old.parent.mkdir()
    with closing(lamp_bridge()) as bridge:
        target = f"127.0.0.1:{bridge.port}"
        old.write_text(target + "\n")
        assert robots.selected() == target
        calls = []
        bridge.add_service("voice/say", lambda data: calls.append(data["text"]) or {"outcome": "spoken"})
        assert cli.main(["say", "Hello"]) == 0
        assert calls == ["Hello"]
        old.write_text("other.local\n")
        assert robot_cli.resolve().address == target
        assert robots.selected() == target


def test_registry_retries_a_busy_lock(monkeypatch):
    calls = []

    def busy(fd):
        calls.append(fd)
        if len(calls) == 1:
            raise BlockingIOError

    monkeypatch.setattr(sim_background, "_exclusive", busy)
    with robots.registry() as db:
        assert db["current"] == "lamp"
    assert len(calls) == 2


@pytest.mark.parametrize("old, replacement", [
    ("deploy", "pai program deploy"), ("mirror", "pai env open live"),
    ("echo", "pai topic sub"), ("sim", "pai robot start"), ("slow", "pai think --slow"),
])
def test_old_names_explain_without_running(old, replacement, capsys):
    with pytest.raises(SystemExit) as e:
        cli.main([old])
    assert e.value.code == 2
    assert replacement in capsys.readouterr().err
    assert not robots.read()


def test_connect_by_registered_name_overrides_environment_without_reselecting(command, monkeypatch):
    import pai

    with closing(lamp_bridge(metadata={"robot_kind": "lamp"})) as bridge:
        address = f"127.0.0.1:{bridge.port}"
        command("add", "my-lamp", address)
        monkeypatch.setenv("ROBOT", "127.0.0.1:1")
        with pai.connect("my-lamp") as robot:
            assert "voice/say" in robot.services()
        with pytest.raises(pai.NotConnected, match="pai robot start lamp"):
            pai.connect("lamp")
        assert robots.read()["current"] == "lamp"
        assert robots.named_address("kitchen") == "kitchen"
        assert robots.named_address(address) == address


def test_use_commits_before_nod_and_preserves_selection_on_connection_failure(command, monkeypatch):
    from pai.errors import Timeout

    def stuck(self, name, **options):
        assert name == "nod"
        assert robot_cli.resolve().name == "desk"  # registry lock already released
        raise Timeout("gesture still pending")

    with closing(lamp_bridge(metadata={"robot_kind": "lamp"})) as bridge:
        command("add", "desk", f"127.0.0.1:{bridge.port}")
        monkeypatch.setattr(client.Lamp, "gesture", stuck)
        row = command("use", "desk")
        assert row["current"] and "gesture still pending" in row["warning"]
    with robots.registry() as db:
        db["current"] = "lamp"
    assert cli.main(["robot", "use", "desk"]) == cli.UNREACHABLE
    assert robot_cli.resolve().name == "lamp"


@pytest.mark.parametrize("action", ["new", "add", "ls"])
def test_no_target_flag_in_registry_help(action, capsys):
    with pytest.raises(SystemExit) as done:
        cli.main(["robot", action, "--help"])
    assert done.value.code == 0
    assert "--robot" not in capsys.readouterr().out


def test_missing_environment_and_nested_sources_are_usage_errors(tmp_path, monkeypatch, capsys):
    monkeypatch.chdir(tmp_path)
    assert cli.main(["env", "check", "missing", "--json"]) == 2
    assert "environment.json" in json.loads(capsys.readouterr().out)["error"]
    (tmp_path / ".pai-env.json").write_text("{}")
    assert cli.main(["env", "check", ".", "--json"]) == 2
    assert "pai env test" in json.loads(capsys.readouterr().out)["error"]
    assert cli.main(["env", "new", "desk-bell", "--json"]) == 2
    assert "outside" in json.loads(capsys.readouterr().out)["error"]
    assert not (tmp_path / "environments").exists()


@pytest.mark.parametrize("model", ["lamp", "reachy-mini"])
def test_capabilities_are_discoverable_offline(capsys, monkeypatch, model):
    monkeypatch.setattr(robots, "read", lambda: {"current": "demo", "robots": {"demo": {"model": model}}})
    assert cli.main(["topic", "info", "body/capabilities", "--json"]) == 0
    info = json.loads(capsys.readouterr().out)
    assert info["kind"] == "latest" and info["example"]["kind"] == model
    assert info["example"]["light"] == (model == "lamp")


def test_replay_declines_a_mismatched_model_before_opening(monkeypatch, capsys):
    from pai import env_replay
    monkeypatch.setattr(env_replay, "recording", lambda _: ("dj-club", {"robot_kind": "reachy-mini"}))
    assert cli.main(["env", "replay", "--robot", "lamp", "--json"]) == 2
    assert "reachy-mini" in json.loads(capsys.readouterr().out)["error"]


@pytest.mark.parametrize(("argv", "hint"), [
    (["env", "opne", "dj-club"], "pai env open"),
    (["robot", "list"], "pai robot ls"),
    (["login", "--site"], "pai login"),
    (["env", "new", "clone", "--from", "dj-club"], "pai env fork"),
])
def test_wrong_spellings_offer_a_fix_without_running(argv, hint, capsys):
    with pytest.raises(SystemExit) as done:
        cli.main([*argv, "--json"])
    assert done.value.code == 2
    assert hint in json.loads(capsys.readouterr().out)["error"]


def test_new_reachy_without_kinematics_suggests_extra_before_start(monkeypatch, capsys):
    from types import SimpleNamespace
    from pai import reachy_body

    monkeypatch.setattr(reachy_body, "sys", SimpleNamespace(version_info=(3, 12)))
    monkeypatch.setattr(reachy_body, "find_spec", lambda name: None)
    monkeypatch.setattr(sim_background, "start", lambda *a: pytest.fail("started without kinematics"))
    assert cli.main(["robot", "new", "reachy-mini", "mini", "--json"]) == 2
    assert "pip install 'physical-ai-sdk[reachy]'" in json.loads(capsys.readouterr().out)["error"]
