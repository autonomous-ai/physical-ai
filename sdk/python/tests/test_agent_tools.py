"""The robot's tools for an agent: the one list's, each call through the door."""

import io
import json
import tempfile
import threading
from contextlib import contextmanager
from pathlib import Path

import pytest
from websockets.sync.server import unix_serve

from pai import agent_tools
from pai._catalog import catalog
from pai.agent_tools import AgentTools, ControlDoor
from pai.errors import NotConnected
from pai.mcp_server import serve


def ask(door, *calls):
    """What the server answers to these, over its own wire."""
    lines = b"".join(
        json.dumps({"jsonrpc": "2.0", "id": ident, "method": method, "params": params}).encode() + b"\n"
        for ident, (method, params) in enumerate(calls)
    )
    out = io.BytesIO()
    serve(AgentTools(lambda: door), io.BytesIO(lines), out, at_once=None)
    answers = {answer["id"]: answer for answer in map(json.loads, out.getvalue().splitlines())}
    return [answers[ident] for ident in range(len(calls))]


def never(task, name, args):
    raise AssertionError(f"{name} went to the door")


def test_an_agent_is_shown_its_own_tools_and_all_of_them():
    [listed] = ask(never, ("tools/list", {}))
    shown = {tool["name"]: tool for tool in listed["result"]["tools"]}
    assert list(shown) == [tool["name"] for tool in catalog()["tools"] if "agent" in tool["inputs"]]
    assert "move" in shown and not {"forget", "recall", "set_setting", "start_task"} & set(shown)
    assert "seconds" in shown["light"]["inputSchema"]["required"]


def test_a_call_goes_through_the_door_as_it_was_made():
    went = []

    def door(task, name, args):
        went.append((task, name, args))
        return {"ok": True, "result": {"state": "done"}}

    args = {"moves": [{"name": "nod"}]}
    [answer] = ask(door, ("tools/call", {"name": "move", "arguments": {**args, "_task": 7}}))
    assert went == [(7, "move", args)]
    assert answer["result"] == {"content": [{"type": "text", "text": '{"state": "done"}'}], "isError": False}


def test_a_refusal_is_told_with_its_reason():
    [answer] = ask(lambda task, name, args: {"ok": False, "why": "stopped"}, ("tools/call", {"name": "move", "arguments": {"_task": 7}}))
    assert not answer["result"]["isError"]
    assert "move wasn't done: stopped" in answer["result"]["content"][0]["text"]


@pytest.mark.parametrize(("name", "inputs"), [
    ("status", {"of": "accounts"}),
    ("account", {"service": "google_calendar", "what": "events", "with": {"day": "today"}}),
    ("account_change", {"service": "gmail", "what": "save_draft", "with": {"subject": "Friday", "text": "Lunch?"}}),
])
def test_an_unverified_owner_tells_nothing_about_the_connection(name, inputs):
    went = []

    def door(task, tool, args):
        went.append((task, tool))
        return {"ok": False, "why": "not_the_owner"}

    [answer] = ask(door, ("tools/call", {"name": name, "arguments": {**inputs, "_task": 7}}))
    assert went == [(7, name)]
    assert not answer["result"]["isError"]
    assert json.loads(answer["result"]["content"][0]["text"]) == (
        f"{name} wasn't done: I couldn't verify that you're the account owner. "
        "I don't know whether the account is connected."
    )


@pytest.mark.parametrize("why", [
    "Google Calendar isn't linked to this lamp yet. It can be linked in the app: "
    "open this lamp, then Settings, then Linked accounts.",
    "The provider refused the lamp's link.",
])
def test_other_account_failures_keep_the_services_reason(why):
    args = {"_task": 7, "service": "google_calendar", "what": "events", "with": {"day": "today"}}
    [answer] = ask(lambda *_: {"ok": False, "why": why}, ("tools/call", {"name": "account", "arguments": args}))
    assert json.loads(answer["result"]["content"][0]["text"]) == f"account wasn't done: {why}"


@pytest.mark.parametrize(("name", "inputs"), [
    ("status", {"of": "accounts"}),
    ("account", {"service": "google_calendar", "what": "events", "with": {"day": "today"}}),
    ("account_change", {"service": "gmail", "what": "save_draft", "with": {"subject": "Friday", "text": "Lunch?"}}),
])
def test_away_does_not_diagnose_the_provider(name, inputs):
    with control(lambda ws, frame: say(ws, frame, answer={"ok": False, "why": "away"})) as (path, heard):
        tools = AgentTools(lambda: ControlDoor(socket=path))
        try:
            answer = tools.result(name, {**inputs, "_task": 7})
        finally:
            tools.close()
    assert [frame["op"] for frame in heard] == ["hello", "tool.call"]
    assert not answer["isError"]
    text = json.loads(answer["content"][0]["text"])
    assert "lamp couldn't get an answer from its account tool" in text
    assert "I don't know whether the account is linked" in text
    assert "away" not in text


