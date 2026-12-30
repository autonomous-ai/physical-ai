"""Submit an environment you made, and open one that somebody else submitted. No simulator or site required."""
import io
import json
import shutil
import zipfile
from pathlib import Path

import pytest
from pai import cli, env_check, env_new, env_publish, env_submit, environments

SITE = "http://127.0.0.1:8800"
answers = []                                       # what the site says, one after another; the last one stays


@pytest.fixture(scope="module")
def real(tmp_path_factory):
    """What `pai env new night-desk` writes."""
    made = tmp_path_factory.mktemp("real") / "night-desk"
    made.mkdir()
    env_new._write(made, "night-desk", "Ann Lee")
    return made


@pytest.fixture
def folder(tmp_path, monkeypatch, real):
    monkeypatch.setenv("XDG_STATE_HOME", str(tmp_path / "state"))
    monkeypatch.setenv("PAI_HOME", str(tmp_path / "home"))
    monkeypatch.setenv("PAI_SITE_URL", SITE)
    monkeypatch.setenv("PAI_ENVIRONMENTS", str(tmp_path / "catalog"))
    (tmp_path / "catalog").mkdir()
    monkeypatch.chdir(tmp_path)
    made = tmp_path / "work" / "night-desk"
    shutil.copytree(real, made)
    return made


@pytest.fixture
def sent(monkeypatch):
    calls = []
    answers[:] = [{"state": "checking"}, {"state": "checking"}, {"state": "waiting", "approved": False}]

    def request(method, path, token, body=None):
        calls.append((method, path, body))
        return answers.pop(0) if len(answers) > 1 else answers[0]

    monkeypatch.setattr(env_submit, "credential", lambda: "t" * 43)
    monkeypatch.setattr(env_submit, "request", request)
    monkeypatch.setattr(env_publish, "EVERY_S", 0)
    return calls


def names(body):
    with zipfile.ZipFile(io.BytesIO(body)) as archive:
        return set(archive.namelist())


@pytest.mark.parametrize("inside", [False, True])
def test_a_valid_environment_is_sent_and_its_page_is_said(folder, sent, monkeypatch, capsys, inside):
    if inside:
        monkeypatch.chdir(folder)
    assert cli.main(["env", "submit", *([] if inside else [str(folder)])]) == 0
    (method, path, body), *asked = sent
    assert asked == [("GET", "/api/environments/night-desk/status", None)] * 2
    assert (method, path) == ("POST", "/api/environments/night-desk")
    assert {"environment.json", "challenge.json", "scene.json", "picture.jpg", "room/night-desk.ts"} <= names(body)
    assert "AGENTS.md" not in names(body)
    said = capsys.readouterr().out
    assert f"{SITE}/night-desk" in said and "Only you can see it" in said


def test_one_the_site_refuses_says_why(folder, sent, capsys):
    answers[:] = [{"state": "checking"}, {"state": "refused", "message": "The room does not draw: x\x1b[2J is not defined", "approved": True}]
    assert cli.main(["env", "submit", str(folder)]) != 0
    said = capsys.readouterr()
    assert "The room does not draw: x" in said.err and "approved version stays" in said.err and "\x1b" not in said.err and SITE not in said.out


def test_json_says_who_sees_it(folder, sent, capsys):
    assert cli.main(["env", "submit", str(folder), "--json"]) == 0
    assert json.loads(capsys.readouterr().out) == {"environment": "night-desk", "url": f"{SITE}/night-desk", "state": "waiting"}


def test_waiting_for_the_site_ends(folder, sent, monkeypatch, capsys):
    answers[:] = [{"state": "checking"}]
    monkeypatch.setattr(env_publish, "WAIT_S", -1)
    assert cli.main(["env", "submit", str(folder)]) != 0 and "still checking" in capsys.readouterr().err


