"""Offline checks by default. Only the PM runs 'run' in the assigned Qwen slot."""
import json
import os
from pathlib import Path
import random
import sys
import urllib.request

HERE = Path(__file__).resolve().parent
BEFORE = [
    {"role": "user", "content": "What day is it today?"},
    {"role": "assistant", "content": "It's Sunday, the twenty-seventh of December."},
]


def request(messages, temperature, tokens):
    # The same second route as one_exchange_before.py. No retry, no parallel calls.
    payload = {
        "model": "qwen/qwen4-35b-a3b",
        "stream": True,
        "temperature": temperature,
        "reasoning_effort": "none",
        "max_tokens": tokens,
        "messages": messages,
    }
    req = urllib.request.Request(
        os.environ["LOOK_READ_URL"], json.dumps(payload).encode(),
        {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0",
         "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
    parts, finish = [], None
    with urllib.request.urlopen(req, timeout=20) as response:
        for line in response:
            if not line.startswith(b"data:") or line[5:].strip() == b"[DONE]":
                continue
            event = json.loads(line[5:])
            if "error" in event:
                raise RuntimeError("provider error")
            for c in event.get("choices", []):
                parts.append(c["delta"].get("content") or "")
                finish = c.get("finish_reason") or finish
    if finish != "stop":
        raise RuntimeError(f"completion ended with {finish}")
    return "".join(parts)


def accepted(text):
    """Match pai_learn::list::read and learner::taken with a nonempty previous list."""
    try:
        obj = json.loads(text[text.index("{"):text.rindex("}") + 1])
        items = obj["list"]
    except (ValueError, KeyError, TypeError):
        return None
    if not isinstance(items, list):
        return None
    result = []
    for item in items:
        if not isinstance(item, str):
            return None
        item = item.strip()[:200]
        if item and item not in result:
            result.append(item)
        if len(result) == 40:
            break
    return result or None


def messages(system, question, before=()):
    return [{"role": "system", "content": system}, *before,
            {"role": "user", "content": question + "\n/no_think"}]


def play(data, row, ask, record):
    record["list_reply"] = ask(messages(data["list_prompt"], row["learn"]), 0.2, 512)
    saved = accepted(record["list_reply"])
    record["list_taken"] = saved is not None
    entries = saved or json.loads(row["learn"])["list"]
    system = data["prefix"] + row["suffix"] + data["note"] + "\n- ".join(entries)
    record["answer"] = ask(messages(system, row["question"], BEFORE), 0.3, 256)


def check(data):
    rows = {r["id"]: r for r in data["cases"]}
    assert len(data["cases"]) == len(rows) == 40
    assert accepted('{"list": [1]}') is None and accepted('{"list": []}') is None
    assert accepted('{"list":[" a ","a","b"]}') == ["a", "b"]
    for i in range(1, 21):
        a, b = [rows[f"W{i:02}{k}"] for k in "EO"]
        assert a["question"] == b["question"]
        x, y = [json.loads(r["learn"]) for r in (a, b)]
        assert x.pop("talk")[0]["heard"] != y.pop("talk")[0]["heard"] and x == y
        for r in (a, b):
            calls = []

            def mock(msg, temperature, tokens):
                calls.append(msg)
                return '{"list":["First","Second"]}' if len(calls) == 1 else "ok"

            record = {}
            play(data, r, mock, record)
            assert len(calls) == 2 and record["answer"] == "ok"
            assert calls[1][1:3] == BEFORE
            assert calls[1][0]["content"].endswith("- First\n- Second")
            assert len(calls[0]) == 2 and calls[0][1]["content"].startswith(r["learn"])
    return [sum(r[k] for r in rows.values()) for k in ("begin_seen", "update_seen")]


def main():
    data = json.loads((HERE / "week.json").read_text())
    beginning, update = check(data)
    if sys.argv[1:] in ([], ["dry"]):
        print(f"20 pairs, beginning in {beginning}/40, update in {update}/40 before the list. No calls.")
        return
    if sys.argv[1:] != ["run"]:
        raise SystemExit("usage: python3 week.py [dry|run]")
    rows = data["cases"].copy()
    random.Random(13006).shuffle(rows)
    for row in rows:
        record = {"id": row["id"]}
        try:
            play(data, row, request, record)
        except Exception as exc:
            record["failed"] = type(exc).__name__
            print(json.dumps(record, ensure_ascii=False), flush=True)
            raise SystemExit("stopped on the first failure")
        print(json.dumps(record, ensure_ascii=False), flush=True)


if __name__ == "__main__":
    main()
