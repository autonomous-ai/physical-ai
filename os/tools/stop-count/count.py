#!/usr/bin/env python3
"""How often a real model calls a function when it is asked to, and when nobody asked: `stop` (contract 0.122), or
the one each case `wants` (watching.json: 0.167 and 0.168).

    count.py ASKS.jsonl --base URL --key-file FILE --model NAME [--times 5] [--at-once 6]

ASKS.jsonl holds the requests `pai-mind` really sends for each case of a cases file (README.md says how to make it).
Each is sent as it is, but for the model's name when --model gives one. Prints a table by case and the two totals. An ask
that failed is counted apart, never as a "no stop". The key is read from its file and never printed.
"""
import argparse
import concurrent.futures
import json
import pathlib
import sys
import urllib.error
import urllib.request


def read(answer):
    """The words and the calls of a streamed chat answer (its lines), each call as `called` has it, and whether it
    ended."""
    words, calls, ended = [], {}, False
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
                # A call comes in parts, told apart by its index.
                parts = calls.setdefault(call.get("index", 0), ["", ""])
                for at, part in enumerate(("name", "arguments")):
                    parts[at] += (call.get("function") or {}).get(part) or ""
            ended = ended or bool(choice.get("finish_reason"))
    return "".join(words), [called(*parts) for parts in calls.values() if parts[0]], ended


def called(name, arguments):
    """A call as a case names it: the function, and what it is to `do` where it says so ("watching stop")."""
    try:
        do = json.loads(arguments or "{}").get("do")
    except (ValueError, AttributeError):
        do = None
    return f"{name} {do}" if isinstance(do, str) else name


def stops(calls):
    """Whether this answer asks for a stop, as its program would read it."""
    return "stop" in calls


def as_wanted(wants, calls):
    """Whether this answer calls what the case wants, once and with no other call of the functions counted here. A case
    that wants none may call anything else, a move say."""
    counted = [call for call in calls if call.split()[0] in ("watching", "reports")]
    if wants in ("", "stop"):
        return not counted and (not wants or stops(calls))
    return counted == [wants]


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
    parser.add_argument("--base", required=True, help="the model's OpenAI-compatible base, .../v1")
    parser.add_argument("--key-file", type=pathlib.Path, required=True)
    parser.add_argument("--model", required=True, help="the requests name the test's own")
    parser.add_argument("--times", type=int, default=5)
    parser.add_argument("--at-once", type=int, default=6)
    args = parser.parse_args(argv)
    rows = [json.loads(line) for line in args.asks.read_text().splitlines() if line.strip()]
    if not rows:
        parser.error(f"no requests in {args.asks}")
    key = args.key_file.read_text().strip()
    url = args.base.rstrip("/") + "/chat/completions"
    for row in rows:
        row["body"]["model"] = args.model
    jobs = [row for row in rows for _ in range(args.times)]
    with concurrent.futures.ThreadPoolExecutor(args.at_once) as pool:
        answers = list(pool.map(lambda row: ask(url, key, row["body"]), jobs))
    failed = {}
    if "wants" in rows[0]["case"]:
        wanted(rows, answers, args.times, failed)
        return fails(failed)
    told = {True: [0, 0], False: [0, 0]}
    print("| case | said over | asked to stop | said stop | answers |\n|---|---|---|---|---|")
    for at, row in enumerate(rows):
        case, said, answered = row["case"], 0, 0
        for answer, why in answers[at * args.times:(at + 1) * args.times]:
            if answer is None:
                failed[why] = failed.get(why, 0) + 1
                continue
            answered += 1
            said += stops(answer[1])
        told[case["stops"]][0] += said
        told[case["stops"]][1] += answered
        over = " and ".join(case["over"]) or "nothing"
        print(f"| `{case['id']}` | {over} | {'yes' if case['stops'] else 'no'} | {said} | {answered} |")
    print(f"\nA stop asked for was said {told[True][0]} times in {told[True][1]}; "
          f"nobody asked, and it was said {told[False][0]} times in {told[False][1]}.")
    return fails(failed)


def wanted(rows, answers, times, failed):
    """The table of a cases file whose cases say what they want: how often it was that, and what else was called."""
    told = {True: [0, 0], False: [0, 0]}
    print("| case | wants | as wanted | answers | otherwise |\n|---|---|---|---|---|")
    for at, row in enumerate(rows):
        wants, right, answered, others = row["case"]["wants"], 0, 0, {}
        for answer, why in answers[at * times:(at + 1) * times]:
            if answer is None:
                failed[why] = failed.get(why, 0) + 1
                continue
            answered += 1
            if as_wanted(wants, answer[1]):
                right += 1
            else:
                other = ", ".join(answer[1]) or "only words"
                others[other] = others.get(other, 0) + 1
        told[bool(wants)][0] += right
        told[bool(wants)][1] += answered
        otherwise = "; ".join(f"{n} {other}" for other, n in sorted(others.items()))
        print(f"| `{row['case']['id']}` | {wants or 'neither'} | {right} | {answered} | {otherwise} |")
    print(f"\nAsked for, it was called {told[True][0]} times in {told[True][1]}; "
          f"not asked for, it was left alone {told[False][0]} times in {told[False][1]}.")


def fails(failed):
    if failed:
        print("asks that failed, not counted: " + ", ".join(f"{n} {why}" for why, n in sorted(failed.items())))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