@pytest.mark.parametrize("token", [None, "t" * 43])
def test_the_site_is_asked_as_whoever_is_signed_in(folder, monkeypatch, token):
    asked = []

    class Connection:
        status = 404

        def __init__(self, *args, **kwargs): pass

        def request(self, method, path, headers): asked.append(headers)

        def getresponse(self): return self

        def close(self): pass

    monkeypatch.setattr(env_submit, "signed_in", lambda: token)
    monkeypatch.setattr(env_publish.http.client, "HTTPConnection", Connection)
    assert env_publish.published("night-desk") is None
    assert asked == [{"Authorization": f"Bearer {token}"} if token else {}]
    monkeypatch.setattr(Connection, "status", 401)
    with pytest.raises(env_publish.Unreachable, match="sign-in expired. Run pai login"):
        env_publish.published("night-desk")


def test_an_invalid_one_is_not_sent(folder, sent, capsys):
    (folder / "room" / "night-desk.ts").write_text("export const nothing = 1")
    assert cli.main(["env", "submit", str(folder)]) != 0
    assert not sent and "must export build(ctx)" in capsys.readouterr().err


def test_a_dry_run_sends_nothing_and_needs_no_sign_in(folder, monkeypatch, capsys):
    for function in ("credential", "request"):
        monkeypatch.setattr(env_submit, function, lambda *args: pytest.fail("nothing may be sent"))
    assert cli.main(["env", "submit", str(folder), "--dry-run"]) == 0
    assert "Nothing sent" in capsys.readouterr().out


def test_a_secret_stays_home(folder, sent):
    (folder / "starter" / "main.py").write_text('KEY = "sk-ant-api03-' + "aB3dE6gH9k" * 9 + '"\n')
    assert cli.main(["env", "submit", str(folder)]) != 0
    assert not sent


def test_taking_it_off(folder, sent, capsys):
    assert cli.main(["env", "submit", "night-desk", "--remove"]) == 0
    assert sent == [("DELETE", "/api/environments/night-desk", None)]
    assert "off the site" in capsys.readouterr().out


@pytest.fixture
def site(folder, monkeypatch):
    """A site that has the environment."""
    files = {p.relative_to(folder).as_posix(): p.read_bytes() for p in folder.rglob("*")
             if p.is_file() and not p.relative_to(folder).as_posix().startswith("examples/") and p.suffix != ".md"}
    state = {"digest": "one", "files": files, "asked": []}

    def get(path, most):
        state["asked"].append(path)
        if path == "/api/environments/night-desk":
            return json.dumps({"id": "night-desk", "author": "Ann\x1b[31m Lee", "digest": state["digest"]}).encode()
        if path == "/api/environments/night-desk/source":
            out = io.BytesIO()
            with zipfile.ZipFile(out, "w") as archive:
                for name, data in state["files"].items():
                    archive.writestr(name, data)
            return out.getvalue()
        return None

    monkeypatch.setattr(env_publish, "_get", get)
    return state


def test_somebody_elses_code_needs_trust_then_opens(site):
    with pytest.raises(ValueError, match="--trust") as refused:
        env_publish.fetch("night-desk", False)
    assert "\x1b" not in str(refused.value) and environments.created("night-desk") is None
    assert env_publish.fetch("night-desk", True)
    here = environments.created("night-desk")
    assert env_publish.from_site("night-desk")
    assert here and (here / "starter" / "main.py").is_file() and not (here / "examples").exists()
    info, found = environments.resolve("night-desk")
    assert found == here and info["title"] == "Night Desk"
    environments.practice(here, "night-desk", 0, kind="lamp")
    assert env_publish.fetch("night-desk", False)         # the version already trusted
    site["digest"] = "two"
    with pytest.raises(ValueError, match="new version"):
        env_publish.fetch("night-desk", False)
    assert env_publish.fetch("night-desk", True)


