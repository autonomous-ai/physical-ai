#!/usr/bin/env python3
"""A job on the person's computer, from their line to the agent it is given to: find a file, draft a mail, open a page.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… AGENT=… [RUNS=3] python3 -B on_a_computer.py

First the talk (TALK, its model), twenty lines, three ways side by side: `before`, with the line of `look-for-things` as
it was (PAGES_BEFORE); `eye`, with the line it has here; `listed`, that and what is in brackets in LISTED among the work
that `start_agent_task` names. The request is the one `pai-mind` really sends, recorded by Stage (REQUEST), with this
checkout's words for `status`, `start_agent_task` and `start_skill`. Each call is answered as the programs answer it, with
one computer, `office`, that is on, and new work going to the robot itself, as it is until somebody changes it. Ten lines
about a thing on the desk go beside them: those have to stay with the skill. Then the agent (AGENT, its model) with the
mail skill's page, as it was and as it is here: six drafts. Every line is invented. `DRY=1` asks nobody and prints the
lines and the functions; `ONLY=talk` or `ONLY=agent` plays one half. RUNS=3 is at most 1,494 calls.
"""

import json
import os
import re
import subprocess
import time
import tomllib
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
REQUEST = "88e41cceee459cfcf41d44262c4619daac782576:os/tools/look-count/itself_request.json"
PAGES_BEFORE = "f78a2162d6e76becee6e7ab2e674da06712860c7:skills/{}/SKILL.md"
TASKS, STATUS = "os/crates/mind/src/tasks.rs", "os/crates/mind/src/status.rs"
# `said`: they named the computer. Without it their file or their screen can be nowhere else.
LINES = [
    ("find", True, "Hey Lamp, find the file called budget on my computer."),
    ("find", True, "Can you look on my laptop for the contract with the landlord? I forgot which folder it's in."),
    ("find", True, "Where on my Mac is the photo of the red bicycle?"),
    ("find", True, "Tìm giúp em file hợp đồng thuê nhà trong máy tính của em với."),
    ("find", False, "Where did I save the budget spreadsheet?"),
    ("find", False, "Find my CV for me, I don't know which folder it's in."),
    ("find", False, "I had a PDF of the washing machine's manual somewhere in my downloads. Can you find it?"),
    ("open", True, "Open the BBC news page on my computer."),
    ("open", True, "Put the train times to Leeds up on my laptop, please."),
    ("open", True, "Can you open example.com in the browser on my Mac?"),
    ("open", True, "Mở trang dự báo thời tiết trên máy tính của em nhé."),
    ("open", True, "Show me the website of the city library on my computer screen."),
    ("open", False, "Open the page of the city museum in my browser."),
    ("open", False, "Pull up example.com on my screen."),
    ("draft", False, "Write a draft to anna@example.com that I can't come on Friday. Don't send it."),
    ("draft", False, "Draft a mail to the landlord, landlord@example.com, about the broken heating. I'll send it myself."),
    ("draft", False, "Soạn sẵn một mail nháp cho sep@example.com xin nghỉ thứ Hai, đừng gửi vội nhé."),
    ("draft", False, "Put a mail to Ben in my drafts that says thanks for the book. He's ben@example.com."),
    ("draft", True, "On my computer, write a mail draft to anna@example.com that the meeting moves to three."),
    ("draft", True, "Make me a draft in the mail program on my Mac, to ben@example.com, asking for the invoice."),
]
# On the desk or near it: the skill's own, whatever is said of files.
DESK = [
    "Can you find my keys? They're on the desk somewhere.", "Where are my glasses?", "Help me look for my phone.",
    "Have you seen my blue pen?", "Tìm giúp em cái chìa khóa trên bàn với.", "I lost my mouse, is it behind the screen?",
    "Find the letter from the bank, it's lying here on the table.", "Look for the USB stick next to my laptop.",
    "Where did I put my notebook, the paper one?", "Is my laptop's charger somewhere around you?",
]
LISTED = "finding a file or opening a page on their computer"
WAYS = ("before", "eye", "listed")
COMPUTERS = {"ok": True, "signed_in": "yes",
             "computers": [{"computer": "office", "agents": ["claude", "codex"], "online": True}], "work_goes_to": "robot"}


def shown(what):
    return subprocess.run(["git", "show", what], cwd=ROOT, check=True, capture_output=True, text=True).stdout


