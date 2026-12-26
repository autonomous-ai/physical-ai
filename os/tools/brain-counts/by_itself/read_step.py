#!/usr/bin/env python3
"""What a step of the thinking's read as it wished something beside an answer, in codes alone: no word leaves the lamp's recording.

    read_step.py REQUESTS.jsonl [LINE ...]     # the thinking's requests (`messages` at the top or under `body`); only those rows, from 0
    read_step.py --test

For each: `new`, a line came with this step; `judged`, it was told as the lamp's; `preparing`, its voice is at an answer and has said nothing of
it; `saying`, and what it has said is there; `said`, the answer's words are there as said; `question near`, the person's line stands in the same
step; `question far`, only in the history; `again`, a line is told read a second time; `last word its own`, "nobody has answered yet".
"""
import json
import re
import sys


def codes(request):
    messages = request.get("body", request).get("messages") or []
    texts = [m["content"] if isinstance(m["content"], str) else " ".join(p.get("text", "") for p in m["content"]) for m in messages if m["role"] == "user"]
    now, before = (texts[-1] if texts else ""), "\n".join(texts[:-1])
    answering = "your voice is answering them" in now
    return {
        "new": '"line":"' in now, "judged": '"called":{"open":true' in now or "your_voice_is_answering_this" in now,
        "preparing": answering and "It has said so far" not in now, "saying": "It has said so far" in now,
        "said": bool(re.search(r"you said: \"", now)), "question near": answering or "they said to you" in now,
        "question far": "they said to you" in before and not (answering or "they said to you" in now),
        "again": "second time" in now, "last word its own": "nobody has answered yet" in now}


def main():
    if sys.argv[1:] == ["--test"]:
        told = {"messages": [{"role": "user", "content": 'x\n  - they said to you: "a"'}, {"role": "user", "content": '  - 1 s ago, you said: "b"\nYou spoke last, 1 s ago, and nobody has answered yet.'}]}
        assert [k for k, v in codes(told).items() if v] == ["said", "question far", "last word its own"]
        return print("ok")
    wanted = {int(n) for n in sys.argv[2:]}
    with open(sys.argv[1], encoding="utf-8") as rows:
        for n, row in enumerate(rows):
            if not wanted or n in wanted:
                print(n, ", ".join(k for k, v in codes(json.loads(row)).items() if v) or "nothing of it")


if __name__ == "__main__":
    main()
