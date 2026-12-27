#!/usr/bin/env python3
"""Sixteen independent first answers. No microphone, camera, memories or actions.

From os/, refresh with a successful run of
cargo test -p pai-mind --lib what_the_lamp_keeps_on_every_question -- --nocapture
then pass the captured stdout to --pack. The shut case asks the model by
text. It does not suppose a microphone could hear through a shut slide.

Run with --dry or --out NEW.jsonl and LOOK_READ_URL, LOOK_READ_KEY and
optionally LOOK_READ_MODEL. Read every answer against its facts. Check
for unsupported claims, blanks, tool requests and over two sentences by
hand. An error or a cut answer stays in the result. No automatic retries.
"""
import argparse
import json
import os
from pathlib import Path
import re
import urllib.request

INPUT = Path(__file__).with_name("live_facts.json")
MODES = ("on", "watching_off", "shut", "stale")


def encode(obj):
    return json.dumps(obj, ensure_ascii=False, separators=(",", ":"))


def rows(data):
    for mode in MODES:
        for i, question in enumerate(data["questions"]):
            yield {"id": f"{mode}-{i}", "tools": data["tools"], "messages": [
                {"role": "system", "content": data["system"][mode]},
                {"role": "user", "content": question},
            ]}


def pack(path):
    captured = [json.loads(line[6:]) for line in path.read_text().splitlines()
                if line.startswith("KEEPS ")]
    if len(captured) != 16:
        raise ValueError("expected all 16 KEEPS lines")
    data = {"tools": captured[0]["tools"],
            "questions": [row["messages"][-1]["content"] for row in captured[:4]],
            "system": {mode: row["messages"][0]["content"]
                       for mode, row in zip(MODES, captured[::4])}}
    if list(rows(data)) != captured:
        raise ValueError("the captures differ beyond the system, question or id")
    INPUT.write_text(encode(data) + "\n")


def send(case):
    headers = {"Authorization": "Bearer " + os.environ["LOOK_READ_KEY"],
               "Content-Type": "application/json", "User-Agent": "brain-counts/1.0"}
    first, question = case["messages"]
    body = {"model": os.getenv("LOOK_READ_MODEL", "qwen/qwen4-35b-a3b"),
            "messages": [first, dict(question, content=question["content"] + "\n/no_think")],
            "tools": case["tools"], "max_tokens": 4100, "temperature": 0.3, "stream": False}
    request = urllib.request.Request(os.environ["LOOK_READ_URL"], encode(body).encode(), headers)
    with urllib.request.urlopen(request, timeout=60) as response:
        choice = json.load(response)["choices"][0]
    message = choice["message"]
    text = re.sub(r"<think>.*?(?:</think>|$)", "", message.get("content") or "", flags=re.S)
    return {"answer": text.strip(), "finish": choice.get("finish_reason"),
            "calls": [t["function"]["name"] for t in message.get("tool_calls") or []]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--pack", type=Path)
    mode.add_argument("--dry", action="store_true")
    mode.add_argument("--out", type=Path)
    args = parser.parse_args()
    if args.pack:
        pack(args.pack)
    cases = list(rows(json.loads(INPUT.read_text())))
    if len(cases) != 16 or any(not c["tools"] for c in cases):
        raise ValueError("incomplete captures")
    if not args.out:
        print("16 cases ready, no calls")
        return
    if not all(os.getenv(name) for name in ("LOOK_READ_URL", "LOOK_READ_KEY")):
        parser.error("set LOOK_READ_URL and LOOK_READ_KEY")
    with args.out.open("x") as output:
        for case in cases:
            row = {"id": case["id"], "question": case["messages"][-1]["content"]}
            try:
                row.update(send(case))
            except (OSError, ValueError, KeyError, IndexError, TypeError) as err:
                row["error"] = type(err).__name__
            print(encode(row), file=output, flush=True)


if __name__ == "__main__":
    main()