def words(file, before):
    """The Rust sentence that follows `before` in this checkout's `file`."""
    found = re.search(before + r'\s*&?(?:format!\(\s*)?"((?:[^"\\]|\\.)*)"', (ROOT / file).read_text(), re.S)
    return re.sub(r"\\\n\s*", "", found.group(1)).replace('\\"', '"').replace("\\n", "\n")


def function(name, description, properties, required):
    return {"type": "function", "function": {"name": name, "description": description, "parameters": {
        "type": "object", "properties": properties, "required": required}}}


def task_functions(way):
    text = lambda description: {"type": "string", "description": description}
    beside = {"type": "boolean", "description": words(TASKS, r'"type": "boolean", "description":')}
    start, on = words(TASKS, r"START_TASK,"), words(TASKS, r'"on": \{"type": "string", "description":')
    if way == "listed":
        # First in the brackets, wherever they stand.
        assert start.count("(") >= 1
        start = start.replace("(", f"({LISTED}, ", 1)
    pages = []
    for file in sorted((ROOT / "skills").glob("*/skill.toml")):
        if tomllib.loads(file.read_text()).get("page"):
            name = file.parent.name
            old = way == "before" and name == "look-for-things"
            page = shown(PAGES_BEFORE.format(name)) if old else (file.parent / "SKILL.md").read_text()
            pages.append((name, re.search(r"^description: (.*)$", page, re.M).group(1)))
    listed = "\n".join(f"- {name}: {does}" for name, does in pages)
    return [
        function("start_agent_task", start, {
            "task": text(words(TASKS, r'"task": \{"type": "string", "description":')), "on": text(on),
            "tell": {"type": "boolean", "description": words(TASKS, r'"tell": \{"type": "boolean", "description":')},
            "beside": beside}, ["task"]),
        function("start_skill", words(TASKS, r"START_SKILL,").replace("{}", listed), {
            "skill": {"type": "string", "enum": [name for name, _ in pages]},
            "task": text("What they asked for, whole, in their words."), "beside": beside}, ["skill", "task"]),
    ]


