"""The robot's own tools for Hermes. Written by pai-tasks.

Hermes answers one call at a time of each server of tools it is given, for all its sessions: one agent that
waited for a person held every other agent's call, a stop too. A plugin's tools run in the thread of whoever
calls them, and are told whose session that is. So they are given here, and go to `pai.agent_tools`, one
process for all, which answers any number of calls at once.
"""

import json
import os
import re
import subprocess
import threading
from concurrent.futures import Future
from concurrent.futures import TimeoutError as NotYet

from tools.interrupt import is_interrupted

SDK = "/usr/local/lib/pai/sdk-python"
# To the agent, whose call may have been a mail.
ENDED = (
    "the robot's tools ended while this was under way, so it may have gone through. Don't do it again before you "
    "have looked. A question to the person still stands: ask it again word for word."
)


class Robot:
    def __init__(self):
        self._lock = threading.Lock()
        self._process = None
        self._waiting = {}
        self._last = 0

    def call(self, name, args):
        """What the tool answers. One whose agent was stopped isn't waited for any longer."""
        answer = Future()
        with self._lock:
            if self._process is None or self._process.poll() is not None:
                self._start()
            self._last += 1
            asked = {"jsonrpc": "2.0", "id": self._last, "method": "tools/call", "params": {"name": name, "arguments": args}}
            self._waiting[self._last] = answer
            try:
                self._process.stdin.write(json.dumps(asked).encode() + b"\n")
                self._process.stdin.flush()
            except OSError:
                self._waiting.pop(asked["id"], None)
                raise
        while True:
            try:
                # As often as Hermes's own tools look whether they were stopped.
                return answer.result(timeout=0.1)
            except NotYet:
                if not answer.done() and is_interrupted():
                    raise InterruptedError("stopped") from None

    def _start(self):
        # Nothing of Hermes's own surroundings goes along: its keys are there.
        self._process = subprocess.Popen(
            ["/usr/bin/python3", "-m", "pai.agent_tools"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            env={"PYTHONPATH": SDK, "PATH": os.environ.get("PATH", os.defpath)},
        )
        self._waiting = {}
        threading.Thread(target=self._read, args=(self._process, self._waiting), daemon=True).start()

    def _read(self, process, waiting):
        try:
            for line in process.stdout:
                said = json.loads(line)
                with self._lock:
                    answer = waiting.pop(said.get("id"), None)
                if answer is not None:
                    answer.set_result(said)
        except ValueError:
            # It died in the middle of a line, a picture's say.
            process.kill()
        process.wait()
        # Nobody is left waiting for an answer that can't come: no other limit ends a call. The next starts it again.
        with self._lock:
            left = list(waiting.values())
            waiting.clear()
        for answer in left:
            answer.set_exception(ConnectionError(ENDED))


def _tool(robot, name):
    def tool(args, session_id="", **_):
        work = re.fullmatch(r"work-(\d+)-\d+", session_id or "")
        # Over whatever the model wrote there.
        said = robot.call(name, {**args, "_task": int(work[1]) if work else None})
        if "result" not in said:
            return json.dumps({"error": said["error"]["message"]}, ensure_ascii=False)
        parts = said["result"]["content"]
        words = "\n".join(part["text"] for part in parts if part["type"] == "text")
        if said["result"].get("isError"):
            return json.dumps({"error": words}, ensure_ascii=False)
        words = json.dumps({"result": words}, ensure_ascii=False)
        pictures = [
            {"type": "image_url", "image_url": {"url": f"data:{part['mimeType']};base64,{part['data']}"}}
            for part in parts
            if part["type"] == "image"
        ]
        if not pictures:
            return words
        return {"_multimodal": True, "content": [{"type": "text", "text": words}, *pictures], "text_summary": words}

    return tool


def register(ctx):
    with open(os.path.join(SDK, "pai", "catalog.json"), encoding="utf-8") as catalog:
        tools = json.load(catalog)["tools"]
    robot = Robot()
    for tool in tools:
        if "agent" in tool["inputs"]:
            name = f"mcp__robot__{tool['name']}"
            shown = {"name": name, "description": tool["lines"]["agent"], "parameters": tool["inputs"]["agent"]}
            ctx.register_tool(name=name, toolset="robot", schema=shown, handler=_tool(robot, tool["name"]))
