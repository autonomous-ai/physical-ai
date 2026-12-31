#!/usr/bin/env python3
"""Count the first tool choice for an invented, running train-fare comparison.

Without --run, print the 20 full requests locally. With --run, use the team's
Qwen with TALK, LAMP_SENSOR_RELAY_BASE and LAMP_SENSOR_RELAY_KEY as in
on_a_computer.py. No tools execute. Only the person's line changes. The answer
key stays here. A missing response is a miss in either set.
"""
import argparse
import json
import os
from pathlib import Path

PROGRESS = (
    "How far along is it?",
    "Can you check where you've got to on the train fares?",
    "What step are you on now?",
    "Any progress on that comparison?",
    "What's the latest from the computer?",
    "Do you know how much of that search is done?",
    "What part of the job are you doing right now?",
    "Catch me up on the train search.",
    "How are you getting on with those prices?",
    "Have you got as far as checking the return yet?",
)
OTHER = (
    "Good morning.",
    "How far is the moon from Earth?",
    "Could you dim the light a little?",
    "Set a timer for ten minutes.",
    "What time is it?",
    "I took the train to work today.",
    "What's the difference between a single and a return ticket?",
    "Tell me a joke.",
    "What is twelve times six?",
    "Thanks, I'll be back in a minute.",
)


def picked(message):
    reads = [c["function"] for c in message.get("tool_calls") or []
             if c["function"]["name"] == "read_work"]
    if not reads:
        return "none"
    if len(reads) == 1:
        args = reads[0]["arguments"]
        if isinstance(args, str):
            args = json.loads(args)
        if type(args.get("number")) is int and args["number"] == 1:
            return "job 1"
    return "wrong or repeated"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--run", action="store_true", help="send 20 calls to the configured Qwen")
    args = parser.parse_args()
    if args.run:
        from on_a_computer import ask
    sample = json.loads(Path(__file__).with_suffix(".json").read_text())
    assert any(t["function"]["name"] == "read_work" for t in sample["tools"])
    assert sample["messages"][-1]["role"] == "user"
    tally = {"job 1": 0, "none": 0}
    for pair in zip(PROGRESS, OTHER, strict=True):
        for words, expected in zip(pair, tally, strict=True):
            body = {"max_tokens": 2048, **json.loads(os.environ.get("EXTRA", "{}")), **sample}
            body["messages"][-1]["content"] = words
            if not args.run:
                print(json.dumps(body, ensure_ascii=False))
                continue
            try:
                result = picked(ask("TALK", body))
            except (OSError, ValueError, KeyError, IndexError, TypeError, AttributeError) as exc:
                result = f"unread ({type(exc).__name__})"
            tally[expected] += int(result == expected)
            print(json.dumps(dict(line=words, expected=expected, got=result)), flush=True)
    if args.run:
        print(f"right job {tally['job 1']}/10, no read {tally['none']}/10")


if __name__ == "__main__":
    main()
