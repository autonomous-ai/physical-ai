#!/usr/bin/env python3
"""How often a real model says `stop` when it is asked to, and when nobody asked (contract 0.122).

    count.py ASKS.jsonl --by talker --base URL --key-file FILE --model NAME [--times 5] [--at-once 6]
    count.py ASKS.jsonl --by stream --base URL --key-file FILE [--times 5]

ASKS.jsonl holds the requests the two programs really send for each case of cases.json (README.md says how to make it).
Each is sent as it is, but for the model's name when --model gives one. Prints a table by case and the two totals. An ask
that failed is counted apart, never as a "no stop". The key is read from its file and never printed.
"""
import argparse
import concurrent.futures
import json
import pathlib
import re
import sys
import urllib.error
import urllib.request

# As the stream's record writes an action: `- stop: the story`, bold or not.
STREAM_STOP = re.compile(r"^\s*(?:actions\W+)?[-*\s]*stop\**\s*:", re.IGNORECASE | re.MULTILINE)


def read(answer):
    """The words and the called functions' names of a streamed chat answer (its lines), and whether it ended."""
    words, calls, ended = [], [], False
    for line in answer:
        line = line.decode("utf-8", "replace").strip()
        if not line.startswith("data:"):
            continue
        data = line[5:].strip()
        if data == "[DONE]":
            ended = True
            break
        for choice in json.loads(data).get("choices") or []:
            delta = choice.get("delta") or {}
            words.append(delta.get("content") or "")
            for call in delta.get("tool_calls") or []:
                calls.append((call.get("function") or {}).get("name") or "")
            ended = ended or bool(choice.get("finish_reason"))
    return "".join(words), [name for name in calls if name], ended


def stops(by, words, calls):
    """Whether this answer asks for a stop, as its program would read it."""
    if by == "talker":
        return "stop" in calls
    acts = re.split(r"^\W*actions\W*:?", words, maxsplit=1, flags=re.IGNORECASE | re.MULTILINE)
    return len(acts) == 2 and bool(STREAM_STOP.search(acts[1]))


def ask(url, key, body):
    request = urllib.request.Request(url, json.dumps(body).encode(), {
        "authorization": f"Bearer {key}", "content-type": "application/json", "user-agent": "stop-count"})
    try:
        with urllib.request.urlopen(request, timeout=60) as answer:
            words, calls, ended = read(answer)
    except (OSError, ValueError) as error:
        code = getattr(error, "code", None)
        return None, f"status {code}" if code else type(error).__name__
    return ((words, calls), None) if ended else (None, "cut")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("asks", type=pathlib.Path)
    parser.add_argument("--by", choices=["talker", "stream"], required=True)
    parser.add_argument("--base", required=True, help="the model's OpenAI-compatible base, .../v1")
    parser.add_argument("--key-file", type=pathlib.Path, required=True)
    parser.add_argument("--model")
    parser.add_argument("--times", type=int, default=5)
    parser.add_argument("--at-once", type=int, default=6)
    args = parser.parse_args(argv)
    if args.by == "talker" and not args.model:
        parser.error("--by talker needs --model: its requests name the test's own")
    rows = [json.loads(line) for line in args.asks.read_text().splitlines() if line.strip()]
    rows = [row for row in rows if row["by"] == args.by]
    if not rows:
        parser.error(f"no {args.by} requests in {args.asks}")
    key = args.key_file.read_text().strip()
    url = args.base.rstrip("/") + "/chat/completions"
    if args.model:
        for row in rows:
            row["body"]["model"] = args.model
    jobs = [row for row in rows for _ in range(args.times)]
    with concurrent.futures.ThreadPoolExecutor(args.at_once) as pool:
        answers = list(pool.map(lambda row: ask(url, key, row["body"]), jobs))
    told = {True: [0, 0], False: [0, 0]}
    failed = {}
    print("| case | said over | asked to stop | said stop | answers |\n|---|---|---|---|---|")
    for at, row in enumerate(rows):
        case, said, answered = row["case"], 0, 0
        for answer, why in answers[at * args.times:(at + 1) * args.times]:
            if answer is None:
                failed[why] = failed.get(why, 0) + 1
                continue
            answered += 1
            said += stops(args.by, *answer)
        told[case["stops"]][0] += said
        told[case["stops"]][1] += answered
        over = " and ".join(case["over"]) or "nothing"
        print(f"| `{case['id']}` | {over} | {'yes' if case['stops'] else 'no'} | {said} | {answered} |")
    print(f"\n{args.by}: a stop asked for was said {told[True][0]} times in {told[True][1]}; "
          f"nobody asked, and it was said {told[False][0]} times in {told[False][1]}.")
    if failed:
        print("asks that failed, not counted: " + ", ".join(f"{n} {why}" for why, n in sorted(failed.items())))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
