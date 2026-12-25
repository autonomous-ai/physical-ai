"""The robot's tools for an agent: the one list's, each call through the door."""

import io
import json

from pai._catalog import catalog
from pai.agent_tools import AgentTools
from pai.mcp_server import serve


def ask(door, *calls):
    """What the server answers to these, over its own wire."""
    lines = b"".join(
        json.dumps({"jsonrpc": "2.0", "id": ident, "method": method, "params": params}).encode() + b"\n"
        for ident, (method, params) in enumerate(calls)
    )
    out = io.BytesIO()
    serve(AgentTools(door), io.BytesIO(lines), out)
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
    [answer] = ask(door, ("tools/call", {"name": "move", "arguments": args}))
    assert went == [("move", args)]
    assert answer["result"] == {"content": [{"type": "text", "text": '{"state": "done"}'}], "isError": False}


def test_a_refusal_is_told_with_its_reason():
    [answer] = ask(lambda name, args: {"ok": False, "why": "stopped"}, ("tools/call", {"name": "move", "arguments": {}}))
    assert answer["result"]["isError"]
    assert answer["result"]["content"][0]["text"] == "move wasn't done: stopped"


def test_an_answer_without_ok_is_no_success():
    [answer] = ask(lambda name, args: {}, ("tools/call", {"name": "see", "arguments": {}}))
    assert answer["result"]["isError"]


def test_a_picture_comes_as_a_picture():
    door = lambda name, args: {"ok": True, "result": {"at": "left"}, "pictures": ["/9j/"]}
    [answer] = ask(door, ("tools/call", {"name": "look", "arguments": {"at": "left"}}))
    assert answer["result"]["content"][1] == {"type": "image", "data": "/9j/", "mimeType": "image/jpeg"}


def test_a_tool_that_is_not_an_agents_never_reaches_the_door():
    [answer] = ask(never, ("tools/call", {"name": "forget", "arguments": {"words": ["party"]}}))
    assert answer["error"]["message"] == "no tool forget"
