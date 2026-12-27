"""The robot's tools as Hermes's plugin on the lamp gives them (`tasks/src/hermes_plugin.py`), to the real `pai.agent_tools`."""

import importlib.util
import json
import sys
import threading
import types
from contextlib import contextmanager
from pathlib import Path

import pytest

import pai

ROOT = Path(__file__).resolve().parents[3]
SDK = Path(pai.__file__).resolve().parents[1]

# `pai.agent_tools` with a door of its own: a question waits until some call to `see` comes.
CHILD = """
import sys, threading
from pai import agent_tools
answered = threading.Event()

def door(task, name, args):
    if name == "ask_person":
        answered.wait(20)
        return {"ok": True, "result": {"they_said": "yes", "task": task}}
    if name == "see":
        return {"ok": True, "result": {"task": task}, "pictures": ["QUJD"]}
    if name == "stop":
        answered.set()
    if name == "move":
        import os
        # In the middle of a line, as with a long picture.
        os.write(1, b'{"jsonrpc": "2.0", "id": 1, "resu')
        os._exit(1)
    return {"ok": True, "result": {"task": task, "args": args}}

reading, writing = sys.stdin.buffer, sys.stdout.buffer
agent_tools.serve(agent_tools.AgentTools(lambda: door), reading, writing, at_once=None)
"""


@contextmanager
def plugin(monkeypatch, tmp_path):
    stopped = threading.local()
    interrupt = types.ModuleType("tools.interrupt")
    interrupt.is_interrupted = lambda: getattr(stopped, "now", False)
    monkeypatch.setitem(sys.modules, "tools", types.ModuleType("tools"))
    monkeypatch.setitem(sys.modules, "tools.interrupt", interrupt)
    path = ROOT / "os/crates/tasks/src/hermes_plugin.py"
    spec = importlib.util.spec_from_file_location("lamp_task", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    monkeypatch.setattr(module, "SDK", str(SDK))
    child = tmp_path / "child.py"
    child.write_text(CHILD)
    begun, start = [], module.subprocess.Popen

    def popen(command, **rest):
        assert command == ["/usr/bin/python3", "-m", "pai.agent_tools"]
        assert set(rest["env"]) == {"PYTHONPATH", "PATH"}
        rest["env"]["PYTHONPATH"] = ":".join(filter(None, sys.path))
        begun.append(start([sys.executable, str(child)], **rest))
        return begun[-1]

    monkeypatch.setattr(module, "subprocess", types.SimpleNamespace(Popen=popen, PIPE=module.subprocess.PIPE))
    tools = {}

    class Context:
        def register_tool(self, name, toolset, schema, handler):
            assert schema["name"] == name and schema["description"] and schema["parameters"]["type"] == "object"
            tools[name] = handler

    module.register(Context())
    yield tools, begun, stopped
    for process in begun:
        process.kill()


def heard(answer):
    return json.loads(json.loads(answer)["result"])


def test_a_job_that_waits_for_a_person_holds_up_no_other(monkeypatch, tmp_path):
    with plugin(monkeypatch, tmp_path) as (tools, begun, _):
        came = []
        ask = lambda: came.append(tools["mcp__robot__ask_person"]({"question": "Which Tom?"}, session_id="work-3-1"))
        waiting = threading.Thread(target=ask)
        waiting.start()
        # Whatever the model wrote for the task is written over.
        light = tools["mcp__robot__light"]({"seconds": 2, "_task": 3}, session_id="work-4-1", task_id="x")
        assert heard(light) == {"task": 4, "args": {"seconds": 2}}
        assert not came
        tools["mcp__robot__stop"]({}, session_id="work-4-1")
        waiting.join(10)
        assert heard(came[0]) == {"they_said": "yes", "task": 3}
        assert len(begun) == 1


def test_only_the_agents_own_tools_are_given_and_none_for_no_work(monkeypatch, tmp_path):
    with plugin(monkeypatch, tmp_path) as (tools, begun, _):
        given = [tool["name"] for tool in json.loads((SDK / "pai/catalog.json").read_text())["tools"] if "agent" in tool["inputs"]]
        assert list(tools) == [f"mcp__robot__{name}" for name in given] and not begun
        assert "no piece of work" in tools["mcp__robot__light"]({"_task": 3}, session_id="somebody-else")


def test_a_picture_comes_as_one(monkeypatch, tmp_path):
    with plugin(monkeypatch, tmp_path) as (tools, _, _):
        seen = tools["mcp__robot__see"]({}, session_id="work-7-2")
        assert seen["_multimodal"] is True and heard(seen["text_summary"]) == {"task": 7}
        assert seen["content"][1] == {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64,QUJD"}}


def test_an_agent_that_is_stopped_waits_no_longer(monkeypatch, tmp_path):
    with plugin(monkeypatch, tmp_path) as (tools, _, stopped):
        stopped.now = True
        with pytest.raises(InterruptedError):
            tools["mcp__robot__ask_person"]({"question": "Which Tom?"}, session_id="work-3-1")


def test_tools_that_ended_leave_nobody_waiting_and_are_begun_again(monkeypatch, tmp_path):
    with plugin(monkeypatch, tmp_path) as (tools, begun, _):
        ended = {}

        def call(tool, args, job):
            try:
                tools[f"mcp__robot__{tool}"](args, session_id=f"work-{job}-1")
            except ConnectionError as error:
                ended[job] = str(error)

        waiting = threading.Thread(target=call, args=("ask_person", {"question": "Which Tom?"}, 4), daemon=True)
        waiting.start()
        assert heard(tools["mcp__robot__light"]({}, session_id="work-3-1"))["task"] == 3
        moving = threading.Thread(target=call, args=("move", {"moves": []}, 3), daemon=True)
        moving.start()
        moving.join(5)
        waiting.join(5)
        assert sorted(ended) == [3, 4]
        assert "may have gone through" in ended[3] and "word for word" in ended[4]
        assert heard(tools["mcp__robot__light"]({}, session_id="work-3-1"))["task"] == 3
        assert len(begun) == 2
