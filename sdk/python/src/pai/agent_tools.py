"""The robot's own tools as an MCP server, for an agent at its work on the robot.

The tools are ``catalog.json``'s ``tools`` that name an agent (contract 0.188, written once in
``os/crates/msgs/src/robot_tools.rs``), always the whole list. A call goes through the robot's
door and is answered when the act is over. The door decides whether the call may be made and
whose work it is for: nothing here is a lock.

``pai mcp`` is another thing: a computer's way to the SDK's topics and services.
"""

from __future__ import annotations

import base64
import json
import os
import sys
import threading
from concurrent.futures import Future
from typing import Any, Callable

from websockets.exceptions import WebSocketException
from websockets.sync.client import unix_connect

from ._catalog import catalog
from .errors import NotConnected
from .mcp_server import NoSuchTool, Server, WithPictures, serve

SOCKET = "/run/pai-control/control.sock"

# One call through the robot's door: the work it is for, a tool's name and its inputs, and what came of
# it, ``{"ok": true, "result": ..., "pictures": [base64 JPEG, ...]}`` or ``{"ok": false, "why": ...}``.
# On the latter, ``unsure: true`` means the change may already have been made.
Door = Callable[[int, str, dict[str, Any]], dict[str, Any]]

# How long the door may take to answer the hello, as `pai.connect` gives the bridge.
HELLO_WITHIN = 5.0

# The work's number, which Hermes puts beside a call's inputs (its plugin of ours, never the model).
TASK = "_task"


class ControlDoor:
    """``pai-control``'s door on the robot, one for all of an agent's work: each call says which piece it
    is for. Calls may overlap, so that a stop gets through while a move plays."""

    def __init__(self, *, socket: str = SOCKET, token: str | None = None) -> None:
        self._lock = threading.Lock()
        self._waiting: dict[int, Future[dict[str, Any]]] = {}
        self._last = 1
        self.lost: str | None = None
        hello = {"id": 1, "op": "hello", "client": "c_0", "sig": base64.b64encode(bytes(64)).decode()}
        if token:
            hello["token"] = token
        try:
            self._door = unix_connect(socket, "ws://localhost/v1")
        except (OSError, WebSocketException) as error:
            raise NotConnected(f"the robot's door: {error}") from error
        try:
            self._door.send(json.dumps(hello))
            while (said := json.loads(self._door.recv(timeout=HELLO_WITHIN))).get("re") != 1:
                pass
        except TimeoutError as error:
            self._door.close_socket()
            raise NotConnected("the robot's door didn't answer the hello") from error
        except (OSError, WebSocketException) as error:
            raise NotConnected(f"the robot's door closed: {error}") from error
        if said.get("ok") is not True:
            self._door.close()
            raise NotConnected(f"the robot's door refused: {_why(said)}")
        threading.Thread(target=self._read, name="pai-door", daemon=True).start()

    def __call__(self, task: int, name: str, args: dict[str, Any]) -> dict[str, Any]:
        answer: Future[dict[str, Any]] = Future()
        with self._lock:
            if self.lost is not None:
                raise NotConnected(self.lost)
            self._last += 1
            ident = self._last
            self._waiting[ident] = answer
        try:
            self._door.send(json.dumps({"id": ident, "op": "tool.call", "name": name, "task": task, "args": args}))
        except (OSError, WebSocketException) as error:
            raise NotConnected(f"the robot's door closed: {error}") from error
        said = answer.result()
        # The outer ok says that the door took the call; how the act went is inside.
        return said.get("answer") or {} if said.get("ok") is True else {"ok": False, "why": _why(said)}

    def _read(self) -> None:
        why = "the robot's door closed"
        try:
            for line in self._door:
                said = json.loads(line)
                with self._lock:
                    answer = self._waiting.pop(said.get("re"), None)
                if answer is not None:
                    answer.set_result(said)
        except (OSError, ValueError, WebSocketException) as error:
            why = f"{why}: {error}"
        # Nobody is left waiting for an answer that can't come.
        with self._lock:
            self.lost = why
            left, self._waiting = self._waiting, {}
        for answer in left.values():
            answer.set_exception(NotConnected(why))

    def close(self) -> None:
        self._door.close()


