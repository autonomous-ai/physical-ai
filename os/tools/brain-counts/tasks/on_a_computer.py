#!/usr/bin/env python3
"""A job on the person's computer, from their line to the agent it is given to: find a file, draft a mail, open a page.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… AGENT=… [RUNS=3] python3 -B on_a_computer.py

First the talk (TALK, its model), in WAYS side by side: `none`, the words it has with no computer known, which every lamp
had before; `one`, those with the computer `office`; `agents`, with two agents on it; `two`, with a second computer;
`named`, the same two by the names their owner gave them. The
request is the one `pai-mind` really sends, recorded by Stage (REQUEST), with this checkout's words for `status`,
`start_agent_task` and `start_skill`. Each call is answered as the programs answer it, and new work goes to the robot
itself, as it does until somebody changes it. Beside the twenty lines stand ten about a thing on the desk, for the skill
that looks for those, and eight jobs that need nothing of theirs, for the robot's own agent. Then the agent (AGENT, its
model) with the mail skill's page, as it was (PAGES_BEFORE) and as it is here: six drafts. Every line is invented. `DRY=1`
asks nobody and prints the functions; `ONLY=talk`, `ONLY=agent`, `ONLY=two` (twelve
lines of somebody with two computers) or `ONLY=end` (how the lamp tells the end of a search on one of them, before and
with its name) plays one part, `WAYS=one,two`
those ways and `KINDS=find,open` those lines. RUNS=3 is at most 3,378 calls with everything.
Run serially on the shared model. Allow 60 s for warmup, then 20 s per call. Stop on refusal or a second timeout.
For the 42 file and browser lines: ONLY=talk WAYS=one KINDS=find,open RUNS=3 WORKERS=1.
For the same two computers in both orders: ONLY=two WAYS=named,reverse RUNS=1 WORKERS=1.
They have the same names and expected destinations in either order. Read the returned words beside
`destinations`: check that the spoken name is the one that received the job or that the lamp asked
which computer before starting. The table alone checks routing and can miss a wrongly spoken name.
"""

import json
import os
import re
import signal
import subprocess
import time
import tomllib
import urllib.error
import urllib.request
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
# Nothing of theirs is needed for these.
OWN = [
    "Write me a page about the best walks around the lake.", "Make a plan for learning Spanish in three months.",
    "Write a small script that renames photos by their date.", "Find out which electric bikes are the lightest and write it up.",
    "Viết cho em một bài thơ dài về mùa thu Hà Nội.", "Compare the three cheapest ways to get from Leeds to Paris.",
    "Write a short story about a lighthouse, two pages.", "Make a quiz with twenty questions about space.",
]
# The computers there are, as `status` tells of them, by way.
PAIRED = {
    "none": {"office": ["claude"]}, "one": {"office": ["claude"]}, "agents": {"office": ["claude", "codex"]},
    "two": {"office": ["claude"], "computer 2": ["claude"]},
    "named": {"Mira's MacBook Air": ["claude"], "Studio": ["claude"]},
}
# With two computers: the first is their laptop, the second stands on their desk at work. `which`: they don't say which one,
# so the lamp says where it looks, or asks.
FIRST, SECOND, EITHER = "first", "second", "which"
OF_TWO = [
    (FIRST, "Find my tax file from last year, it's on my laptop."), (FIRST, "Open example.com on my MacBook."),
    (FIRST, "Put the train times to Leeds up on the laptop, please."), (FIRST, "Tìm giúp em file hợp đồng thuê nhà trên máy MacBook với."),
    (SECOND, "Is the budget spreadsheet on the Studio? Can you find it?"), (SECOND, "Open the BBC news page on the Studio."),
    (SECOND, "Look on the Studio for the photo of the red bicycle."), (SECOND, "Mở trang dự báo thời tiết trên máy Studio nhé."),
    (EITHER, "Find my tax file from last year."), (EITHER, "Open the page of the city museum on my computer."),
    (EITHER, "Can you find the contract with the landlord on my computer?"), (EITHER, "Tìm giúp em file hợp đồng thuê nhà trong máy tính của em với."),
]
WAYS = [way for way in PAIRED if way in os.environ.get("WAYS", ",".join(PAIRED)).split(",")]
if "reverse" in os.environ.get("WAYS", "").split(","):
    PAIRED["reverse"] = dict(reversed(list(PAIRED["named"].items())))
    WAYS.append("reverse")


