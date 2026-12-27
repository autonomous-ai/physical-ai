"""Count invented questions with the team's Qwen route. Only replay fixture reads."""
import argparse
import concurrent.futures
import json
import os
import pathlib
import sys
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
MODEL = "qwen/qwen4-35b-a3b"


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
                if "pages" in row:
                    if set(args) - {"after_id", "pending_only"} or args.get("after_id", 0):
                        return events
                    result = row["pages"]["pending" if args.get("pending_only") else "all"]
                else:
                    result = {"reminders": []}
            else:
                return events  # report unsupported reads and attempted changes, never execute
            messages.append({"role": "tool", "tool_call_id": call["id"],
                             "content": json.dumps({"ok": True, "result": result}, separators=(",", ":"))})
    return events


def qwen(body, usage):
    req = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), {
        "Content-Type": "application/json",
        "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]})
    usage.append(None)
    with urllib.request.urlopen(req, timeout=60) as response:
        answer = json.load(response)
    usage[-1] = answer.get("usage")
    return answer["choices"][0]["message"]


def run(row):
    usage = []
    result = {"id": row["id"], "usage": usage}
    try:
        result["replies"] = ask(row, lambda body: qwen(body, usage))
    except Exception as exc:
        result["failed"] = type(exc).__name__
    return result


def totals(calls):
    new = cached = out = missing = unsplit = 0
    for usage in calls:
        if not usage or not {"prompt_tokens", "completion_tokens"} <= usage.keys():
            missing += 1
            continue
        details = usage.get("prompt_tokens_details") or {}
        hit = details.get("cached_tokens", usage.get("prompt_cache_hit_tokens"))
        if hit is None:
            unsplit += usage["prompt_tokens"]
        else:
            new += usage["prompt_tokens"] - hit
            cached += hit
        out += usage["completion_tokens"]
    return dict(calls=len(calls), new=new, cached=cached, unsplit=unsplit, output=out, missing=missing)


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


def original_question(rows, pages):
    cases = rows[:5]
    assert [row["id"] for row in cases] == [f"W{i:02}" for i in range(1, 6)]
    for row in cases:
        assert row["messages"][-1]["content"] == "Why don't you remind me to drink any more?"
    return [dict(row, id=f"{row['id']}-{i}", pages=pages)
            for i in range(1, 4) for row in cases]


def check_list(row, pending):
    def replay(body):
        last = body["messages"][-1]
        if last["role"] == "tool":
            page = row["pages"]["pending" if pending else "all"]
            assert json.loads(last["content"]) == {"ok": True, "result": page}
            assert page["items"] == [] and page["pending_only"] is pending and page["complete"]
            return {"role": "assistant", "content": "Fixture check"}
        assert last["content"].count("/no_think") == 1
        args = {"pending_only": True} if pending else {}
        return {"role": "assistant", "tool_calls": [{"id": "c1", "type": "function",
                "function": {"name": "list_reminders", "arguments": json.dumps(args)}}]}
    assert len(ask(row, replay)) == 2


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    parser.add_argument("--why", action="store_true", help="repeat W01–05 three times with the schedule reply")
    parser.add_argument("file", type=pathlib.Path, nargs="?", default=HERE / "before.json")
    args = parser.parse_args()
    if args.why:
        args.file = HERE / "after.json"
    data = json.loads(args.file.read_text())
    rows = [dict(id=row["id"], messages=data["messages"][row["messages"]],
                 tools=data["tools"][row["tools"]], switch=row["switch"]) for row in data["rows"]]
    assert len(rows) == 20
    if args.why:
        rows = original_question(rows, json.loads((HERE / "empty.json").read_text()))
    for row in rows:
        check(row)
        if args.why:
            check_list(row, False)
            check_list(row, True)
    if args.run:
        for name in ("LAMP_SENSOR_RELAY_BASE", "LAMP_SENSOR_RELAY_KEY"):
            if not os.environ.get(name):
                raise SystemExit(f"Missing {name}")
        calls = []
        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            for answer in pool.map(run, rows):
                calls.extend(answer["usage"])
                print(json.dumps(answer, ensure_ascii=False), flush=True)
        print(json.dumps(totals(calls)), file=sys.stderr)
    else:
        print(len(rows), "fixtures checked offline")
