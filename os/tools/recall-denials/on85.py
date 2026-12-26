"""Rewrap the synthetic 25 without changing their evidence, questions, or routing."""
import json
from pathlib import Path
import sys

TEMPLATE = json.loads(Path(__file__).with_name("request85.json").read_text())
PREFIX, SUFFIX = TEMPLATE["messages"][0]["content"].split("\n- __SYNTHETIC_RECALL__")
HEADER = PREFIX.split("\n\n")[-1] + "\n- "
TAIL = "\n\nWhat you are aware of, from your own stream of thought"


def on85(body):
    system, question = body["messages"]
    if system["role"] != "system" or question["role"] != "user":
        raise ValueError("expected system then user")
    text = system["content"]
    if text.count(HEADER) != 1 or text.count(TAIL) != 1:
        raise ValueError("cannot identify unique memory boundaries")
    evidence = text.split(HEADER)[1].split(TAIL)[0]
    if not evidence.startswith("on ") or "\n  - " not in evidence:
        raise ValueError("missing dated recall")
    new = dict(system, content=PREFIX + "\n- " + evidence + SUFFIX)
    return dict(body, messages=[new, question], tools=TEMPLATE["tools"])


if __name__ == "__main__":
    for line in sys.stdin:
        row = json.loads(line)
        row["request"] = on85(row["request"])
        print(json.dumps(row, ensure_ascii=False))