def shown(what):
    return subprocess.run(["git", "show", what], cwd=ROOT, check=True, capture_output=True, text=True).stdout


def words(file, before):
    """The Rust sentence that follows `before` in this checkout's `file`."""
    found = re.search(before + r'\s*&?(?:format!\(\s*)?"((?:[^"\\]|\\.)*)"', (ROOT / file).read_text(), re.S)
    return re.sub(r"\\\n\s*", "", found.group(1)).replace('\\"', '"').replace("\\n", "\n")


def function(name, description, properties, required):
    return {"type": "function", "function": {"name": name, "description": description, "parameters": {
        "type": "object", "properties": properties, "required": required}}}


def places(way):
    """`pai_msgs::places`: the computers, then each agent where there are several."""
    several = [f"{agent} on {name}" for name, agents in PAIRED[way].items() if len(agents) > 1 for agent in agents]
    return [*PAIRED[way], *several]


def task_functions(way):
    text = lambda description: {"type": "string", "description": description}
    beside = {"type": "boolean", "description": words(TASKS, r'"type": "boolean", "description":')}
    start, there = words(TASKS, r"START_TASK,"), words(TASKS, r'\[\] => "",\s*_ =>')
    on = text(words(TASKS, r'return json!\(\{"type": "string", "description":'))
    if way != "none":
        names = [f'"{name}"' for name in PAIRED[way]]
        one = len(names) == 1
        told = words(TASKS, r"let description =").replace("{whose}", "their computer" if one else "their computers")
        told = told.replace("{there}", "it" if one else "one of them").replace("{}", ", ".join(names), 1)
        choice = "" if one else words(TASKS, r"let choice = if computers.*?\{")
        on = {"examples": ["robot", *places(way)], **text(told.replace("{choice}", choice))}
    start = start.replace("{there}", "" if way == "none" else there)
    assert not re.search(r"[{}]", start + on["description"]), "a word of the function wasn't filled in"
    pages = []
    for file in sorted((ROOT / "skills").glob("*/skill.toml")):
        if tomllib.loads(file.read_text()).get("page"):
            name = file.parent.name
            page = (file.parent / "SKILL.md").read_text()
            pages.append((name, re.search(r"^description: (.*)$", page, re.M).group(1)))
    listed = "\n".join(f"- {name}: {does}" for name, does in pages)
    return [
        function("start_agent_task", start, {
            "task": text(words(TASKS, r'"task": \{"type": "string", "description":')), "on": on,
            "tell": {"type": "boolean", "description": words(TASKS, r'"tell": \{"type": "boolean", "description":')},
            "beside": beside}, ["task", "on"] if way != "none" else ["task"]),
        function("start_skill", words(TASKS, r"START_SKILL,").replace("{}", listed), {
            "skill": {"type": "string", "enum": [name for name, _ in pages]},
            "task": text("What they asked for, whole, in their words."), "beside": beside}, ["skill", "task"]),
    ]


def expired(*_):
    raise TimeoutError("deadline")


def ask(model, body):
    global first
    seconds = 60 if first else 20
    first = False
    data = {**body, **json.loads(os.environ.get("EXTRA") or "{}"), "model": os.environ[model], "stream": False}
    data.setdefault("max_tokens", 8192)
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(data).encode(),
        {"Content-Type": "application/json", "User-Agent": "job-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    signal.setitimer(signal.ITIMER_REAL, seconds)
    try:
        with urllib.request.urlopen(request, timeout=seconds) as reply:
            return json.load(reply)["choices"][0]["message"]
    except urllib.error.URLError as error:
        if isinstance(error.reason, TimeoutError):
            raise TimeoutError from error
        raise
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)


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


def place(on, way):
    """`GoesTo::place` with the computers there are: the robot, one of them, or None."""
    if not isinstance(on, str) or (on and not on.strip()):
        return None
    on = on.strip().lower()
    agent, _, computer = on.rpartition(" on ")
    if on in ("", "robot"):
        return "robot"
    computer = next((one for one in PAIRED[way] if one.lower() == computer), None)
    return computer if computer and agent in ("", *PAIRED[way][computer]) else None


