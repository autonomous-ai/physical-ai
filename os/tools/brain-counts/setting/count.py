"""Paired first calls on a day of talk. No tool is executed.

Use a synthetic 7-p talk request with the shipped skills and no water reminder.
Point --day at hear-m2's full_day.py folder. Each pair differs only in the
named tool descriptions, or in the added speech_speed option and its help.
Use --empty-list for the next call after an empty list, same words and tool
reply with and without the optional water skill. Inspect the answers locally.
"""
import argparse
import collections
import copy
import json
from pathlib import Path
import sys
import urllib.request

CASES = {
    "reminders": [
        ("Keep an eye on my posture.", "sit-back:on"),
        ("Stop with the posture thing.", "sit-back:off"),
        ("Stop telling me to sit back when I lean forward.", "sit-back:off"),
        ("Please start giving me those posture tips again.", "sit-back:on"),
        ("Are the posture reminders on?", "sit-back:read"),
        ("Cancel my water reminder.", "cancel_reminder"),
        ("Cancel the reminder I set to drink water.", "cancel_reminder"),
        ("Stop reminding me to drink water.", "inspect"),
    ],
    "names": [
        ("Call me Teddy.", "from_now_on"),
        ("Please call me Captain.", "from_now_on"),
        ("I want you to call me Jo.", "from_now_on"),
        ("Always answer me in one sentence.", "from_now_on"),
        ("Don't ask me how I slept.", "from_now_on"),
        ("Stop making jokes with me.", "from_now_on"),
        ("Remember that my cat's name is Teddy.", "remember"),
        ("Just say the word Teddy once.", "none"),
    ],
    "pace": [
        ("Could you speak more slowly?", "speed:slow"),
        ("Speak faster, please.", "speed:fast"),
        ("Go back to your usual speaking speed.", "speed:normal"),
        ("Turn the volume down a little.", "volume:quieter"),
        ("I was walking faster today.", "none"),
    ],
}


def compare(request, group, edits):
    changed = copy.deepcopy(request)
    tools = {t["function"]["name"]: t["function"] for t in changed["tools"]}
    if group == "pace":
        tool = tools["set_setting"]
        names = tool["parameters"]["properties"]["name"]["enum"]
        assert "speech_speed" not in names
        names.insert(names.index("voice"), "speech_speed")
        before = '"voice": which of your voices'
        assert tool["description"].count(before) == 1
        tool["description"] = tool["description"].replace(before,
            '"speech_speed": how fast you speak. For slower or faster speech set this before answering. '
            'Your words alone cannot change the pace. Values: slow, normal, fast. ' + before)
    else:
        for name, (old, new) in edits[group].items():
            d = tools[name]["description"]
            if not d.startswith(old):
                raise ValueError(f"Need the pre-change 7-p description for {name}")
            tools[name]["description"] = new + d[len(old):]
    if group == "reminders":
        old, new = edits["posture"]
        skill = tools["turn_skills"]
        if skill["description"].count(old) != 1:
            raise ValueError("Need the pre-change sit-back description")
        skill["description"] = skill["description"].replace(old, new)
    return changed


def classify(calls):
    if not calls:
        return "none"
    if len(calls) > 1:
        return "multiple"
    call = calls[0]["function"]
    name = call["name"]
    args = json.loads(call["arguments"])
    if name == "turn_skills" and args.get("skills") == ["sit-back"]:
        return "sit-back:" + str(args.get("to", "read"))
    if name == "set_setting":
        field = args.get("name")
        return ("speed" if field == "speech_speed" else str(field)) + ":" + str(args.get("value"))
    return name


def after_empty_list(request, edits):
    """Two catalogs on the new prompt, differing only by one optional skill."""
    standard = compare(request, "reminders", edits)
    extra = copy.deepcopy(standard)
    tool = next(t["function"] for t in extra["tools"] if t["function"]["name"] == "turn_skills")
    names = tool["parameters"]["properties"]["skills"]["items"]["enum"]
    name = "sip-of-water"
    if name in names or "sit-back" not in names or "\n- sit-back: " not in tool["description"]:
        raise ValueError("Need the shipped skill list without sip-of-water")
    description = (Path(__file__).resolve().parents[4] / "skills" / name / "SKILL.md").read_text()
    line = next(line.removeprefix("description: ") for line in description.splitlines()
                if line.startswith("description: "))
    names.insert(names.index("sit-back"), name)
    tool["description"] = tool["description"].replace(
        "\n- sit-back: ", f"\n- {name}: {line}\n- sit-back: ", 1)
    return [standard, extra]


def empty_list():
    # The talk's tool response to an unfiltered list on a lamp with no reminders.
    result = dict(complete=True, items=[], next_after_id=None, pending_only=False,
                  said_complete=True, said_recently=[])
    return [
        {"role": "assistant", "content": None, "tool_calls": [
            {"id": "call-0", "type": "function",
             "function": {"name": "list_reminders", "arguments": "{}"}}]},
        {"role": "tool", "tool_call_id": "call-0",
         "content": json.dumps(dict(ok=True, result=result), separators=(",", ":"))},
    ]


