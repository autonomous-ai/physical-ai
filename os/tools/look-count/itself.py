#!/usr/bin/env python3
"""Which model and which agent it runs on, asked of a real model, with nothing to build.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… MODEL=… [RUNS=2] python3 -B itself.py OUT.jsonl QUESTIONS.json

`itself_request.json` holds the request `pai-mind` really sends (its text and its functions, recorded by `look_count`
against a stand-in), what `status` tells it, and the page about itself and the function as they were before. Every
question is asked both ways. When the model calls `status` it is given what the lamp would give it, and asked on. Any
other call ends the question and stands in `calls`.

It prints a line for each question, and counts how often it looked and the two names were said. Whether an answer is
right, a person reads: it can say another model's name to deny it.
"""
import json
import os
import pathlib
import sys
import time
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
AWAY = {"ok": False, "why": "not known just now: the part of you that knows doesn't answer"}
ROUNDS = 3


def ask(body):
    """One answer: its words and its calls."""
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "itself-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(request, timeout=60) as reply:
        message = json.load(reply)["choices"][0]["message"]
    return message.get("content") or "", message.get("tool_calls") or []


def of(call):
    try:
        return json.loads(call["function"]["arguments"] or "{}").get("of")
    except (ValueError, AttributeError):
        return None


def one(kept, words, before):
    body = json.loads(json.dumps(kept["request"]))
    body.update(model=os.environ["MODEL"], stream=False)
    body["messages"].append({"role": "user", "content": words})
    if before:
        now, then = kept["before"]["page"]
        assert now in body["messages"][0]["content"]
        body["messages"][0]["content"] = body["messages"][0]["content"].replace(now, then)
        for tool in body["tools"]:
            if tool["function"]["name"] == "status":
                tool["function"] = kept["before"]["status"]
    tells = {"settings": kept["settings_before"]} if before else {"yourself": kept["yourself"]}
    said, called, began = [], [], time.monotonic()
    for _ in range(ROUNDS):
        text, calls = ask(body)
        said.append(text.strip())
        names = [call["function"]["name"] for call in calls]
        called += [f"status {of(call)}" if name == "status" else name for name, call in zip(names, calls)]
        if not calls or set(names) != {"status"}:
            break
        body["messages"].append({"role": "assistant", "content": text or None, "tool_calls": calls})
        for call in calls:
            told = tells.get(of(call), json.dumps(AWAY))
            body["messages"].append({"role": "tool", "tool_call_id": call["id"], "content": told})
    return {"said": " ".join(filter(None, said)), "calls": called, "seconds": round(time.monotonic() - began, 1)}


def main():
    kept = json.loads((HERE / "itself_request.json").read_text())
    told = json.loads(kept["yourself"])
    model, agent = told["language_model"].split("-")[0], told["agent_on_you"]
    rows = []
    with open(sys.argv[1], "w") as out:
        for run in range(int(os.environ.get("RUNS", "2"))):
            for question in json.loads(pathlib.Path(sys.argv[2]).read_text()):
                for before in (False, True):
                    row = {"run": run, "text": "before" if before else "new", **question}
                    try:
                        row.update(one(kept, question["ask"], before))
                    except (OSError, ValueError, KeyError) as error:
                        row["failed"] = f"{type(error).__name__} {getattr(error, 'code', '')}".strip()
                    rows.append(row)
                    print(json.dumps(row, ensure_ascii=False), file=out, flush=True)
                    print(f"{row['kind']:8} {row['text']:6} {row['ask']}\n    {row.get('calls')} {row.get('said', row.get('failed'))}")
    print("\n| kind | text | asked | looked | said the model | said the agent | failed |\n|---|---|---:|---:|---:|---:|---:|")
    for kind, text in dict.fromkeys((row["kind"], row["text"]) for row in rows):
        of_it = [row for row in rows if (row["kind"], row["text"]) == (kind, text)]
        came = [row for row in of_it if "failed" not in row]
        says = lambda name: sum(name in row["said"].lower() for row in came)
        read = sum(f"status {'settings' if text == 'before' else 'yourself'}" in row["calls"] for row in came)
        print(f"| {kind} | {text} | {len(of_it)} | {read} | {says(model)} | {says(agent)} | {len(of_it) - len(came)} |")


if __name__ == "__main__":
    main()