@pytest.mark.parametrize(("name", "args", "why", "expected"), [
    ("account", {"service": "gmail", "what": "recent"}, "not_agreed", "Check its permissions in the app"),
    ("account_change", {"service": "gmail", "what": "save_draft"}, "not_in_skill", "isn't covered"),
    ("status", {"of": "light"}, "away", "status wasn't done: away"),
])
def test_account_permissions_are_distinct_from_the_link(name, args, why, expected):
    [answer] = ask(lambda *_: {"ok": False, "why": why},
                   ("tools/call", {"name": name, "arguments": {**args, "_task": 7}}))
    text = json.loads(answer["result"]["content"][0]["text"])
    assert expected in text
    assert "linked" not in text


def test_an_unconfirmed_change_is_not_reported_as_a_refusal():
    reply = {"ok": False, "why": "No answer came.", "unsure": True, "result": {"they_said": "Yes.", "yes": True}}
    with control(lambda ws, frame: say(ws, frame, answer=reply)) as (path, heard):
        tools = AgentTools(lambda: ControlDoor(socket=path))
        try:
            answer = tools.result("account_change", {"_task": 7, "service": "gmail", "what": "send_mail"})
        finally:
            tools.close()
    assert [frame["op"] for frame in heard] == ["hello", "tool.call"]
    assert not answer["isError"]
    words = json.loads(answer["content"][0]["text"])
    assert "wasn't done" not in words
    assert "may have gone through" in words and "Check before trying again" in words
    assert "No answer came." in words and '"yes": true' in words


def test_an_answer_without_ok_is_no_success():
    [answer] = ask(lambda task, name, args: {}, ("tools/call", {"name": "see", "arguments": {"_task": 7}}))
    assert "see wasn't done" in answer["result"]["content"][0]["text"]


def test_a_picture_comes_as_a_picture():
    door = lambda task, name, args: {"ok": True, "result": {"at": "left"}, "pictures": ["/9j/"]}
    [answer] = ask(door, ("tools/call", {"name": "look", "arguments": {"at": "left", "_task": 7}}))
    assert answer["result"]["content"][1] == {"type": "image", "data": "/9j/", "mimeType": "image/jpeg"}


def test_a_tool_that_is_not_an_agents_never_reaches_the_door():
    [answer] = ask(never, ("tools/call", {"name": "forget", "arguments": {"words": ["party"]}}))
    assert answer["error"]["message"] == "no tool forget"


@contextmanager
def control(answer):
    """A stand-in for pai-control's door: it welcomes, takes the hello, and `answer`s each frame."""
    heard = []

    def talk(ws):
        ws.send(json.dumps({"welcome": True}))
        for line in ws:
            heard.append(json.loads(line))
            answer(ws, heard[-1])

    # A short folder: a unix socket's path may be about 100 bytes.
    with tempfile.TemporaryDirectory(dir="/tmp") as folder:
        path = str(Path(folder) / "c.sock")
        with unix_serve(talk, path) as server:
            threading.Thread(target=server.serve_forever, daemon=True).start()
            yield path, heard
            server.shutdown()


def say(ws, frame, **said):
    ws.send(json.dumps({"re": frame["id"], "ok": True, **said}))


def test_the_door_is_told_with_each_call_which_work_it_is_for():
    with control(lambda ws, frame: say(ws, frame, answer={"ok": True, "result": {"done": ["nod"]}})) as (path, heard):
        door = ControlDoor(socket=path, token="t")
        assert door(7, "move", {"moves": [{"name": "nod"}]}) == {"ok": True, "result": {"done": ["nod"]}}
        door.close()
    assert (heard[0]["op"], heard[0]["token"]) == ("hello", "t") and "task" not in heard[0]
    assert heard[1] == {"id": 2, "op": "tool.call", "name": "move", "task": 7, "args": {"moves": [{"name": "nod"}]}}


def test_a_stop_gets_through_while_a_move_plays_and_each_has_its_own_answer():
    moves, moving = [], threading.Event()

    def answer(ws, frame):
        if frame.get("name") == "move":
            moves.append(frame)
            moving.set()
        elif frame.get("name") == "stop":
            say(ws, frame, answer={"ok": True, "result": {}})
            say(ws, moves[0], answer={"ok": False, "why": "stopped", "result": {"done": ["nod"]}})
        else:
            say(ws, frame)

    with control(answer) as (path, _):
        door = ControlDoor(socket=path)
        came = []
        move = threading.Thread(target=lambda: came.append(AgentTools(lambda: door).result("move", {"_task": 7})))
        move.start()
        assert moving.wait(5)
        assert door(7, "stop", {})["ok"] is True
        move.join(5)
        door.close()
    assert not came[0]["isError"]
    assert json.loads(came[0]["content"][0]["text"]) == 'move wasn\'t done: stopped (so far: {"done": ["nod"]})'


