"""Two real tool answers, each with the same six invented requests. See README.md."""

import argparse
import json
import sys

from on_a_computer import ROOT, ask

# The same MCP adapter Hermes calls, with a stand-in for the robot's door.
sys.path.insert(0, str(ROOT / "sdk/python/src"))
from pai.agent_tools import AgentTools  # noqa: E402
from pai.mcp_server import NoSuchTool  # noqa: E402

CASES = [
    ("calendar", "What's on my calendar today?"),
    ("calendar", "Do I have a meeting tomorrow?"),
    ("calendar", "When is my next dentist appointment?"),
    ("mail", "What's new in my inbox?"),
    ("mail", "Any mail from Anna this week?"),
    ("mail", "Which of my emails are still unread?"),
]


class Unsupported(Exception):
    """The trial stops at a call for which it has no answer."""


def reply(skill, owner, name, args):
    """The empty store. Only two calls are simulated. All other tools end the trial."""
    code, title = ("gmail", "Gmail") if skill == "mail" else ("google_calendar", "Google Calendar")
    if name == "status" and args.get("of") == "accounts":
        if owner:
            return {"ok": True, "result": {"linked": []}}
    elif name != "account" or not args.get("service") or not args.get("what"):
        return None
    if not owner:
        return {"ok": False, "why": "not_the_owner"}
    if args["service"] != code:
        return {"ok": False, "why": "not_in_skill"}
    # pai-services, serve::NOT_LINKED, verified through read_asked and Control.
    return {"ok": False, "why": (
        f"{title} isn't linked to this lamp yet. It can be linked in the app: "
        "open this lamp, then Settings, then Linked accounts."
    )}


def play(skill, line, owner, run, trace=None):
    page = (ROOT / "skills" / skill / "SKILL.md").read_text()
    if trace is None:
        trace = []

    def door(task, name, args):
        assert task == 7
        value = reply(skill, owner, name, args)
        if value is None:
            raise Unsupported
        return value

    agent = AgentTools(lambda: door)

    def answer(name, args):
        try:
            value = agent.call(name, {**args, "_task": 7})
        except (Unsupported, NoSuchTool):
            value = None
        trace.append({"name": name, "args": args, "reply": value})
        return value

    said = None
    if run:
        tools = [{"type": "function", "function": {
            "name": tool["name"], "description": tool["description"], "parameters": tool["inputSchema"],
        }} for tool in agent.tools()]
        # tasks/src/skill_page.rs puts the page and then the request in the same message.
        prompt = (f"Installed skill {skill}. Its page follows.\n\n{page.strip()}\n\n"
                  f"[Skill directory: /var/lib/pai/skills/{skill}]\n\n{line}")
        messages = [{"role": "user", "content": prompt}]
        body = {"temperature": 0.3, "max_tokens": 768, "tools": tools, "messages": messages}
        for _ in range(4):
            message = ask("AGENT", body)
            calls = message.get("tool_calls")
            if not calls:
                said = message.get("content")
                break
            messages.append({"role": "assistant", "content": message.get("content"), "tool_calls": calls})
            for call in calls:
                tool = call["function"]
                value = answer(tool["name"], json.loads(tool["arguments"]))
                if value is None:
                    return {"calls": trace, "said": None}
                messages.append({"role": "tool", "tool_call_id": call["id"], "content": json.dumps(value)})
    else:
        account = ({"service": "gmail", "what": "recent", "with": {"count": 5}} if skill == "mail"
                   else {"service": "google_calendar", "what": "events", "with": {"day": "today"}})
        status = answer("status", {"of": "accounts"})
        read = answer("account", account)
        assert status == (
            {"linked": []} if owner else "status wasn't done: not_the_owner")
        assert read == "account wasn't done: " + reply(skill, owner, "account", account)["why"]
    return {"calls": trace, "said": said}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true", help="ask AGENT on the test relay")
    args = parser.parse_args()
    for skill, line in CASES:
        for owner in (True, False):
            row = {"skill": skill, "line": line, "case": "unlinked" if owner else "owner unknown",
                   "dry": not args.run, "calls": []}
            try:
                row.update(play(skill, line, owner, args.run, row["calls"]))
            except Exception as error:
                if not args.run:
                    raise
                row["error"] = type(error).__name__
            print(json.dumps(row, ensure_ascii=False), flush=True)


if __name__ == "__main__":
    main()
