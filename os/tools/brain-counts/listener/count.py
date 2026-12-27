"""Reviewer 4, #12992 c8109917374. Six invented follow-ups after each of two scraps.

Captured pai-mind Model::ask at 98f3a754a3 on a scripted standing lamp. The same
person speaks again three seconds after a closed verdict. Omitting said_to gives
the previous wording. Checked all 24 complete requests against these expansions.
--run uses the talk bench's TALK, LAMP_SENSOR_RELAY_BASE (chat completions URL)
and LAMP_SENSOR_RELAY_KEY. Read replies side by side. No tool call is executed.
"""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import urllib.request


def pairs():
    asks = json.loads(Path(__file__).with_name("asks.json").read_text())
    old = "they said, not to you"
    assert asks["system"].count(old) == 1
    for to, label in asks["labels"].items():
        for i, words in enumerate(asks["questions"]):
            sides = [("before", old), ("after", label)]
            for side, phrase in (sides if i % 2 == 0 else reversed(sides)):
                messages = [{"role": "system", "content": asks["system"].replace(old, phrase)},
                            {"role": "user", "content": words}]
                yield to, words, side, dict(messages=messages, tools=asks["tools"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    jobs = list(pairs())
    print(len(jobs), "requests")
    parser.add_argument("--qwen", action="store_true", help="use the Qwen route in deploy/robots/lamp/models")
    args = parser.parse_args()
    if args.qwen:
        # Like ChatModel::in_its_names, keep the relay from doing its own web search.
        for _, _, _, body in jobs:
            for key in ("tools", "messages"):
                body[key] = json.loads(json.dumps(body[key]).replace("web_search", "look_up_web"))
            body["messages"][-1]["content"] += "\n/no_think"
            assert "web_search" not in json.dumps(body)
    if not args.run:
        return
    usage = Counter()
    for to, words, side, body in jobs:
        body.update(temperature=0.3, stream=False)
        if args.qwen:
            body.update(model="qwen/qwen4-35b-a3b", reasoning_effort="none")
            url = "https://campaign-api.autonomous.ai/api/v1/ai/v1/qwen/v1/chat/completions"
        else:
            body.update(model=os.environ["TALK"], thinking={"type": "disabled"})
            url = os.environ["LAMP_SENSOR_RELAY_BASE"]
        req = urllib.request.Request(
            url, json.dumps(body).encode(),
            {"Content-Type": "application/json",
             "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]})
        with urllib.request.urlopen(req, timeout=90) as res:
            data = json.load(res)
        usage.update({k: v for k, v in (data.get("usage") or {}).items() if isinstance(v, int)})
        message = data["choices"][0]["message"]
        print(to, words, side, message.get("content"), message.get("tool_calls"), flush=True)
    print(dict(usage))


if __name__ == "__main__":
    main()