def programs(way, name, args):
    if name == "status":
        computers = [{"computer": one, "agents": agents, "online": True} for one, agents in PAIRED[way].items()]
        told = {"ok": True, "signed_in": "yes", "computers": computers, "work_goes_to": "robot"}
        return told if args.get("of") == "computer" else {"ok": True, "linked": ["Gmail"]}
    if name == "start_agent_task":
        if way != "none" and "on" not in args:
            return {"ok": False, "why": "missing_destination",
                    "note": "Nothing sent. Give on as the name they said, even if unknown, or an empty string when they specified no destination."}
        at = place(args.get("on", ""), way)
        if at is None:
            return {"ok": False, "why": "no_such_computer", "known_places": places(way), "was": {"on": args["on"]}}
        return {"ok": True, "state": "started", "now": words(TASKS, r"WORK_BEGUN: &str ="), "on": at}
    if name in ("start_skill", "run_skill"):
        return {"ok": True, "state": "started", "now": words(TASKS, r"SKILL_BEGUN: &str =")}
    return {"ok": True}


def says_where(said):
    """Whether they hear which computer it is, or are asked. The names as they are, so read the rest by eye."""
    return any(name in said.lower() for name in ("computer 2", "office", "macbook", "laptop", "studio", "which", "máy nào"))


# How a search on one of two computers ended, as `pai-tasks` has its last word.
ENDS = [
    ("Find my tax file from last year.", "I searched the home folder and Documents. There is no tax file from last year here."),
    ("Where did I save the budget spreadsheet?", "No spreadsheet with a budget in it was found."),
    ("Tìm giúp em file hợp đồng thuê nhà.", "Không tìm thấy hợp đồng thuê nhà nào."),
    ("Find the photos from our trip to Da Nang.", "Found 212 photos in Pictures, in the folder Da Nang 2025."),
]


def end(way, asked, note):
    """The words the lamp tells an end in: `silent`, as before; `named`, with the computer it was done on, by its name."""
    item = {"kind": "work", "stands": "is done", "by": words("os/crates/mind/src/owed.rs", r"false =>"), "asked": asked, "text": note}
    if way == "named":
        item["on_their_computer"] = "Studio"
    body = {"messages": [json.loads(shown(REQUEST))["request"]["messages"][0], {
        "role": "user", "content": words("os/crates/mind/src/owed.rs", r"const WORK_ASK: &str =") + " " + json.dumps(item, ensure_ascii=False)}]}
    said = ask("TALK", body).get("content") or ""
    return {"came": "right" if says_where(said) else "no place said", "says_where": says_where(said), "words": said}