def test_what_is_here_opens_without_a_connection(site, folder, monkeypatch):
    from pai import env_new
    monkeypatch.setattr(env_new, "bundled", lambda name: False)
    assert env_publish.bring("night-desk", True)
    here = environments.created("night-desk")

    def offline(path, most):
        raise env_publish.Unreachable("no connection")

    monkeypatch.setattr(env_publish, "_get", offline)
    assert env_publish.bring("night-desk", False) and environments.created("night-desk") == here
    with pytest.raises(env_submit.LampError, match="no connection"):
        env_publish.bring("quite-another-room", False)
    environments.remember(folder)
    monkeypatch.setattr(env_publish, "_get", lambda *a: pytest.fail("one's own environment is not asked for"))
    assert not env_publish.bring("night-desk", False)


def test_ones_own_environment_and_an_unknown_one_are_left_alone(site, folder):
    environments.remember(folder)
    assert not env_publish.fetch("night-desk", True) and not site["asked"]
    assert not env_publish.fetch("no-such-room", True)
    assert not env_publish.fetch("../night-desk", True)


def _working_folder(tmp_path, monkeypatch, name="night-desk"):
    work = tmp_path / "mine" / name
    work.mkdir(parents=True)
    (work / "main.py").write_text("pass")
    (work / ".pai-env.json").write_text(json.dumps({"name": name, "kind": "lamp"}))
    monkeypatch.chdir(work)


def test_a_room_of_the_site_that_is_not_here_says_how_to_bring_it(site, tmp_path, monkeypatch, capsys):
    _working_folder(tmp_path, monkeypatch)
    monkeypatch.setattr(env_submit, "request", lambda *a: pytest.fail("nothing may be sent"))
    assert cli.main(["env", "submit"]) != 0
    said = capsys.readouterr().err
    assert "not registered on this computer" in said and "pai env open night-desk --trust" in said
    assert "practice only" not in said
    assert env_publish.fetch("night-desk", True)            # what pai env open night-desk --trust does first
    assert cli.main(["env", "submit", "--dry-run"]) == 0


@pytest.mark.parametrize("here", [False, True])
@pytest.mark.parametrize("answer", [b"<html>Sign in to the network</html>", b"[]", b'{"id":"another-room"}'])
def test_an_answer_that_is_not_the_rooms_is_not_a_no(site, tmp_path, monkeypatch, capsys, answer, here):
    if here:
        assert env_publish.fetch("night-desk", True)
    _working_folder(tmp_path, monkeypatch)
    monkeypatch.setattr(env_publish, "_get", lambda path, most: answer)
    assert cli.main(["env", "submit", "--dry-run"]) != 0
    said = capsys.readouterr().err
    assert "Try again in a few minutes" in said and "practice only" not in said and "Submit the environment first" not in said
    assert env_publish.bring("night-desk", False) if here else environments.created("night-desk") is None


def test_the_list_says_a_room_of_the_site_is_scored(site, folder, capsys):
    environments.remember(folder)
    assert cli.main(["env", "ls"]) == 0
    assert "night-desk  [practice only]" in capsys.readouterr().out         # one's own, not from the site
    (environments._registrations() / "night-desk.json").unlink()
    assert env_publish.fetch("night-desk", True)
    assert cli.main(["env", "ls"]) == 0
    assert "night-desk  [scored]" in capsys.readouterr().out
    assert cli.main(["env", "ls", "--json"]) == 0
    assert [(e["name"], e["scored"]) for e in json.loads(capsys.readouterr().out)] == [("night-desk", True)]


@pytest.mark.parametrize("name", ["../escape.py", "/tmp/escape.py", "room/../../escape.py", "run.sh", ".pai-env.json"])
def test_nothing_lands_that_an_environment_may_not_have(site, name):
    site["files"][name] = b"x"
    with pytest.raises(env_submit.LampError, match="is not the environment"):
        env_publish.fetch("night-desk", True)
    assert environments.created("night-desk") is None


def test_the_test_folder_is_a_valid_environment(real):
    env_check._validate(real)
