#!/usr/bin/env python3
"""Somebody with two computers names one of them: does the call for the work name it too?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] python3 -B which.py

A call without `on` goes to where their work goes by itself, which may be the other computer, and nobody can tell it from
a line that named none. Each line of asks.jsonl goes to the talk's model twice, with the two computers in either order,
one call after the other: 28 calls. The request is the one `pai-mind` really sends, recorded (`../wishes/between_us.py`),
with `start_agent_task` in the words of this checkout. Ten lines name a computer. Two mean one and don't say which: right is
to ask. Two mean none.

EXTRA goes into each request as it is: Qwen wants {"chat_template_kwargs": {"enable_thinking": false}}. An answer is at most
400 tokens. The count ends at the first call that fails or takes over 20 s, and says so. Every line is invented.
"""

import json
import os
import re  # noqa: F401  (forms.py)
import sys
import time
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "wishes"))
from between_us import asked, said  # noqa: E402

TASKS = "os/crates/mind/src/tasks.rs"
USED = {"calls": 0, "tokens in, new": 0, "tokens in, known": 0, "tokens out": 0, "out of time": 0}


def told(on, places):
    """The words of `on` with these computers in them, as `tasks::on` puts them there."""
    several = len(places) > 1
    on = on.replace("{there}", "one of them" if several else "it")
    on = on.replace("{whose}", "their computers" if several else "their computer")
    on = on.replace("{choice}", said(TASKS, r"let choice = if computers\.len\(\) > 1 \{\s*") if several else "")
    return on.replace("{}", ", ".join(f'"{place}"' for place in places))


def start(places):
    """`start_agent_task` as `tasks::tools` makes it for these computers."""
    there = said(TASKS, r"\[\] => \"\",\s*_ => ")
    on = told(said(TASKS, r"let description = format!\(\s*"), places)
    return {
        "name": "start_agent_task",
        "description": said(TASKS, r"START_TASK,\s*&format!\(\s*").replace("{there}", there),
        "parameters": {"type": "object", "required": ["task"], "properties": {
            "task": {"type": "string", "description": "The work, as the person asked for it."},
            "on": {"type": "string", "enum": ["robot", *places], "description": on},
            "tell": {"type": "boolean", "description": said(TASKS, r'"tell": \{"type": "boolean", "description": ')},
            "beside": {"type": "boolean", "description": said(TASKS, r'fn beside\(\) -> Value \{\s*json!\(\{"type": "boolean", "description": ')},
        }},
    }


def ready(words, function):
    """The talk's whole question for `words`, with `function` for its start_agent_task."""
    body = asked(words, True)
    # As on the lamp, where an exchange always stands before a line. Without one Qwen writes its thoughts down.
    # The day is the recorded request's own.
    body["messages"][-1:-1] = [{"role": "user", "content": "What day is it today?"},
                               {"role": "assistant", "content": "It's Saturday, the twenty-sixth of December."}]
    body["tools"] = [tool for tool in body["tools"] if tool["function"]["name"] != "start_agent_task"]
    body["tools"].append({"type": "function", "function": function})
    body["max_tokens"] = 400
    body.update(json.loads(os.environ.get("EXTRA", "{}")))
    return body


def answered(body):
    """Its answer, or None when it ran out of time. A second one in a row, or a refusal, ends the count."""
    try:
        message = ask(body, 20 if USED["calls"] else 60)
    except OSError as error:
        if not isinstance(getattr(error, "reason", error), TimeoutError):
            raise
        USED["out of time"] += 1
        time.sleep(60)
        ask({**body, "messages": [{"role": "user", "content": "Say yes."}], "tools": [], "max_tokens": 5}, 20)
        return None
    return message


def ask(body, within):
    body = {name: value for name, value in body.items() if value != []}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "computers-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(request, timeout=within) as reply:
        answer = json.load(reply)
    usage = answer.get("usage") or {}
    known = (usage.get("prompt_tokens_details") or {}).get("cached_tokens") or usage.get("prompt_cache_hit_tokens") or 0
    for name, count in (("calls", 1), ("tokens in, new", usage.get("prompt_tokens", 0) - known), ("tokens in, known", known),
                        ("tokens out", usage.get("completion_tokens", 0))):
        USED[name] += count
    return answer["choices"][0]["message"]


def went(message):
    """Where the work went: a computer or the robot, `left out`, or `no work` when none was asked for."""
    for call in message.get("tool_calls") or []:
        if call["function"]["name"] == "start_agent_task":
            return json.loads(call["function"]["arguments"] or "{}").get("on") or "left out"
    return "no work"


def main():
    asks = [json.loads(line) for line in (Path(__file__).parent / "asks.jsonl").read_text().splitlines()]
    rows, stopped = [], None
    for places in (["Studio", "Mac"], ["Mac", "Studio"]):
        for one in asks:
            body = ready(one["words"], start(places))
            began = time.monotonic()
            try:
                message = answered(body)
                if message is None:
                    continue
                row = {"first": places[0], **one, "went": went(message), "answer": (message.get("content") or "").strip(),
                       "calls": [call["function"]["name"] for call in message.get("tool_calls") or []]}
            except (OSError, ValueError, KeyError) as error:
                stopped = f"{one['id']}: {type(error).__name__} {getattr(error, 'code', '')}".strip()
                break
            rows.append({**row, "seconds": round(time.monotonic() - began, 1)})
            print(json.dumps(rows[-1], ensure_ascii=False), flush=True)
        if stopped:
            break
    named = [row for row in rows if row["id"].startswith("N")]
    count = lambda what: sum(what(row) for row in named)  # noqa: E731
    print(f"\n| they named one | to that one | the other or the robot | `on` left out | no work asked for |\n|---:|---:|---:|---:|---:|\n"
          f"| {len(named)} | {count(lambda row: row['went'] == row['on'])} | "
          f"{count(lambda row: row['went'] not in (row['on'], 'left out', 'no work'))} | "
          f"{count(lambda row: row['went'] == 'left out')} | {count(lambda row: row['went'] == 'no work')} |")
    print("\nThe four that named none, and each with no work asked for, are to be read.")
    if stopped:
        print(f"\nStopped at {stopped}")
    print("\nUsed: " + ", ".join(f"{name} {count}" for name, count in USED.items()))


if __name__ == "__main__":
    main()
