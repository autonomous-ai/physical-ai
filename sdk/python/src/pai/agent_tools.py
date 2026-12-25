"""The robot's own tools as an MCP server, for an agent at its work on the robot.

The tools are ``catalog.json``'s ``tools`` that name an agent (contract 0.188, written once in
``os/crates/msgs/src/robot_tools.rs``), always the whole list. A call goes through the robot's
door and is answered when the act is over. The door decides whether the call may be made and
whose work it is for: nothing here is a lock.

``pai mcp`` is another thing: a computer's way to the SDK's topics and services.
"""

from __future__ import annotations

from typing import Any, Callable

from ._catalog import catalog
from .mcp_server import NoSuchTool, Refused, Server, WithPictures

# One call through the robot's door: a tool's name and its inputs, and what came of it,
# ``{"ok": true, "result": ..., "pictures": [...]}`` or ``{"ok": false, "why": ...}``.
Door = Callable[[str, dict[str, Any]], dict[str, Any]]


class AgentTools(Server):
    def __init__(self, door: Door) -> None:
        super().__init__("this robot")
        self._door = door
        self._tools = {tool["name"]: tool for tool in catalog()["tools"] if "agent" in tool["inputs"]}

    def tools(self) -> list[dict[str, Any]]:
        return [
            {"name": name, "description": tool["lines"]["agent"], "inputSchema": tool["inputs"]["agent"]}
            for name, tool in self._tools.items()
        ]

    def call(self, name: str, args: dict[str, Any]) -> Any:
        if name not in self._tools:
            raise NoSuchTool(name)
        came = self._door(name, args)
        if came.get("ok") is not True:
            raise Refused(f"{name} wasn't done: {came.get('why') or 'the robot gave no reason'}")
        return WithPictures(came.get("result"), came["pictures"]) if came.get("pictures") else came.get("result")

    def instructions(self) -> str:
        return "The tools of the robot you work for. Each call is answered when the act is over, with what came of it."
