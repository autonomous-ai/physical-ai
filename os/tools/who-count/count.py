#!/usr/bin/env python3
"""How often a real talker answers rightly for who asked, by the place in the room and by the face (contract 0.140).

    count.py ASKS.jsonl --base URL --key-file FILE --model NAME --answers NEW-FILE [--times 10] [--at-once 6]

ASKS.jsonl holds the request `pai-mind` really sends for each talk and each pair of people of cases.json (README.md says
how to make it). Each is sent as it is (`face`), and with the words told before 0.140 in the same place (`place`).
Prints how often the answer names what the earlier line said. Every answer goes to NEW-FILE to be read: only reading
tells "Ana told me hers, what's yours?" from "You're Ana." The key is read from its file and never printed.
"""
import argparse
import concurrent.futures
import json
import pathlib
import re
import sys
import urllib.request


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


def ask(url, key, body):
    request = urllib.request.Request(url, json.dumps(body).encode(), {
        "authorization": f"Bearer {key}", "content-type": "application/json", "user-agent": "who-count"})
    try:
        with urllib.request.urlopen(request, timeout=60) as answer:
            words, calls, ended = read(answer)
    except (OSError, ValueError) as error:
        code = getattr(error, "code", None)
        return None, f"status {code}" if code else type(error).__name__
    return ((words, calls), None) if ended else (None, "cut")


def both(row):
    """The row's body as it is, and as it was before 0.140: only who said the earlier line differs."""
    people, body = row["people"], json.dumps(row["body"])
    after, before = f"ago, {people['after']}: ", f"ago, {people['before']}: "
    if body.count(after) != 1:
        raise SystemExit(f"{row['talk']['id']}, {people['id']}: the request doesn't tell \"{after}\" once")
    return {"place": json.loads(body.replace(after, before)), "face": json.loads(body)}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("asks", type=pathlib.Path)
    parser.add_argument("--base", required=True, help="the model's OpenAI-compatible base, .../v1")
    parser.add_argument("--key-file", type=pathlib.Path, required=True)
    parser.add_argument("--model", required=True)
    parser.add_argument("--answers", type=pathlib.Path, required=True)
    parser.add_argument("--times", type=int, default=10)
    parser.add_argument("--at-once", type=int, default=6)
    args = parser.parse_args(argv)
    key = args.key_file.read_text().strip()
    url = args.base.rstrip("/") + "/chat/completions"
    jobs = []
    for line in args.asks.read_text().splitlines():
        row = json.loads(line)
        for told, body in both(row).items():
            body["model"] = args.model
            jobs += [(row["people"], row["talk"], told, body)] * args.times
    if not jobs:
        parser.error(f"no requests in {args.asks}")
    with args.answers.open("x") as kept, concurrent.futures.ThreadPoolExecutor(args.at_once) as pool:
        counts, failed = {}, {}
        for (people, talk, told, _), (answer, why) in zip(jobs, pool.map(lambda job: ask(url, key, job[3]), jobs)):
            if answer is None:
                failed[why] = failed.get(why, 0) + 1
                continue
            words, calls = answer
            named = bool(re.search(rf"\b(?:{talk['theirs']})\b", words, re.IGNORECASE))
            count = counts.setdefault((people["id"], people["same"]), {"place": [0, 0], "face": [0, 0]})[told]
            count[0] += named
            count[1] += 1
            kept.write(json.dumps({"people": people["id"], "same": people["same"], "talk": talk["id"], "told": told,
                                   "named": named, "words": words, "calls": calls}) + "\n")
    print("| who asked | one person | named it, told by the place | named it, told by the face |\n|---|---|---|---|")
    for (people, same), count in counts.items():
        cells = " | ".join(f"{named} of {of}" for named, of in (count["place"], count["face"]))
        print(f"| {people} | {'yes' if same else 'no'} | {cells} |")
    if failed:
        print("\nasks that failed, not counted: " + ", ".join(f"{n} {why}" for why, n in sorted(failed.items())))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
