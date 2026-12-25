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
    serve(AgentTools(lambda task: door), io.BytesIO(lines), out, at_once=None)
    answers = {answer["id"]: answer for answer in map(json.loads, out.getvalue().splitlines())}
    return [answers[ident] for ident in range(len(calls))]


def never(name, args):
    raise AssertionError(f"{name} went to the door")


def test_an_agent_is_shown_its_own_tools_and_all_of_them():
    [listed] = ask(never, ("tools/list", {}))
    shown = {tool["name"]: tool for tool in listed["result"]["tools"]}
    assert list(shown) == [tool["name"] for tool in catalog()["tools"] if "agent" in tool["inputs"]]
    assert "move" in shown and not {"forget", "recall", "set_setting", "start_task"} & set(shown)
    assert "seconds" in shown["light"]["inputSchema"]["required"]


def test_a_call_goes_through_the_door_as_it_was_made():
    went = []

    def door(name, args):
        went.append((name, args))
        return {"ok": True, "result": {"state": "done"}}

    args = {"moves": [{"name": "nod"}]}
    [answer] = ask(door, ("tools/call", {"name": "move", "arguments": {**args, "_task": 7}}))
    assert went == [("move", args)]
    assert answer["result"] == {"content": [{"type": "text", "text": '{"state": "done"}'}], "isError": False}


def test_a_refusal_is_told_with_its_reason():
    [answer] = ask(lambda name, args: {"ok": False, "why": "stopped"}, ("tools/call", {"name": "move", "arguments": {"_task": 7}}))
    assert not answer["result"]["isError"]
    assert "move wasn't done: stopped" in answer["result"]["content"][0]["text"]


def test_an_answer_without_ok_is_no_success():
    [answer] = ask(lambda name, args: {}, ("tools/call", {"name": "see", "arguments": {"_task": 7}}))
    assert "see wasn't done" in answer["result"]["content"][0]["text"]


def test_a_picture_comes_as_a_picture():
    door = lambda name, args: {"ok": True, "result": {"at": "left"}, "pictures": ["/9j/"]}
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


def test_the_door_is_told_the_work_once_and_each_call_by_name():
    with control(lambda ws, frame: say(ws, frame, answer={"ok": True, "result": {"done": ["nod"]}})) as (path, heard):
        door = ControlDoor(7, socket=path, token="t")
        assert door("move", {"moves": [{"name": "nod"}]}) == {"ok": True, "result": {"done": ["nod"]}}
        door.close()
    assert (heard[0]["op"], heard[0]["task"], heard[0]["token"]) == ("hello", 7, "t")
    assert heard[1] == {"id": 2, "op": "tool.call", "name": "move", "args": {"moves": [{"name": "nod"}]}}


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
        door = ControlDoor(7, socket=path)
        came = []
        move = threading.Thread(target=lambda: came.append(AgentTools(lambda task: door).result("move", {"_task": 7})))
        move.start()
        assert moving.wait(5)
        assert door("stop", {})["ok"] is True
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
        door = ControlDoor(7, socket=path)
        assert door("move", {}) == {"ok": False, "why": "no way"}
        door.close()


def test_a_door_that_closes_leaves_no_call_waiting():
    def answer(ws, frame):
        say(ws, frame) if frame["op"] == "hello" else ws.close()

    with control(answer) as (path, _):
        door = ControlDoor(7, socket=path)
        for _ in range(2):  # the one under way, and the next
            with pytest.raises(NotConnected):
                door("move", {})


def test_a_refused_hello_and_no_door_at_all_are_not_connected():
    with control(lambda ws, frame: ws.send(json.dumps({"re": 1, "ok": False, "error": {"code": "auth"}}))) as (path, _):
        with pytest.raises(NotConnected, match="auth"):
            ControlDoor(7, socket=path)
    with pytest.raises(NotConnected):
        ControlDoor(7, socket="/tmp/no-such-door.sock")


def test_each_piece_of_work_has_a_door_of_its_own_made_once():
    opened, went = [], []

    def open_door(task):
        opened.append(task)
        return lambda name, args: went.append((task, args)) or {"ok": True}

    tools = AgentTools(open_door)
    for task in (7, 8, 7):
        assert not tools.result("see", {"_task": task})["isError"]
    assert opened == [7, 8]
    assert went == [(7, {}), (8, {}), (7, {})]


def test_a_stop_goes_past_any_number_of_acts_under_way():
    stopped = threading.Event()

    def door(name, args):
        if name == "stop":
            stopped.set()
        return {"ok": stopped.wait(10)}

    moves = [("tools/call", {"name": "move", "arguments": {"_task": task}}) for task in range(12)]
    answers = ask(door, *moves, ("tools/call", {"name": "stop", "arguments": {"_task": 3}}))
    assert not [answer for answer in answers if "wasn't done" in answer["result"]["content"][0]["text"]]


def test_a_door_that_does_not_answer_holds_up_its_own_work_alone_and_ends(monkeypatch):
    monkeypatch.setattr(agent_tools, "HELLO_WITHIN", 1.0)
    asked = threading.Event()

    def answer(ws, frame):
        if frame.get("task") == 7:
            asked.set()
        else:
            say(ws, frame, answer={"ok": True, "result": {}})

    with control(answer) as (path, _):
        tools, came = AgentTools(lambda task: ControlDoor(task, socket=path)), []
        hangs = threading.Thread(target=lambda: came.append(tools.result("see", {"_task": 7})))
        hangs.start()
        assert asked.wait(5)
        assert not tools.result("see", {"_task": 8})["isError"]
        assert not came
        hangs.join(5)
        assert "didn't answer the hello" in came[0]["content"][0]["text"]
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
        tools = AgentTools(lambda task: ControlDoor(task, socket=path))
        assert tools.result("see", {"_task": 7})["isError"]
        assert not tools.result("see", {"_task": 7})["isError"]
        tools.close()
