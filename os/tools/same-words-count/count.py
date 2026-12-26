#!/usr/bin/env python3
"""How often the talk's model says the same words again, and whether it still calls the right function, by temperature.

    count.py ASKS.jsonl --base URL --key-file FILE --model NAME [--temperatures 0.3,1.0,1.3] [--at-once 6] [--out FILE]

ASKS.jsonl holds the requests `pai-mind` really sends for each case of cases.json (README.md says how to make it). Each
is sent as it is, but for the model's name and the temperature. An ask that failed is counted apart. The key is never
printed.
"""
import argparse
import collections
import concurrent.futures
import json
import pathlib
import re
import sys
import urllib.error
import urllib.request

TIMES = {"everyday": 5, "function": 3}


def read(answer):
    """The words of a streamed chat answer (its lines), its calls as [name, settings], and whether it ended."""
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
                asked = calls.setdefault(call.get("index", 0), ["", ""])
                function = call.get("function") or {}
                asked[0] += function.get("name") or ""
                asked[1] += function.get("arguments") or ""
            ended = ended or bool(choice.get("finish_reason"))
    told = []
    for _, (name, settings) in sorted(calls.items()):
        try:
            told.append([name, json.loads(settings or "{}")])
        except ValueError:
            told.append([name, None])
    return "".join(words), told, ended


def ask(url, key, body):
    request = urllib.request.Request(url, json.dumps(body).encode(), {
        "authorization": f"Bearer {key}", "content-type": "application/json", "user-agent": "same-words-count"})
    try:
        with urllib.request.urlopen(request, timeout=60) as answer:
            words, calls, ended = read(answer)
    except (OSError, ValueError) as error:
        code = getattr(error, "code", None)
        return None, f"status {code}" if code else type(error).__name__
    return ((words, calls), None) if ended else (None, "cut")


def heard(words):
    """What a person hears of an answer, to compare: no marks, no capitals, no punctuation."""
    return " ".join(re.findall(r"\w+", re.sub(r"\[[^\]]*\]", " ", words).lower()))


def right(calls, wants):
    """Whether every call is one of those wanted, with their settings, and there is one."""
    def fits(name, settings):
        return settings is not None and any(
            name == want["name"] and all(settings.get(k) == v for k, v in want["with"].items()) for want in wants)
    return bool(calls) and all(fits(*call) for call in calls)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("asks", type=pathlib.Path)
    parser.add_argument("--base", required=True, help="the model's OpenAI-compatible base, .../v1")
    parser.add_argument("--key-file", type=pathlib.Path, required=True)
    parser.add_argument("--model", required=True, help="the requests name the test's own")
    parser.add_argument("--temperatures", default="0.3,1.0,1.3")
    parser.add_argument("--at-once", type=int, default=6)
    parser.add_argument("--out", type=pathlib.Path, help="every answer, one line of JSON each")
    args = parser.parse_args(argv)
    rows = [json.loads(line) for line in args.asks.read_text().splitlines() if line.strip()]
    if not rows:
        parser.error(f"no requests in {args.asks}")
    key = args.key_file.read_text().strip()
    url = args.base.rstrip("/") + "/chat/completions"
    temperatures = [float(some) for some in args.temperatures.split(",")]
    # The temperatures take turns, so that a slow or a changed minute of the service is everybody's.
    jobs = [(row["case"], temperature, dict(row["body"], model=args.model, temperature=temperature))
            for time in range(max(TIMES.values())) for row in rows for temperature in temperatures
            if time < TIMES["function" if "wants" in row["case"] else "everyday"]]
    with concurrent.futures.ThreadPoolExecutor(args.at_once) as pool:
        answers = list(pool.map(lambda job: ask(url, key, job[2]), jobs))
    failed, said, called, out = collections.Counter(), {}, {}, []
    for (case, temperature, _), (answer, why) in zip(jobs, answers):
        if answer is None:
            failed[why] += 1
            continue
        out.append({"case": case["id"], "temperature": temperature, "words": answer[0], "calls": answer[1]})
        (called if "wants" in case else said).setdefault((case["id"], temperature), []).append(answer)
    if args.out:
        args.out.write_text("".join(json.dumps(row, ensure_ascii=False) + "\n" for row in out))
    head = " | ".join(f"{temperature:g}" for temperature in temperatures)
    rule = "|---" + "|---:" * len(temperatures) + "|"

    def table(title, cases, cell):
        totals = [[0, 0] for _ in temperatures]
        print(f"\n| {title} | {head} |\n{rule}")
        for case in cases:
            cells = []
            for total, temperature in zip(totals, temperatures):
                good, of = cell(case, temperature)
                total[0], total[1] = total[0] + good, total[1] + of
                cells.append(f"{good} of {of}")
            print(f"| {case['words']} | " + " | ".join(cells) + " |")
        print("| **together** | " + " | ".join(f"**{good} of {of}**" for good, of in totals) + " |")

    cases = [row["case"] for row in rows]

    def different(case, temperature):
        words = [heard(answer[0]) for answer in said.get((case["id"], temperature), [])]
        return len(set(words)), len(words)

    def fitting(case, temperature):
        some = called.get((case["id"], temperature), [])
        return sum(right(calls, case["wants"]) for _, calls in some), len(some)

    table("different answers to", [case for case in cases if "wants" not in case], different)
    table("the right function for", [case for case in cases if "wants" in case], fitting)
    for case in cases:
        for temperature in temperatures if "wants" in case else []:
            for words, calls in called.get((case["id"], temperature), []):
                if not right(calls, case["wants"]):
                    print(f"\nnot right at {temperature:g}: {case['words']} -> {json.dumps(calls)} {words!r}", end="")
    if failed:
        print("\nasks that failed, not counted: " + ", ".join(f"{n} {why}" for why, n in sorted(failed.items())))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