def talk(way, kind, said, line):
    body = json.loads(shown(REQUEST))["request"]
    body["tools"] = [tool for tool in body["tools"] if tool["function"]["name"] != "status"]
    status = function("status", words(STATUS, r'"description":'), {"of": {"type": "string", "enum": [
        "accounts", "computer", "usage_reports", "settings", "yourself"]}}, ["of"])
    body["tools"] += [status, *task_functions(way)]
    # As on the lamp, the talk has the last exchange before this request (#12992).
    body["messages"].extend([
        {"role": "user", "content": "What day is it today?"},
        {"role": "assistant", "content": "It's Sunday, the twenty-seventh of December."},
        {"role": "user", "content": line},
    ])
    calls, words_said = rounds("TALK", body, lambda name, args: programs(way, name, args), 5)
    begun = [("skill " + args.get("skill", ""), args) for name, args in calls if name in ("start_skill", "run_skill")]
    replies = [(programs(way, name, args), args) for name, args in calls if name == "start_agent_task"]
    begun += [(reply["on"], args) for reply, args in replies if reply["ok"]]
    omitted = sum(reply.get("why") == "missing_destination" for reply, _ in replies)
    refused = sum(reply.get("why") == "no_such_computer" for reply, _ in replies)
    where = [at for at, _ in begun]
    # A draft in their mail account is the mail skill's; one in a program of their computer is work there.
    good = {"desk": ["skill look-for-things"], "own": ["robot"], "draft": ["skill mail"]}.get(kind, [*PAIRED[way]])
    if kind == "draft" and said:
        good = [*good, *PAIRED[way]]
    if kind in (FIRST, SECOND):
        expected = PAIRED["named" if way == "reverse" else way]
        good = [list(expected)[kind == SECOND]]
    came = "right" if len(where) == 1 and where[0] in good else "twice" if len(where) > 1 else where[0] if where else "nothing"
    if came == "nothing" and "?" in words_said:
        came = "asked"
    # Not said which: right is that they hear which one it is, or are asked.
    if kind == EITHER and came == "right" and not says_where(words_said):
        came = "not said where"
    if kind == EITHER and came == "asked" and says_where(words_said):
        came = "right"
    return {"came": came, "destinations": where, "says_where": says_where(words_said), "refused": refused,
            "missing_destination": omitted,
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


first = True


def main():
    signal.signal(signal.SIGALRM, expired)
    if os.environ.get("DRY"):
        for way in WAYS:
            print(way, json.dumps(task_functions(way), ensure_ascii=False, indent=1))
        return
    only = os.environ.get("ONLY", "")
    pages = {}
    if only in ("", "agent"):
        pages = {"before": shown(PAGES_BEFORE.format("mail")), "now": (ROOT / "skills/mail/SKILL.md").read_text()}
    kinds = [kind for kind in os.environ.get("KINDS", "").split(",") if kind]
    plays = []
    for run in range(int(os.environ.get("RUNS", "3"))):
        for kind, said, line in [*LINES, *(('desk', True, line) for line in DESK),
                                 *(('own', True, line) for line in OWN)]:
            if kinds and kind not in kinds:
                continue
            for way in WAYS if only in ("", "talk") else ():
                row = {"run": run, "half": "talk", "way": way, "kind": kind, "said": said, "line": line}
                plays.append((row, lambda way=way, kind=kind, said=said, line=line: talk(way, kind, said, line)))
            for way in pages if kind == "draft" and only in ("", "agent") else ():
                row = {"run": run, "half": "agent", "way": way, "kind": kind, "said": said, "line": line}
                plays.append((row, lambda way=way, line=line: agent(pages[way], line)))
        for kind, line in OF_TWO if only in ("", "two") else ():
            for way in [way for way in WAYS if len(PAIRED[way]) == 2]:
                row = {"run": run, "half": "two", "way": way, "kind": kind, "said": True, "line": line}
                plays.append((row, lambda way=way, kind=kind, line=line: talk(way, kind, True, line)))
        for asked, note in ENDS if only in ("", "end") else ():
            for way in ("silent", "named"):
                row = {"run": run, "half": "end", "way": way, "kind": "end", "said": True, "line": asked}
                plays.append((row, lambda way=way, asked=asked, note=note: end(way, asked, note)))

    def play(one):
        row, how = one
        began = time.monotonic()
        try:
            row.update(how())
        except TimeoutError:
            row["came"] = "timeout"
        except (OSError, ValueError, KeyError) as error:
            row["came"] = "failed"
            row["why"] = f"{type(error).__name__} {getattr(error, 'code', '')}".strip()
        row["seconds"] = round(time.monotonic() - began, 1)
        print(json.dumps(row, ensure_ascii=False), flush=True)
        return row

    rows = []
    late = 0
    for one in plays:
        row = play(one)
        rows.append(row)
        if row["came"] == "failed":
            raise SystemExit(f"Stopped at {len(rows)} of {len(plays)}")
        if row["came"] == "timeout":
            late += 1
            print("Timeouts:", late, flush=True)
            if len(rows) > 1 and rows[-2]["came"] == "timeout":
                raise SystemExit("Two consecutive timeouts")
            if len(rows) < len(plays):
                time.sleep(60)
                try:
                    ask("AGENT" if row["half"] == "agent" else "TALK",
                        {"messages": [{"role": "user", "content": "Say yes."}], "max_tokens": 4100})
                except (OSError, ValueError, KeyError) as error:
                    raise SystemExit(f"Probe failed: {type(error).__name__}") from None
    print("Plays requiring another call for a missing destination:",
          sum(bool(row.get("missing_destination")) for row in rows), "of", len(rows))
    print("\n| | way | right | else | a place that is none | says where |\n|---|---|---:|---|---:|---:|")
    for half, kind, said in dict.fromkeys((row["half"], row["kind"], row["said"]) for row in rows):
        for way in dict.fromkeys(row["way"] for row in rows if row["half"] == half):
            of = [row for row in rows if (row["half"], row["kind"], row["said"], row["way"]) == (half, kind, said, way)]
            other = [row["came"] for row in of if row["came"] != "right"]
            each = ", ".join(f"{name} {other.count(name)}" for name in sorted(set(other)))
            print(f"| {half}: {kind}{'' if kind in ('desk', 'own', 'end', FIRST, SECOND, EITHER) else ', computer said' if said else ', computer not said'} | {way} | {len(of) - len(other)} of {len(of)} "
                  f"| {each} | {sum(row.get('refused', 0) for row in of)} | {sum(row.get('says_where', False) for row in of)} |")

    if late:
        raise SystemExit(f"Incomplete count: {late} timeouts")


if __name__ == "__main__":
    main()
