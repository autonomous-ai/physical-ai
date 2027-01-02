"""`pai env ls` names the rooms of the site that count for a total, and never depends on the site."""
import json
import socket
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import pytest
from pai import cli, env_cli, env_publish, env_submit, environments

ASKS = env_publish.Counting.run                     # the real one: conftest puts another in its place
SEVEN = ["a-day-with-margaret", "dj-club", "midnight-fuse", "my-home-gym", "night-hatch", "shadow-theatre", "undertow"]
TODAY = "dj-club  [scored]  lamp  FILAMENT — Play the night\nmy-room  [practice only]  lamp  My room — Mine\n"
STRANGE = ["../up", "x\x1b[2J", "a b", "--all"]      # names that no environment has


@pytest.fixture(autouse=True)
def here(monkeypatch):
    """Two rooms on this computer to see, and one that is hidden."""
    entries = {name: {"info": dict(name=name, title=title, teaser=teaser, scored_by=by)} for name, title, teaser, by in [
        ("dj-club", "FILAMENT", "Play the night", "judge"), ("my-room", "My room", "Mine", "goals"),
        ("photo-booth", "Photo booth", "Smile", "goals")]}
    monkeypatch.setattr(environments, "catalog", lambda: {"entries": entries})
    monkeypatch.setattr(env_publish.Counting, "run", ASKS)
    monkeypatch.setattr(env_submit, "signed_in", lambda: pytest.fail("everybody may read it: no sign-in goes along"))


@pytest.fixture
def site(monkeypatch):
    """A site on this computer: what it answers, after how long, and what it was asked."""
    said = {"body": json.dumps({"environments": SEVEN, "rows": [{"name": "Ann Lee"}]}).encode(), "status": 200, "after": 0, "asked": []}
    gone = threading.Event()

    class Site(BaseHTTPRequestHandler):
        def do_GET(self):
            said["asked"].append((self.path, self.headers.get("Authorization")))
            gone.wait(said["after"])
            try:
                self.send_response(said["status"])
                self.send_header("Content-Length", str(len(said["body"])))
                self.end_headers()
                self.wfile.write(said["body"])
            except OSError:
                pass

        def log_message(self, *args): pass

    server = ThreadingHTTPServer(("127.0.0.1", 0), Site)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    monkeypatch.setenv("PAI_SITE_URL", f"http://127.0.0.1:{server.server_port}")
    yield said
    gone.set()
    server.shutdown()
    server.server_close()


def test_all_that_count_come_after_this_computers_list_filament_first_each_with_its_command(site, capsys):
    assert cli.main(["env", "ls"]) == 0
    out = capsys.readouterr().out
    assert out.startswith(TODAY)                    # as before, and the hidden ones stay hidden
    more = out[len(TODAY):].strip().splitlines()
    assert "count for your total" in more[0]
    assert more[1:] == ["  pai env open dj-club", *(f"  pai env open {name}" for name in SEVEN if name != "dj-club")]
    assert "--trust" not in out                     # opening one says first whose code it is, and then how
    assert "Ann" not in out and site["asked"] == [("/api/hackathon", None)]


def test_with_no_network_the_list_is_this_computers(monkeypatch, capsys):
    with socket.socket() as free:
        free.bind(("127.0.0.1", 0))
        port = free.getsockname()[1]
    monkeypatch.setenv("PAI_SITE_URL", f"http://127.0.0.1:{port}")
    began = time.monotonic()
    assert cli.main(["env", "ls"]) == 0
    said = capsys.readouterr()
    assert (said.out, said.err) == (TODAY, "")
    assert time.monotonic() - began < env_cli.COUNTING_S + 2     # (Windows is slow to refuse; a runner may stall)


def test_a_slow_site_holds_nothing_back_and_is_not_waited_for(site, monkeypatch, capsys):
    site["after"] = 30
    monkeypatch.setattr(env_cli, "COUNTING_S", 0.5)
    shown = []
    names = env_publish.Counting.names

    def waited(self, within):
        shown.append(capsys.readouterr().out)       # what stands there as the waiting begins
        return names(self, within)

    monkeypatch.setattr(env_publish.Counting, "names", waited)
    began = time.monotonic()
    assert cli.main(["env", "ls"]) == 0
    assert time.monotonic() - began < 5
    said = capsys.readouterr()
    assert shown == [TODAY] and (said.out, said.err) == ("", "")


@pytest.mark.parametrize("status, body", [
    (200, b"<html>Sign in to the network</html>"), (200, b"[]"), (200, b'{"rows":[]}'), (200, b'{"environments":7}'), (200, b'{"environments":[7]}'),
    (200, json.dumps({"environments": STRANGE}).encode()), (404, b""), (401, b""), (503, b""), (302, b"")])
def test_any_other_answer_names_nothing(site, capsys, status, body):
    site.update(status=status, body=body)
    assert cli.main(["env", "ls"]) == 0
    said = capsys.readouterr()
    assert (said.out, said.err) == (TODAY, "")


@pytest.mark.parametrize("flags", [["--json"], ["--robot", "lamp"]])
def test_json_and_one_robots_list_ask_nobody(site, capsys, flags):
    assert cli.main(["env", "ls", *flags]) == 0
    assert "midnight-fuse" not in capsys.readouterr().out and site["asked"] == []