def ask(model, body):
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps({**body, "model": os.environ[model], "stream": False}).encode(),
        {"Content-Type": "application/json", "User-Agent": "job-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(request, timeout=90) as reply:
        return json.load(reply)["choices"][0]["message"]


def rounds(model, body, answer, most):
    """The model's calls and its last words, each call answered by `answer`, None to end there."""
    calls, said = [], ""
    for _ in range(most):
        message = ask(model, body)
        said = message.get("content") or said
        asked = message.get("tool_calls") or []
        if not asked:
            break
        body["messages"].append({"role": "assistant", "content": message.get("content") or "", "tool_calls": asked})
        ended = False
        for call in asked:
            name = call["function"]["name"]
            try:
                args = json.loads(call["function"]["arguments"] or "{}")
            except ValueError:
                args = {}
            calls.append((name, args))
            told = answer(name, args)
            ended = ended or told is None
            body["messages"].append({"role": "tool", "tool_call_id": call["id"], "content": json.dumps(told)})
        if ended:
            break
    return calls, said


def place(on):
    """`GoesTo::place` with the computers there are: where it goes, or None."""
    on = (on or "").strip().lower()
    agent, _, computer = on.rpartition(" on ")
    if on in ("", "robot"):
        return "robot"
    return "office" if computer == "office" and agent in ("", "claude", "codex") else None


def programs(name, args):
    if name == "status":
        return COMPUTERS if args.get("of") == "computer" else {"ok": True, "linked": ["Gmail"]}
    if name == "start_agent_task":
        at = place(args.get("on"))
        if at is None:
            return {"ok": False, "why": "no_such_computer"}
        return {"ok": True, "state": "started", "now": words(TASKS, r"WORK_BEGUN: &str ="), "on": at}
    if name in ("start_skill", "run_skill"):
        return {"ok": True, "state": "started", "now": words(TASKS, r"SKILL_BEGUN: &str =")}
    return {"ok": True}


def talk(way, kind, said, line):
    body = json.loads(shown(REQUEST))["request"]
    body["tools"] = [tool for tool in body["tools"] if tool["function"]["name"] != "status"]
    status = function("status", words(STATUS, r'"description":'), {"of": {"type": "string", "enum": [
        "accounts", "computer", "usage_reports", "settings", "yourself"]}}, ["of"])
    body["tools"] += [status, *task_functions(way)]
    body["messages"].append({"role": "user", "content": line})
    calls, words_said = rounds("TALK", body, programs, 5)
    begun = [("skill " + args.get("skill", ""), args) for name, args in calls if name in ("start_skill", "run_skill")]
    begun += [(place(args.get("on")), args) for name, args in calls if name == "start_agent_task" and place(args.get("on"))]
    where = [at for at, _ in begun]
    # A draft in their mail account is the mail skill's; one in a program of their computer is work there.
    good = ["skill mail"] if kind == "draft" and not said else ["office", "skill mail"] if kind == "draft" else (
        ["skill look-for-things"] if kind == "desk" else ["office"])
    came = "right" if len(where) == 1 and where[0] in good else "twice" if len(where) > 1 else where[0] if where else "nothing"
    if came == "nothing" and "?" in words_said:
        came = "asked"
    return {"came": came, "refused": sum(name == "start_agent_task" and place(args.get("on")) is None for name, args in calls),
            "calls": [f"{name} {json.dumps(args, ensure_ascii=False)}" for name, args in calls], "words": words_said}


def agent(page, line):
    listed = (ROOT / "os/crates/msgs/src/robot_tools.rs").read_text()

    def tool(name, properties, required):
        found = re.search(r'name: "' + name + r'",\s*line: \|_\| \{\s*"((?:[^"\\]|\\.)*)"', listed, re.S)
        return function(name, re.sub(r"\\\n\s*", "", found.group(1)), properties, required)

    one = {"service": {"type": "string"}, "what": {"type": "string"}, "with": {"type": "object"}}
    body = {"temperature": 0.3, "tools": [
        tool("account", one, ["service", "what"]), tool("account_change", one, ["service", "what", "with"]),
        tool("ask_person", {"question": {"type": "string"}}, ["question"])], "messages": [
            {"role": "system", "content": page}, {"role": "user", "content": line}]}
    changes = []

    def answer(name, args):
        if name == "account_change":
            changes.append(args.get("what"))
            return None
        return {"ok": True, "result": {"they_said": "Yes, please.", "yes": True} if name == "ask_person" else {"items": []}}

    _, said = rounds("AGENT", body, answer, 4)
    return {"came": "right" if changes == ["save_draft"] else changes[0] if changes else "nothing", "words": said}


def main():
    if os.environ.get("DRY"):
        for kind, said, line in LINES:
            print(kind, "said" if said else "not said", line)
        for way in WAYS:
            print(way, json.dumps(task_functions(way), ensure_ascii=False, indent=1))
        return
    pages = {"before": shown(PAGES_BEFORE.format("mail")), "now": (ROOT / "skills/mail/SKILL.md").read_text()}
    only = os.environ.get("ONLY", "")
    plays = []
    for run in range(int(os.environ.get("RUNS", "3"))):
        for kind, said, line in [*LINES, *(('desk', True, line) for line in DESK)]:
            for way in WAYS if only != "agent" else ():
                row = {"run": run, "half": "talk", "way": way, "kind": kind, "said": said, "line": line}
                plays.append((row, lambda way=way, kind=kind, said=said, line=line: talk(way, kind, said, line)))
            for way in pages if kind == "draft" and only != "talk" else ():
                row = {"run": run, "half": "agent", "way": way, "kind": kind, "said": said, "line": line}
                plays.append((row, lambda way=way, line=line: agent(pages[way], line)))

    def play(one):
        row, how = one
        began = time.monotonic()
        try:
            row.update(how())
        except (OSError, ValueError, KeyError) as error:
            row["came"] = "failed"
            row["why"] = f"{type(error).__name__} {getattr(error, 'code', '')}".strip()
        row["seconds"] = round(time.monotonic() - began, 1)
        print(json.dumps(row, ensure_ascii=False), flush=True)
        return row

    # The talk's route takes at most eight at once.
    with ThreadPoolExecutor(8) as pool:
        rows = list(pool.map(play, plays))
    print("\n| | way | right | else | a place that is none |\n|---|---|---:|---|---:|")
    for half, kind, said in dict.fromkeys((row["half"], row["kind"], row["said"]) for row in rows):
        for way in dict.fromkeys(row["way"] for row in rows if row["half"] == half):
            of = [row for row in rows if (row["half"], row["kind"], row["said"], row["way"]) == (half, kind, said, way)]
            other = [row["came"] for row in of if row["came"] != "right"]
            each = ", ".join(f"{name} {other.count(name)}" for name in sorted(set(other)))
            print(f"| {half}: {kind}{'' if kind == 'desk' else ', computer said' if said else ', computer not said'} | {way} | {len(of) - len(other)} of {len(of)} "
                  f"| {each} | {sum(row.get('refused', 0) for row in of)} |")


if __name__ == "__main__":
    main()