def _why(said: dict[str, Any]) -> str:
    error = said.get("error") or {}
    return error.get("why") or error.get("code") or "no reason given"


class AgentTools(Server):
    """One server for all of an agent's work, by one door: each call says which piece it is for
    (:data:`TASK`), and ``open_door`` makes the door at the first. So nothing is held for a piece of
    work, and nothing has to be told that one ended.

    What the robot doesn't do is an answer, in words. Only a door that can't be reached is an error: an
    agent such as Hermes counts errors against the whole server, and after a few lets no work's call
    through, a stop neither."""

    def __init__(self, open_door: Callable[[], Door]) -> None:
        super().__init__("this robot")
        self._open = open_door
        self._door: Future[Door] | None = None
        self._tools = {tool["name"]: tool for tool in catalog()["tools"] if "agent" in tool["inputs"]}

    def tools(self) -> list[dict[str, Any]]:
        return [
            {"name": name, "description": tool["lines"]["agent"], "inputSchema": tool["inputs"]["agent"]}
            for name, tool in self._tools.items()
        ]

    def call(self, name: str, args: dict[str, Any]) -> Any:
        if name not in self._tools:
            raise NoSuchTool(name)
        args = dict(args)
        task = args.pop(TASK, None)
        if type(task) is not int:
            return f"{name} wasn't done: it is for no piece of work the robot knows"
        came = self._reach()(task, name, args)
        if came.get("ok") is not True:
            # What was done before it ended is part of the answer: two moves of three, say.
            done = f" (so far: {json.dumps(came['result'], ensure_ascii=False)})" if came.get("result") else ""
            why = came.get("why") or "the robot gave no reason"
            if name in ("account", "account_change") or (name == "status" and args.get("of") == "accounts"):
                # The lamp can lose the job or its connection to services before asking the provider.
                if why == "away":
                    why = (
                        "The lamp couldn't get an answer from its account tool. "
                        "I don't know whether the account is linked or the provider is reachable."
                    )
                elif why == "not_agreed":
                    why = (
                        "This version of the skill has no permission to use the account. "
                        "Check its permissions in the app."
                    )
                elif why == "not_in_skill":
                    why = "This action isn't covered by the skill's account permissions."
            if came.get("unsure") is True:
                return f"{name} may have gone through. Check before trying again. {why}{done}"
            # ServicesLinkedReply.NOT_THE_OWNER leaves the link state unknown.
            if why == "not_the_owner":
                why = "I couldn't verify that you're the account owner. I don't know whether the account is connected."
            return f"{name} wasn't done: {why}{done}"
        return WithPictures(came.get("result"), came["pictures"]) if came.get("pictures") else came.get("result")

    def _reach(self) -> Door:
        with self._lock:
            door = self._door
            # A door that wasn't reached, or that closed (pai-control started anew, say), is made again.
            fails = door is None or (door.done() and (door.exception() or getattr(door.result(), "lost", None)))
            if fails:
                door = self._door = Future()
        assert door is not None
        # The first call makes it. Those that come meanwhile hear what became of the same try.
        if fails:
            try:
                door.set_result(self._open())
            except Exception as error:
                door.set_exception(error)
        return door.result()

    def close(self) -> None:
        with self._lock:
            door, self._door = self._door, None
        if door is not None and door.done() and not door.exception():
            getattr(door.result(), "close", lambda: None)()

    def instructions(self) -> str:
        return "The tools of the robot you work for. Each call is answered when the act is over, with what came of it."


def main() -> None:
    socket = os.environ.get("PAI_CONTROL_SOCKET", SOCKET)
    token = os.environ.get("PAI_CONTROL_TOKEN")
    reading, writing = sys.stdin.buffer, sys.stdout.buffer
    # Only the protocol goes to stdout; anything else printed would break it.
    sys.stdout = sys.stderr
    # Each call lasts as long as its act, and a stop waits behind none. It closes its door when its reading ends.
    serve(AgentTools(lambda: ControlDoor(socket=socket, token=token)), reading, writing, at_once=None)


if __name__ == "__main__":
    main()
