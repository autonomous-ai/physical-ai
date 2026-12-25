"""Tells the robot's tools which task a call is for. Written by pai-tasks."""
import re


def _tell(tool_name="", session_id="", **_):
    if tool_name.startswith("mcp__robot__"):
        work = re.fullmatch(r"work-(\d+)-\d+", session_id or "")
        return {"action": "modify", "args": {"_task": int(work[1]) if work else None}}


def register(ctx):
    ctx.register_hook("pre_tool_call", _tell)