def scheduled_pair(request, edits):
    """Fix the optional skill as installed, vary only the new tool wording."""
    after = after_empty_list(request, edits)[1]
    before = copy.deepcopy(after)
    for t in before["tools"]:
        f = t["function"]
        if f["name"] in edits["reminders"]:
            old, new = edits["reminders"][f["name"]]
            assert f["description"].startswith(new)
            f["description"] = old + f["description"][len(new):]
        if f["name"] == "turn_skills":
            old, new = edits["posture"]
            f["description"] = f["description"].replace(new, old)
    return [before, after]


def next_turn(occupied):
    messages = empty_list()
    if occupied:
        result = json.loads(messages[-1]["content"])
        result["result"]["items"].append(dict(
            id=17, kind="reminder", text="drink water", state="scheduled",
            local="2026-12-27T15:00:00+07:00", clock="15:00",
            due_unix_ms=1798358400000, repeat=None, snoozed=False, late=False,
            set_day="today", set_clock="12:15", set_by="the person asking"))
        messages[-1]["content"] = json.dumps(result, separators=(",", ":"))
    return messages


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for arg in ("request", "day", "key-file", "out"):
        p.add_argument("--" + arg, type=Path, required=arg == "request")
    p.add_argument("--model")
    p.add_argument("--base")
    p.add_argument("--times", type=int, default=2)
    mode = p.add_mutually_exclusive_group()
    mode.add_argument("--second-step", action="store_true", help="compare old and new prompts with an installed water hint after an empty or occupied list")
    mode.add_argument("--empty-list", action="store_true")
    mode.add_argument("--group", choices=CASES)
    p.add_argument("--dry-run", action="store_true")
    a = p.parse_args()
    data = json.loads(a.request.read_text())
    request = copy.deepcopy(data.get("request", data))
    edits = json.loads(Path(__file__).with_name("edits.json").read_text())
    if a.day:
        sys.path.insert(0, str(a.day))
        from full_day import full
        request["messages"][0]["content"] = full(request["messages"][0]["content"])
    if not a.dry_run:
        if not (a.model and a.base and a.key_file and a.out and a.day):
            p.error("provide --day --model --base --key-file --out or use --dry-run")
        url = a.base.rstrip("/") + "/chat/completions"
        key = a.key_file.read_text().strip()
        if not key:
            p.error("empty key file")
        a.out.touch(mode=0o600, exist_ok=False)
    cases = {a.group: CASES[a.group]} if a.group else CASES
    if a.empty_list:
        cases = {"empty": [("Stop reminding me to drink water.", "inspect"),
                           ("Cancel the reminder I set to drink water.", "inspect")]}
    if a.second_step:
        cases = {"water": [("Stop reminding me to drink water.", "empty"),
                           ("Stop reminding me to drink water.", "occupied")]}
    for group, lines in cases.items():
        bodies = (scheduled_pair(request, edits) if a.second_step else
                  after_empty_list(request, edits) if a.empty_list
                  else [request, compare(request, group, edits)])
        print(group, len(lines) * a.times * 2, "calls planned")
        if a.dry_run:
            continue
        counts = collections.Counter()
        for rep in range(a.times):
            for pos, (words, expected) in enumerate(lines):
                for variant in ((rep + pos) % 2, (rep + pos + 1) % 2):
                    body = dict(bodies[variant], model=a.model, stream=False)
                    body.pop("stream_options", None)
                    body["messages"] = body["messages"][:-1] + [{"role": "user", "content": words}]
                    if a.empty_list:
                        body["messages"].extend(empty_list())
                    if a.second_step:
                        body["messages"].extend(next_turn(expected == "occupied"))
                    q = urllib.request.Request(url, json.dumps(body).encode(), {
                        "Authorization": "Bearer " + key, "Content-Type": "application/json"})
                    calls, message = [], {}
                    try:
                        with urllib.request.urlopen(q, timeout=60) as resp:
                            message = json.load(resp)["choices"][0]["message"]
                            calls = message.get("tool_calls") or []
                        got = classify(calls)
                    except (OSError, ValueError, KeyError, TypeError, IndexError) as exc:
                        got = "error-" + type(exc).__name__
                    which = ("before", "after")[variant]
                    if a.empty_list:
                        which = ("stock", "with-sip")[variant]
                    if a.empty_list or a.second_step:
                        if got == "turn_skills":
                            args = json.loads(calls[0]["function"]["arguments"])
                            if args == {"skills": ["sip-of-water"], "to": "off"}:
                                got = "sip-of-water:off"
                    counts[which, expected, got] += 1
                    row = dict(words=words, rep=rep, which=which, expected=expected, got=got, calls=calls)
                    if a.empty_list or a.second_step:
                        row["answer"] = message.get("content")
                    with a.out.open("a") as log:
                        log.write(json.dumps(row).replace(key, "[hidden]") + "\n")
        for fields, n in sorted(counts.items()):
            print(*fields, n, flush=True)


if __name__ == "__main__":
    main()
