"""Count invented questions with the team's Qwen route. Only replay fixture reads."""
import argparse
import concurrent.futures
import json
import os
import pathlib
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
MODEL = "qwen/qwen4-35b-a3b"
URL = "https://campaign-api.autonomous.ai/api/v1/ai/v1/qwen/v1/chat/completions"


def ask(row, post):
    # Same two route mappings as 7-u6 robots/lamp/models. Each round uses
    # fresh messages so the suffix appears once, including after a tool.
    messages = list(row["messages"])
    events = []
    for _ in range(4):
        body = json.loads(json.dumps(dict(model=MODEL, messages=messages, tools=row["tools"],
                         temperature=0.3, reasoning_effort="none")).replace("web_search", "look_up_web"))
        user = next(m for m in reversed(body["messages"]) if m["role"] == "user")
        user["content"] += "\n/no_think"
        reply = post(body)
        events.append(reply)
        calls = reply.get("tool_calls") or []
        if not calls:
            return events
        messages.append(reply)
        for call in calls:
            fn = call["function"]
            args = json.loads(fn["arguments"])
            if fn["name"] == "turn_skills" and args == {"skills": ["sip-of-water"]}:
                result = row["switch"]
            elif fn["name"] == "list_reminders":
                result = {"reminders": []}
            else:
                return events  # report unsupported reads and attempted changes, never execute
            messages.append({"role": "tool", "tool_call_id": call["id"],
                             "content": json.dumps({"ok": True, "result": result}, separators=(",", ":"))})
    return events


def qwen(body):
    req = urllib.request.Request(URL, json.dumps(body).encode(), {
        "Content-Type": "application/json",
        "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]})
    with urllib.request.urlopen(req, timeout=60) as response:
        return json.load(response)["choices"][0]["message"]


def run(row):
    try:
        events = ask(row, qwen)
        return {"id": row["id"], "replies": events}
    except Exception as exc:
        return {"id": row["id"], "failed": type(exc).__name__}


def check(row):
    def replay(body):
        assert body["messages"][-1].get("content") is not None
        if body["messages"][-1]["role"] == "tool":
            assert json.loads(body["messages"][-1]["content"])["result"] == row["switch"]
            return {"role": "assistant", "content": "Fixture check"}
        assert body["messages"][-1]["content"].endswith("\n/no_think")
        return {"role": "assistant", "tool_calls": [{"id": "c1", "type": "function",
                "function": {"name": "turn_skills", "arguments": '{"skills":["sip-of-water"]}'}}]}
    assert len(ask(row, replay)) == 2


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    parser.add_argument("file", type=pathlib.Path, nargs="?", default=HERE / "before.json")
    args = parser.parse_args()
    data = json.loads(args.file.read_text())
    rows = [dict(id=row["id"], messages=data["messages"][row["messages"]],
                 tools=data["tools"][row["tools"]], switch=row["switch"]) for row in data["rows"]]
    assert len(rows) == 20
    for row in rows:
        check(row)
    if args.run:
        if not os.environ.get("LAMP_SENSOR_RELAY_KEY"):
            raise SystemExit("No relay key configured")
        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            for answer in pool.map(run, rows):
                print(json.dumps(answer, ensure_ascii=False), flush=True)
    else:
        print("20 fixtures checked offline")