def test_a_call_the_door_does_not_take_says_why():
    def answer(ws, frame):
        if frame["op"] == "hello":
            say(ws, frame)
        else:
            ws.send(json.dumps({"re": frame["id"], "ok": False, "error": {"code": "bad_request", "why": "no way"}}))

    with control(answer) as (path, _):
        door = ControlDoor(socket=path)
        assert door(7, "move", {}) == {"ok": False, "why": "no way"}
        door.close()


def test_a_door_that_closes_leaves_no_call_waiting():
    def answer(ws, frame):
        say(ws, frame) if frame["op"] == "hello" else ws.close()

    with control(answer) as (path, _):
        door = ControlDoor(socket=path)
        for _ in range(2):  # the one under way, and the next
            with pytest.raises(NotConnected):
                door(7, "move", {})


def test_a_refused_hello_and_no_door_at_all_are_not_connected():
    with control(lambda ws, frame: ws.send(json.dumps({"re": 1, "ok": False, "error": {"code": "auth"}}))) as (path, _):
        with pytest.raises(NotConnected, match="auth"):
            ControlDoor(socket=path)
    with pytest.raises(NotConnected):
        ControlDoor(socket="/tmp/no-such-door.sock")


def test_any_number_of_works_go_by_one_door():
    # pai-control holds 16 at once: with a door for each work, the 17th had no robot.
    with control(lambda ws, frame: say(ws, frame, answer={"ok": True, "result": {}})) as (path, heard):
        tools = AgentTools(lambda: ControlDoor(socket=path))
        for task in range(1, 41):
            assert not tools.result("see", {"_task": task})["isError"]
        tools.close()
    assert [frame["op"] for frame in heard].count("hello") == 1
    assert [frame["task"] for frame in heard if frame["op"] == "tool.call"] == list(range(1, 41))


def test_a_stop_goes_past_any_number_of_acts_under_way():
    stopped = threading.Event()

    def door(task, name, args):
        if name == "stop":
            stopped.set()
        return {"ok": stopped.wait(10)}

    moves = [("tools/call", {"name": "move", "arguments": {"_task": task}}) for task in range(12)]
    answers = ask(door, *moves, ("tools/call", {"name": "stop", "arguments": {"_task": 3}}))
    assert not [answer for answer in answers if "wasn't done" in answer["result"]["content"][0]["text"]]


def test_those_who_wait_for_a_door_that_does_not_answer_hear_it_of_one_try(monkeypatch):
    monkeypatch.setattr(agent_tools, "HELLO_WITHIN", 1.0)
    asked, tries = threading.Event(), []

    def answer(ws, frame):
        tries.append(frame)
        asked.set()
        if len(tries) > 1:
            say(ws, frame, answer={"ok": True, "result": {}})

    with control(answer) as (path, _):
        tools, came = AgentTools(lambda: ControlDoor(socket=path)), []
        see = lambda task: came.append(tools.result("see", {"_task": task}))
        waiting = [threading.Thread(target=see, args=(task,)) for task in (7, 8, 9)]
        waiting[0].start()
        assert asked.wait(5)
        for other in waiting[1:]:
            other.start()
        for one in waiting:
            one.join(5)
        assert ["didn't answer the hello" in answer["content"][0]["text"] for answer in came] == [True] * 3
        assert len(tries) == 1
        # The next call tries anew.
        assert not tools.result("see", {"_task": 8})["isError"]
        tools.close()


def test_a_call_for_no_numbered_work_is_refused_and_opens_no_door():
    for args in ({}, {"_task": None}, {"_task": "7"}, {"_task": True}):
        answer = AgentTools(never).result("see", args)
        assert not answer["isError"] and "no piece of work" in answer["content"][0]["text"]


def test_a_door_that_closed_is_made_again_at_the_next_call():
    lives = []

    def answer(ws, frame):
        if frame["op"] == "hello":
            lives.append(frame)
            say(ws, frame)
        elif len(lives) == 1:
            ws.close()
        else:
            say(ws, frame, answer={"ok": True, "result": {}})

    with control(answer) as (path, _):
        tools = AgentTools(lambda: ControlDoor(socket=path))
        assert tools.result("see", {"_task": 7})["isError"]
        assert not tools.result("see", {"_task": 7})["isError"]
        tools.close()
